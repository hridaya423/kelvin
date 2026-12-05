use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::mpsc::{Sender, channel};

use kelvin_engine::core::RouteLoan;
use rune::Waker;
use serde_json::Value;

pub type Job = (RouteLoan, Vec<(&'static str, Value)>);
type Run = fn(&mut RouteLoan, &str, &Value);

pub struct Worker {
    jobs: Sender<Job>,
}

impl Worker {
    pub fn spawn(waker: Waker) -> Worker {
        Worker::spawn_with(waker, RouteLoan::run)
    }

    pub fn spawn_with(waker: Waker, run: Run) -> Worker {
        let (jobs, queue) = channel::<Job>();
        std::thread::Builder::new()
            .name("kelvin-router".into())
            .spawn(move || {
                for (mut loan, steps) in queue {
                    let ran = catch_unwind(AssertUnwindSafe(|| {
                        for (name, args) in &steps {
                            run(&mut loan, name, args);
                        }
                    }));
                    if let Err(panic) = ran {
                        let why = panic.downcast_ref::<&str>().map(|why| why.to_string()).or_else(|| panic.downcast_ref::<String>().cloned()).unwrap_or_default();
                        loan.fail(&why);
                    }
                    loan.give_back();
                    waker();
                }
            })
            .expect("the router thread starts");
        Worker { jobs }
    }

    pub fn send(&self, job: Job) -> Result<(), Job> {
        self.jobs.send(job).map_err(|gone| gone.0)
    }
}
