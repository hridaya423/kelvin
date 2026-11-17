// Port of KiCad 10.0.8 pcbnew/router/time_limit.h and time_limit.cpp.

use std::time::Instant;

#[derive(Clone, Copy, Debug)]
pub struct TimeLimit {
    limit_ms: i32,
    start_tics: Instant,
}

impl TimeLimit {
    pub fn new(milliseconds: i32) -> TimeLimit {
        TimeLimit { limit_ms: milliseconds, start_tics: Instant::now() }
    }

    pub fn expired(&self) -> bool {
        self.start_tics.elapsed().as_millis() as i64 >= self.limit_ms as i64
    }

    pub fn restart(&mut self) {
        self.start_tics = Instant::now();
    }

    pub fn set(&mut self, milliseconds: i32) {
        self.limit_ms = milliseconds;
    }

    pub fn get(&self) -> i32 {
        self.limit_ms
    }
}

impl Default for TimeLimit {
    fn default() -> TimeLimit {
        TimeLimit::new(0)
    }
}
