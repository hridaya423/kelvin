use std::sync::mpsc::{Sender, channel};

use kelvin_engine::core::RouteLoan;
use rune::Waker;
use serde_json::Value;

pub struct Worker {
    jobs: Sender<(RouteLoan, Vec<(&'static str, Value)>)>,
}

impl Worker {
    pub fn spawn(waker: Waker) -> Worker {
        let (jobs, queue) = channel::<(RouteLoan, Vec<(&'static str, Value)>)>();
        std::thread::Builder::new()
            .name("kelvin-router".into())
            .spawn(move || {
                for (mut loan, steps) in queue {
                    for (name, args) in &steps {
                        loan.run(name, args);
                    }
                    loan.give_back();
                    waker();
                }
            })
            .expect("the router thread starts");
        Worker { jobs }
    }

    pub fn send(&self, loan: RouteLoan, steps: Vec<(&'static str, Value)>) {
        let _ = self.jobs.send((loan, steps));
    }
}
