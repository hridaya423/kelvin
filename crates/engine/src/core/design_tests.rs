use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock};

use super::{LiveConnectivity, board_connectivity};

#[test]
fn a_ratsnest_rebuild_needs_no_global_rayon_worker_while_every_worker_waits_on_it() {
    let path = PathBuf::from(std::env::var("KELVIN_REF").expect("KELVIN_REF is set in .cargo/config.toml")).join("kicad/demos/pic_programmer/pic_programmer.kicad_pcb");
    let (sender, receiver) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut board = Arc::new(crate::pcb::parse_board(&std::fs::read_to_string(path).unwrap()).unwrap());
        let (data, stale) = board_connectivity(&mut board);
        let mut live = LiveConnectivity::new(data);
        let workers = rayon::current_num_threads();
        let gate = Arc::new((Mutex::new(false), Condvar::new()));
        let arrived = Arc::new(AtomicUsize::new(0));
        let shared: Arc<OnceLock<LiveConnectivity>> = Arc::new(OnceLock::new());
        let (done, finished) = std::sync::mpsc::channel();
        for _ in 0..workers {
            let (gate, arrived, shared, done) = (gate.clone(), arrived.clone(), shared.clone(), done.clone());
            rayon::spawn(move || {
                arrived.fetch_add(1, Ordering::SeqCst);
                let (open, opened) = &*gate;
                drop(opened.wait_while(open.lock().unwrap(), |open| !*open).unwrap());
                shared.get().expect("the test shares the connectivity before it opens the gate").get();
                done.send(()).unwrap();
            });
        }
        while arrived.load(Ordering::SeqCst) < workers {
            std::thread::yield_now();
        }
        live.rebuild_ratsnest_later(board, stale);
        assert!(shared.set(live).is_ok());
        *gate.0.lock().unwrap() = true;
        gate.1.notify_all();
        for _ in 0..workers {
            finished.recv().unwrap();
        }
        sender.send(()).unwrap();
    });
    assert!(receiver.recv_timeout(std::time::Duration::from_secs(120)).is_ok(), "the ratsnest thread waits for a rayon worker while every worker waits on the connectivity");
}
