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
        match kelvin_engine::threads::spawn_or_give_back("kelvin-pick-tables", make) {
            Ok(thread) => Arc::new(Coming { tables: OnceLock::new(), thread: Mutex::new(Some(thread)) }),
            Err(make) => Arc::new(Coming { tables: OnceLock::from(make()), thread: Mutex::new(None) }),
        }
    }

    pub(super) fn waited(&self) -> &Carried {
        self.tables.get_or_init(|| {
            let thread = self.thread.lock().unwrap_or_else(PoisonError::into_inner).take().expect("the pick tables thread is joined once");
            thread.join().unwrap_or_else(|panic| std::panic::resume_unwind(panic))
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
            let filling = tables.get().geometry.clone();
            drop(tables);
            let started = Instant::now();
            if Arc::strong_count(&filling) > 1 && !stopped.load(Ordering::Relaxed) {
                filling.prepare(&board);
            }
            eprintln!("kelvin: pick geometry {:.0} ms", started.elapsed().as_secs_f64() * 1000.0);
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
        Carried { geometry, footprint_boxes, picks: Arc::new(picks), nets: Arc::new(nets) }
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

#[derive(Default)]
pub(super) struct Picks {
    keys: Vec<Kiid>,
    by_key: Vec<u32>,
    starts: Vec<u32>,
    items: Vec<ItemId>,
}

impl Picks {
    pub(super) fn get(&self, id: &Kiid) -> Option<(usize, &[ItemId])> {
        let at = self.by_key.binary_search_by(|&order| self.keys[order as usize].cmp(id)).ok()?;
        let order = self.by_key[at] as usize;
        Some((order, &self.items[self.starts[order] as usize..self.starts[order + 1] as usize]))
    }

    fn packed(picks: HashMap<Kiid, (usize, Vec<ItemId>)>) -> Picks {
        let mut entries: Vec<(Kiid, (usize, Vec<ItemId>))> = picks.into_iter().collect();
        entries.sort_unstable_by_key(|&(_, (order, _))| order);
        let mut packed = Picks {
            keys: Vec::with_capacity(entries.len()),
            by_key: Vec::new(),
            starts: Vec::with_capacity(entries.len() + 1),
            items: Vec::with_capacity(entries.iter().map(|(_, (_, items))| items.len()).sum()),
        };
        for (position, (id, (order, items))) in entries.into_iter().enumerate() {
            assert_eq!(order, position, "the orders of the pick table count from zero without a gap");
            packed.keys.push(id);
            packed.starts.push(packed.items.len() as u32);
            packed.items.extend(items);
        }
        packed.starts.push(packed.items.len() as u32);
        packed.by_key = (0..packed.keys.len() as u32).collect();
        packed.by_key.sort_unstable_by_key(|&order| packed.keys[order as usize]);
        packed
    }
}

pub(super) fn picks(board: &Board) -> Picks {
    let mut picks: HashMap<Kiid, (usize, Vec<ItemId>)> = HashMap::new();
    let mut add = |id: Kiid, item: Option<ItemId>| {
        let next = picks.len();
        picks.entry(id).or_insert_with(|| (next, Vec::new())).1.extend(item);
    };
    for id in top_level_ids(board) {
        add(id, None);
    }
    for drawing in &board.drawings {
        if let Drawing::Table(table) = drawing {
            for cell in &table.cells {
                add(cell.textbox.uuid, None);
            }
        }
    }
    for item in board_items(board) {
        let own = engine_item(item).map(|i| i.uuid(board));
        let by = owner(board, item);
        for id in by.into_iter().chain(own.filter(|&id| Some(id) != by)) {
            add(id, Some(item));
        }
    }
    let groups = super::super::groups::Groups::of_board(board);
    let group_ids: Vec<Kiid> = board.groups.iter().chain(board.footprints.iter().flat_map(|footprint| footprint.groups.iter())).map(|group| group.uuid).collect();
    for &group in &group_ids {
        let next = picks.len();
        let held: Vec<ItemId> = groups.descendants(group).into_iter().filter_map(|member| picks.get(&member)).flat_map(|(_, items)| items.iter().copied()).collect();
        picks.entry(group).or_insert_with(|| (next, Vec::new())).1.extend(held);
    }
    for generator in &board.generators {
        let next = picks.len();
        let held: Vec<ItemId> = generator.members.iter().filter_map(|member| picks.get(member)).flat_map(|(_, items)| items.iter().copied()).collect();
        picks.entry(generator.uuid).or_insert_with(|| (next, Vec::new())).1.extend(held);
    }
    Picks::packed(picks)
}
