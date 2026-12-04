use std::sync::{Arc, Mutex, PoisonError};

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Logs {
    pub lines: Vec<String>,
    pub dropped: usize,
    bytes: usize,
}

#[derive(Debug, Clone)]
pub struct LogSink {
    logs: Arc<Mutex<Logs>>,
    limit: usize,
}

impl LogSink {
    pub fn new(limit: usize) -> LogSink {
        LogSink { logs: Arc::default(), limit }
    }

    pub fn push(&self, line: String) {
        let mut logs = self.logs.lock().unwrap_or_else(PoisonError::into_inner);
        if logs.bytes + line.len() > self.limit {
            logs.dropped += 1;
            return;
        }
        logs.bytes += line.len();
        logs.lines.push(line);
    }

    pub fn take(&self) -> Logs {
        std::mem::take(&mut *self.logs.lock().unwrap_or_else(PoisonError::into_inner))
    }
}
