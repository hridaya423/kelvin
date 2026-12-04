use std::io::Write;
use std::panic::Location;

#[track_caller]
pub fn skipped() {
    let at = Location::caller();
    let test = std::thread::current();
    let _ = writeln!(std::io::stderr(), "skipped: {} did not run, a file or program that it needs is missing ({}:{})", test.name().unwrap_or("a test"), at.file(), at.line());
}
