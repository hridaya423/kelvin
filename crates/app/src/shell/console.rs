// Port of KiCad 10.0.8 pcbnew/tools/board_editor_control.cpp (BOARD_EDITOR_CONTROL::TogglePythonConsole) and scripting/kicad_pyshell/__init__.py (the shell of the PCB editor: the open board as `board`, the input line, the history, the output) as a panel over a Python process that runs `pcbnew._console`.

use std::io::{BufRead, BufReader, Read, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{Receiver, channel};

use rune::{El, Key, ScrollSpec, TextEdit, col, edit_access, row, text, text_input};

use super::chrome::surface;
use super::console_syntax::{self, Palette};
use super::plugin_runner::package_folder;
use super::{State, View};
use crate::theme::{space, text as ty};

const TITLE: &str = "Scripting Console";
const PROMPT_MARK: char = '\u{1}';
const COMPLETE_MARK: char = '\u{2}';
const KEPT_LINES: usize = 2000;
const API_TIMEOUT_MS: &str = "10000";
const WIDTH: f32 = 860.0;
const HEIGHT: f32 = 280.0;

pub struct Console {
    child: Child,
    stdin: ChildStdin,
    output: Receiver<String>,
    pub lines: Vec<String>,
    pub edit: TextEdit,
    pub history: Vec<String>,
    recall: Option<usize>,
    pub prompt: String,
    pub ready: bool,
    ended: bool,
    completing: Option<String>,
    pub failure: Option<String>,
    pub details: bool,
}

pub(crate) fn failure_words(lines: &[String]) -> String {
    let missing = lines.iter().rev().find_map(|line| line.trim().strip_prefix("ModuleNotFoundError: No module named ").map(|name| name.trim_matches(['\'', '"']).to_owned()));
    match missing {
        Some(module) => format!("The Python console did not start: the Python package {module} is missing. Install it with pip install {module} in the interpreter of Preferences \u{203a} Plugins \u{203a} KiCad API, then open the console again."),
        None => "The Python console did not start. Check Path to Python interpreter in Preferences \u{203a} Plugins \u{203a} KiCad API, then open the console again.".to_owned(),
    }
}

impl Drop for Console {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn pump(stream: impl Read + Send + 'static, sender: std::sync::mpsc::Sender<String>, waker: Option<rune::Waker>) {
    std::thread::spawn(move || {
        for line in BufReader::new(stream).lines().map_while(Result::ok) {
            if sender.send(line).is_err() {
                return;
            }
            if let Some(waker) = &waker {
                waker();
            }
        }
    });
}

fn start(python: PathBuf, socket: Option<String>, waker: Option<rune::Waker>) -> Result<Console, String> {
    let package = package_folder().ok_or_else(|| {
        eprintln!("kelvin: the pcbnew package is not found; KELVIN_PCBNEW_PATH names its folder");
        "The Python console needs the pcbnew package of Kelvin, and this installation does not have it.".to_owned()
    })?;
    let mut command = Command::new(python);
    command
        .args(["-u", "-m", "pcbnew._console"])
        .env("PYTHONPATH", &package)
        .env("PYTHONIOENCODING", "utf-8")
        .env("KELVIN_API_TIMEOUT_MS", API_TIMEOUT_MS)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    kelvin_engine::offline::tell_child(&mut command);
    if let Some(socket) = socket {
        command.env("KICAD_API_SOCKET", socket);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000);
    }
    let mut child = command.spawn().map_err(|error| format!("Python did not start: {error}"))?;
    let (sender, output) = channel();
    pump(child.stdout.take().expect("the output is piped"), sender.clone(), waker.clone());
    pump(child.stderr.take().expect("the error output is piped"), sender, waker);
    let stdin = child.stdin.take().expect("the input is piped");
    Ok(Console { child, stdin, output, lines: Vec::new(), edit: TextEdit::new(""), history: Vec::new(), recall: None, prompt: String::new(), ready: false, ended: false, completing: None, failure: None, details: false })
}

impl Console {
    fn take_output(&mut self) -> bool {
        let mut changed = false;
        while let Ok(line) = self.output.try_recv() {
            changed = true;
            let line = line.trim_end_matches('\r');
            if let Some(prompt) = line.strip_prefix(PROMPT_MARK) {
                self.prompt = prompt.to_owned();
                self.ready = true;
            } else if let Some(found) = line.strip_prefix(COMPLETE_MARK) {
                self.complete_with(serde_json::from_str::<Vec<String>>(found).unwrap_or_default());
            } else {
                self.lines.push(line.to_owned());
            }
        }
        if !self.ended && self.child.try_wait().is_ok_and(|status| status.is_some()) {
            self.ended = true;
            if !self.ready && self.prompt.is_empty() {
                self.failure = Some(failure_words(&self.lines));
            }
            self.ready = false;
            self.lines.push("The Python process ended.".to_owned());
            changed = true;
        }
        let extra = self.lines.len().saturating_sub(KEPT_LINES);
        self.lines.drain(..extra);
        changed
    }

    fn submit(&mut self) {
        if !self.ready {
            return;
        }
        let line = std::mem::replace(&mut self.edit, TextEdit::new("")).text.clone();
        self.lines.push(format!("{}{line}", self.prompt));
        if !line.trim().is_empty() && self.history.last() != Some(&line) {
            self.history.push(line.clone());
        }
        self.recall = None;
        self.ready = writeln!(self.stdin, "{line}").and_then(|()| self.stdin.flush()).is_err();
    }

    fn complete(&mut self) {
        if !self.ready || self.completing.is_some() {
            return;
        }
        let word = completion_word(&self.edit.text).to_owned();
        if word.is_empty() {
            self.edit = TextEdit::new(format!("{}    ", self.edit.text));
            return;
        }
        if writeln!(self.stdin, "{COMPLETE_MARK}{word}").and_then(|()| self.stdin.flush()).is_ok() {
            self.completing = Some(word);
        }
    }

    fn complete_with(&mut self, found: Vec<String>) {
        let Some(word) = self.completing.take() else { return };
        let Some(first) = found.first() else { return };
        let shared = found.iter().fold(first.as_str(), |shared, name| &shared[..shared.chars().zip(name.chars()).take_while(|(a, b)| a == b).map(|(a, _)| a.len_utf8()).sum()]);
        let kept = &self.edit.text[..self.edit.text.len() - word.len()];
        if shared.len() > word.len() {
            self.edit = TextEdit::new(format!("{kept}{shared}"));
        }
        if found.len() > 1 {
            self.lines.push(found.join("  "));
        }
    }

    fn recall(&mut self, older: bool) {
        let next = match (self.recall, older) {
            (None, true) => self.history.len().checked_sub(1),
            (Some(at), true) => Some(at.saturating_sub(1)),
            (Some(at), false) => (at + 1 < self.history.len()).then_some(at + 1),
            (None, false) => return,
        };
        self.recall = next;
        self.edit = TextEdit::new(next.map_or("", |at| self.history[at].as_str()));
    }
}

fn completion_word(text: &str) -> &str {
    let start = text.rfind(|c: char| !(c.is_alphanumeric() || c == '_' || c == '.')).map_or(0, |at| at + text[at..].chars().next().map_or(1, char::len_utf8));
    &text[start..]
}

impl State {
    pub fn toggle_python_console(&mut self) {
        let python = self.python_interpreter();
        self.toggle_python_console_with(python);
    }

    fn toggle_python_console_with(&mut self, python: PathBuf) {
        if self.console.take().is_some() {
            return;
        }
        match start(python, self.api_socket(), self.waker.clone()) {
            Ok(console) => self.console = Some(Box::new(console)),
            Err(message) => self.toast(TITLE, message, false),
        }
    }

    pub fn take_console_output(&mut self) -> bool {
        self.console.as_mut().is_some_and(|console| console.take_output())
    }
}

fn on_key(s: &mut State, ev: &rune::KeyEvent, tx: &mut rune::Tx) -> bool {
    tx.instant();
    match ev.key {
        Key::Enter => s.console.as_mut().is_some_and(|console| {
            console.submit();
            true
        }),
        Key::Up | Key::Down => s.console.as_mut().is_some_and(|console| {
            console.recall(ev.key == Key::Up);
            true
        }),
        Key::Tab => s.console.as_mut().is_some_and(|console| {
            console.complete();
            true
        }),
        Key::Escape => {
            s.console = None;
            true
        }
        _ => false,
    }
}

pub fn view(s: &State) -> Option<El> {
    let console = s.console.as_deref().filter(|_| s.ui.view == View::Board)?;
    let c = &s.theme.c;
    let palette = Palette { keyword: c.accent, string: c.wire, number: c.warning, comment: c.ink_muted };
    let summary = console.failure.as_ref().map(|failure| {
        let toggle = row()
            .key("console-details")
            .role("button")
            .label(if console.details { "Hide details" } else { "Details" })
            .cursor(rune::Cursor::Pointer)
            .on_press(|s: &mut State| {
                if let Some(console) = s.console.as_mut() {
                    console.details = !console.details;
                }
            })
            .child(text(if console.details { "Hide details" } else { "Details" }).font(ty::LABEL_STRONG).color(c.accent));
        col().key("console-failure").px(12.0).pt(12.0).gap(8.0).child(text(failure.clone()).font(ty::BODY).color(c.ink).wrap()).child(toggle)
    });
    let shown_lines = if console.failure.is_some() && !console.details { &[][..] } else { &console.lines[..] };
    let output = col()
        .key("console-output")
        .grow(1.0)
        .min_h(0.0)
        .px(12.0)
        .py(8.0)
        .scroll(ScrollSpec { stick_bottom: true })
        .children(shown_lines.iter().map(|line| {
            let echoed = line.starts_with(">>> ") || line.starts_with("... ");
            let shown = text(line.clone()).font(ty::MONO).color(c.ink);
            if echoed { shown.spans(console_syntax::spans(&line[4..], &palette, 4)) } else { shown }
        }));
    let input = text_input(&console.edit, ty::MONO).color(c.ink)
        .key("console-input")
        .label(TITLE)
        .single_line()
        .autofocus()
        .grow(1.0)
        .min_w(0.0)
        .caret(c.accent, c.accent_wash)
        .on_edit(edit_access(|s: &mut State| match s.console.as_mut().map(|console| &mut console.edit) {
            Some(edit) => edit,
            None => &mut s.palette.spare,
        }))
        .spans(console_syntax::spans(&console.edit.text, &palette, 0))
        .on_input_key(on_key);
    let line = row().h(32.0).px(12.0).gap(6.0).items_center().child(text(console.prompt.clone()).font(ty::MONO).color(c.accent)).child(input);
    let panel = surface(c).key("console-panel").w(WIDTH).h(HEIGHT).children(summary).child(output).child(line);
    Some(row().key("console").pin(Some(0.0), None, Some(0.0), Some(space::STATUS_H + space::EDGE + 8.0)).justify_center().child(panel))
}

pub fn scene(s: &mut State) {
    s.set_view(View::Board);
    s.waker.get_or_insert_with(|| std::sync::Arc::new(|| {}));
    s.ui.common.api_enable_server = true;
    s.sync_api_server();
    s.toggle_python_console();
    let started = std::time::Instant::now();
    for line in ["", "print(1 + 2)", "board.GetFileName()", "len(board.GetFootprints())", "board.Footprints()[0].GetReference()", "1 / 0"] {
        while started.elapsed().as_secs() < 30 && s.console.as_ref().is_some_and(|console| !console.ready && !console.ended) {
            s.take_api();
            s.take_console_output();
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        if let Some(console) = s.console.as_mut().filter(|console| console.ready && !line.is_empty()) {
            console.edit = TextEdit::new(line);
            console.submit();
        }
    }
    s.take_console_output();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wait_ready(s: &mut State) {
        let started = std::time::Instant::now();
        while !s.console.as_ref().expect("the console runs").ready {
            assert!(started.elapsed().as_secs() < 60, "the console did not get ready: {:?}", s.console.as_ref().map(|console| console.lines.clone()));
            s.take_console_output();
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    }

    #[test]
    #[ignore = "needs a Python with kipy: KELVIN_KIPY_VENV names its environment"]
    fn a_line_typed_in_the_console_runs_in_python_and_the_answer_and_the_history_show() {
        let venv = PathBuf::from(std::env::var_os("KELVIN_KIPY_VENV").expect("KELVIN_KIPY_VENV names a Python environment with kipy"));
        let python = venv.join(if cfg!(windows) { "Scripts/python.exe" } else { "bin/python" });
        let mut s = State::blank();
        s.toggle_python_console_with(python.clone());
        assert!(s.console.is_some(), "the console starts: {:?}", s.ui.toasts.last().map(|toast| toast.detail.clone()));
        wait_ready(&mut s);
        for line in ["1 + 2", "for n in range(2):", "    print('row', n)", ""] {
            let console = s.console.as_mut().unwrap();
            console.edit = TextEdit::new(line);
            console.submit();
            wait_ready(&mut s);
        }
        let console = s.console.as_ref().unwrap();
        assert!(console.lines.iter().any(|line| line == "3"), "{:?}", console.lines);
        assert!(console.lines.iter().any(|line| line == "row 1"), "{:?}", console.lines);
        assert!(console.lines.contains(&">>> for n in range(2):".to_owned()), "the echoed line shows with its prompt: {:?}", console.lines);
        assert_eq!(console.history, vec!["1 + 2".to_owned(), "for n in range(2):".to_owned(), "    print('row', n)".to_owned()]);
        let console = s.console.as_mut().unwrap();
        console.recall(true);
        assert_eq!(console.edit.text, "    print('row', n)");
        console.recall(true);
        console.recall(false);
        assert_eq!(console.edit.text, "    print('row', n)");
        let wait_completion = |s: &mut State| {
            let started = std::time::Instant::now();
            while s.console.as_ref().expect("the console runs").completing.is_some() {
                assert!(started.elapsed().as_secs() < 30, "the completion did not answer");
                s.take_console_output();
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
        };
        let console = s.console.as_mut().unwrap();
        console.edit = TextEdit::new("x = pcbnew.GetBoa");
        console.complete();
        wait_completion(&mut s);
        assert_eq!(s.console.as_ref().unwrap().edit.text, "x = pcbnew.GetBoard()", "one candidate completes the word after the last separator");
        let console = s.console.as_mut().unwrap();
        console.edit = TextEdit::new("pcbnew.Get");
        console.complete();
        wait_completion(&mut s);
        let console = s.console.as_ref().unwrap();
        assert!(console.edit.text.starts_with("pcbnew.Get"), "{:?}", console.edit.text);
        assert!(console.lines.last().is_some_and(|line| line.contains("pcbnew.GetBoard()") && line.split("  ").count() > 1), "several candidates are listed: {:?}", console.lines.last());
        s.toggle_python_console_with(python);
        assert!(s.console.is_none(), "the second press closes the console");
    }

    #[test]
    fn a_console_that_does_not_start_says_what_is_missing_and_where_to_fix_it() {
        let lines = ["Traceback (most recent call last):".to_owned(), "  File \"x.py\", line 1, in <module>".to_owned(), "ModuleNotFoundError: No module named 'kipy'".to_owned()];
        let words = super::failure_words(&lines);
        assert!(words.contains("package kipy is missing") && words.contains("pip install kipy") && !words.contains("Traceback"), "{words}");
    }

    #[test]
    fn the_word_to_complete_is_the_dotted_name_after_the_last_separator() {
        assert_eq!(completion_word("x = board.GetFileN"), "board.GetFileN");
        assert_eq!(completion_word("print(boa"), "boa");
        assert_eq!(completion_word("for n in "), "");
        assert_eq!(completion_word("é.ab"), "é.ab");
    }

    #[test]
    fn the_console_takes_the_interpreter_of_the_settings_before_the_variable_of_the_environment() {
        let mut s = State::blank();
        s.ui.common.api_interpreter_path = "C:/tools/python3.exe".to_owned();
        assert_eq!(s.python_interpreter(), PathBuf::from("C:/tools/python3.exe"));
        s.ui.common.api_interpreter_path = String::new();
        assert_eq!(s.python_interpreter(), super::super::plugin_runner::python_program());
    }
}
