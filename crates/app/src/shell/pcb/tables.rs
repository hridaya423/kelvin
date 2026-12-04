use super::*;

#[derive(Clone)]
pub(super) enum Tables {
    Ready(Carried),
    Coming(Arc<Coming>),
}

pub(super) struct Coming {
    tables: OnceLock<Carried>,
    thread: Mutex<Option<JoinHandle<Carried>>>,
}

impl Coming {
    pub(super) fn spawn(make: impl FnOnce() -> Carried + Send + 'static) -> Arc<Coming> {
        let thread = std::thread::Builder::new().name("kelvin-pick-tables".into()).spawn(make).expect("the pick tables thread starts");
        Arc::new(Coming { tables: OnceLock::new(), thread: Mutex::new(Some(thread)) })
    }

    pub(super) fn waited(&self) -> &Carried {
        self.tables.get_or_init(|| {
            let thread = self.thread.lock().unwrap_or_else(PoisonError::into_inner).take().expect("the pick tables thread is joined once");
            let started = Instant::now();
            let tables = thread.join().unwrap_or_else(|panic| std::panic::resume_unwind(panic));
            eprintln!("kelvin: pick tables wait {:.3} ms", started.elapsed().as_secs_f64() * 1000.0);
            tables
        })
    }

    pub(super) fn ready(&self) -> bool {
        self.tables.get().is_some() || self.thread.lock().unwrap_or_else(PoisonError::into_inner).as_ref().is_some_and(JoinHandle::is_finished)
    }
}

pub(super) fn spawn_pick_fill(board: &Arc<Board>, tables: &Tables, stopped: Arc<AtomicBool>) {
    let (tables, board) = (tables.clone(), board.clone());
    std::thread::Builder::new()
        .name("kelvin-pick-fill".into())
        .spawn(move || {
            let (owners, filling) = {
                let tables = tables.get();
                (tables.owners.clone(), tables.geometry.clone())
            };
            drop(tables);
            let started = Instant::now();
            owners.get_or_init(|| footprint_owners(&board));
            filling.fill(&board, || Arc::strong_count(&filling) > 1 && !stopped.load(Ordering::Relaxed));
            eprintln!("kelvin: pick geometry {:.0} ms", started.elapsed().as_secs_f64() * 1000.0);
            drop((owners, filling, board));
            super::super::relief::return_freed_pages();
        })
        .expect("the pick fill thread starts");
}

pub fn spawn_pick_job<T: Send + 'static>(pcb: &Pcb, job: impl FnOnce(&Board, &PickGeometry) -> T + Send + 'static, waker: Option<Waker>) -> (Receiver<T>, Arc<PickGeometry>) {
    let (send, done) = channel();
    let (geometry, board) = (pcb.tables.get().geometry.clone(), pcb.board().clone());
    let held = geometry.clone();
    std::thread::Builder::new()
        .name("kelvin-pick".into())
        .spawn(move || {
            let _ = send.send(job(&board, &geometry));
            if let Some(waker) = waker {
                waker();
            }
        })
        .expect("the pick thread starts");
    (done, held)
}

pub fn spawn_pick_warm(pcb: &Pcb, items: Vec<kelvin_engine::pcb::expr::item::ItemId>, pixel: f64, waker: Option<Waker>) -> Receiver<()> {
    let (send, done) = channel();
    let (geometry, board) = (pcb.tables.get().geometry.clone(), pcb.board().clone());
    std::thread::Builder::new()
        .name("kelvin-pick-warm".into())
        .spawn(move || {
            geometry.warm(&board, &items, pixel);
            let _ = send.send(());
            if let Some(waker) = waker {
                waker();
            }
        })
        .expect("the pick warm thread starts");
    done
}

#[derive(Clone)]
pub struct Carried {
    pub(super) geometry: Arc<PickGeometry>,
    pub(super) owners: Arc<OnceLock<HashMap<Kiid, usize>>>,
    pub(super) footprint_boxes: Vec<(Option<Box2I>, Option<Box2I>)>,
    pub(super) picks: Arc<Picks>,
    pub(super) nets: Arc<HashMap<i32, Vec<ItemId>>>,
}

impl Carried {
    pub(super) fn fresh(board: &Board, geometry: Arc<PickGeometry>) -> Carried {
        let (footprint_boxes, nets, picks) = std::thread::scope(|s| {
            let boxes = s.spawn(|| board.footprints.iter().map(|fp| (footprint_bbox(board, fp, false), footprint_bbox(board, fp, true))).collect());
            let nets = s.spawn(|| nets(board));
            let picks = picks(board);
            (joined(boxes), joined(nets), picks)
        });
        Carried { geometry, owners: Arc::new(OnceLock::new()), footprint_boxes, picks: Arc::new(picks), nets: Arc::new(nets) }
    }
}

fn joined<T>(thread: std::thread::ScopedJoinHandle<'_, T>) -> T {
    thread.join().unwrap_or_else(|panic| std::panic::resume_unwind(panic))
}

impl Tables {
    pub(super) fn get(&self) -> &Carried {
        match self {
            Tables::Ready(tables) => tables,
            Tables::Coming(coming) => coming.waited(),
        }
    }

    pub(super) fn get_mut(&mut self) -> &mut Carried {
        if let Tables::Coming(coming) = self {
            *self = Tables::Ready(coming.waited().clone());
        }
        match self {
            Tables::Ready(tables) => tables,
            Tables::Coming(_) => unreachable!("the pick tables were made ready"),
        }
    }
}
