use std::sync::mpsc::{Receiver, TryRecvError, channel};

use kelvin_ax::ax::{Client, Link, Machine, Seen, connect, survey};

use super::wizard;
use crate::shell::State;
use crate::shell::agentbar::{self, agents::Like};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Progress {
    Waiting,
    Connecting,
    Connected,
    Failed(String),
}

pub struct Row {
    pub seen: Seen,
    pub ticked: bool,
    pub progress: Progress,
    pub config: String,
    pub skill: Option<String>,
}

#[derive(Default)]
pub struct Agents {
    pub machine: Option<Machine>,
    pub exe: Option<String>,
    pub rows: Vec<Row>,
    pub inside: Vec<&'static str>,
    pub files: bool,
    running: Option<Receiver<(Client, Result<(), String>)>>,
    advance: bool,
}

pub fn inside_kelvin(client: Client) -> Option<&'static str> {
    let like = match client {
        Client::ClaudeCode => Like::Claude,
        Client::Codex if !cfg!(windows) => Like::Codex,
        Client::Droid => Like::Droid,
        _ => return None,
    };
    Like::ALL.contains(&like).then_some(client.name())
}

impl Agents {
    pub fn of(machine: Machine, exe: Option<String>) -> Agents {
        let skill = kelvin_ax::ax::shell::skill();
        let rows: Vec<Row> = survey(&machine, exe.as_deref().unwrap_or("kelvin"), &skill)
            .into_iter()
            .map(|seen| Row {
                ticked: seen.found && seen.link == Link::Absent && exe.is_some(),
                progress: if seen.link == Link::Connected { Progress::Connected } else { Progress::Waiting },
                config: seen.writes.first().map(|path| machine.shown(path)).unwrap_or_default(),
                skill: seen.writes.get(1).map(|path| machine.shown(path)),
                seen,
            })
            .collect();
        let inside = rows.iter().filter(|row| row.seen.found).filter_map(|row| inside_kelvin(row.seen.client)).collect();
        Agents { machine: Some(machine), exe, rows, inside, files: false, running: None, advance: false }
    }

    pub fn of_this_computer() -> Agents {
        let exe = agentbar::Home::of_this_computer().kelvin.map(|path| path.to_string_lossy().into_owned());
        Machine::here().map_or_else(Agents::default, |machine| Agents::of(machine, exe))
    }

    pub fn found(&self) -> impl Iterator<Item = &Row> {
        self.rows.iter().filter(|row| row.seen.found)
    }

    pub fn missing(&self) -> impl Iterator<Item = &Row> {
        self.rows.iter().filter(|row| !row.seen.found)
    }

    pub fn ticked(&self) -> usize {
        self.rows.iter().filter(|row| row.ticked && matches!(row.progress, Progress::Waiting)).count()
    }

    pub fn connected(&self) -> usize {
        self.rows.iter().filter(|row| row.progress == Progress::Connected).count()
    }

    pub fn busy(&self) -> bool {
        self.running.is_some()
    }

    pub fn leave(&mut self) {
        self.advance = false;
    }

    fn row(&mut self, client: Client) -> Option<&mut Row> {
        self.rows.iter_mut().find(|row| row.seen.client == client)
    }

    fn settle(&mut self, client: Client, result: Result<(), String>) {
        if let Some(row) = self.row(client) {
            row.ticked = false;
            row.progress = match result {
                Ok(()) => Progress::Connected,
                Err(cause) => Progress::Failed(cause),
            };
        }
    }

    fn failed(&self) -> bool {
        self.rows.iter().any(|row| matches!(row.progress, Progress::Failed(_)))
    }
}

fn run(machine: &Machine, client: Client, exe: &str, replace: bool) -> Result<(), String> {
    connect(machine, client, exe, &kelvin_ax::ax::shell::skill(), replace).map(|_| ()).map_err(|error| error.cause.to_string())
}

impl State {
    pub fn start_wizard_tick(&mut self, client: Client) {
        let agents = &mut wizard(self).agents;
        if agents.exe.is_some()
            && let Some(row) = agents.row(client)
            && matches!(row.progress, Progress::Waiting | Progress::Failed(_))
        {
            row.ticked = !row.ticked;
            row.progress = Progress::Waiting;
        }
    }

    pub fn start_wizard_show_files(&mut self) {
        let agents = &mut wizard(self).agents;
        agents.files = !agents.files;
    }

    pub fn start_wizard_connect(&mut self) {
        let clients: Vec<(Client, bool)> = wizard(self).agents.rows.iter().filter(|row| row.ticked && row.progress == Progress::Waiting).map(|row| (row.seen.client, false)).collect();
        self.connect_agents(clients, true);
    }

    pub fn start_wizard_replace(&mut self, client: Client) {
        self.connect_agents(vec![(client, true)], false);
    }

    fn connect_agents(&mut self, clients: Vec<(Client, bool)>, then_go_on: bool) {
        let waker = self.waker.clone();
        let agents = &mut wizard(self).agents;
        let (Some(machine), Some(exe)) = (agents.machine.clone(), agents.exe.clone()) else { return };
        if clients.is_empty() || agents.busy() {
            return;
        }
        for (client, _) in &clients {
            if let Some(row) = agents.row(*client) {
                row.progress = Progress::Connecting;
            }
        }
        agents.advance = then_go_on;
        let (send, receive) = channel();
        agents.running = Some(receive);
        match waker {
            Some(waker) => {
                let work = move || {
                    for (client, replace) in clients {
                        let _ = send.send((client, run(&machine, client, &exe, replace)));
                        waker();
                    }
                    drop(send);
                    waker();
                };
                if rune::task::spawn("kelvin-connect-agents", work).is_err() {
                    for row in &mut agents.rows {
                        if row.progress == Progress::Connecting {
                            row.progress = Progress::Failed("No thread was free. Try again.".to_owned());
                        }
                    }
                    agents.running = None;
                }
            }
            None => {
                for (client, replace) in clients {
                    let _ = send.send((client, run(&machine, client, &exe, replace)));
                }
                drop(send);
                take_connections(self);
            }
        }
    }
}

pub fn take_connections(s: &mut State) -> bool {
    let Some(open) = s.start_wizard.as_mut() else { return false };
    let agents = &mut open.agents;
    let mut changed = false;
    loop {
        let Some(running) = agents.running.as_ref() else { return changed };
        match running.try_recv() {
            Ok((client, result)) => agents.settle(client, result),
            Err(TryRecvError::Empty) => return changed,
            Err(TryRecvError::Disconnected) => {
                agents.running = None;
                if std::mem::take(&mut agents.advance) && !agents.failed() && open.at + 1 < open.pages.len() {
                    open.at += 1;
                }
            }
        }
        changed = true;
    }
}
