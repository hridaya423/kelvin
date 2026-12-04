use std::time::Duration;

use crate::error::Failure;

pub(crate) enum Event {
    Call { op: String, args: String },
    Done(Result<String, Failure>),
    Quiet,
    Lost(String),
}

pub(crate) trait Guest {
    fn wait(&mut self, timeout: Duration) -> Event;
    fn reply(&mut self, reply: String);
    fn abandon(&mut self);
}
