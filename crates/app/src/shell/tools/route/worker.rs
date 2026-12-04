use std::sync::mpsc::{Sender, channel};

use kelvin_engine::core::RouteLoan;
use rune::Waker;
use serde_json::Value;

pub struct Worker {
    jobs: Sender<(RouteLoan, Value)>,
}

impl Worker {
    pub fn spawn(waker: Waker) -> Worker {
        let (jobs, queue) = channel::<(RouteLoan, Value)>();
        std::thread::Builder::new()
            .name("kelvin-router".into())
            .spawn(move || {
                for (mut loan, args) in queue {
                    loan.run("route.move", &args);
                    loan.give_back();
                    waker();
                }
            })
            .expect("the router thread starts");
        Worker { jobs }
    }

    pub fn send(&self, loan: RouteLoan, args: Value) {
        let _ = self.jobs.send((loan, args));
    }
}
