// Port of the wxWidgets 3.2 behaviour that KiCad 10.0.8 importers reach through wxLogMessage and wxLogError: in
// kicad-cli, wxLogStderr writes each message to stderr behind the local time ("%X", which is HH:MM:SS), and an error
// gets the prefix "Error: ". wxMessageOutputStderr adds a line feed only to a message that does not end with one.

use crate::pcb::export::Severity;

/// The lines that an importer logs, already formatted as kicad-cli prints them.
#[derive(Debug, Default)]
pub struct WxLog {
    pub lines: Vec<String>,
}

impl WxLog {
    /// `wxLogMessage`.
    pub fn message(&mut self, text: &str) {
        self.push("", text);
    }

    /// `wxLogWarning`.
    pub fn warning(&mut self, text: &str) {
        self.push("Warning: ", text);
    }

    /// `wxLogError`.
    pub fn error(&mut self, text: &str) {
        self.push("Error: ", text);
    }

    /// `WXLOG_REPORTER::Report`, the default reporter of a `PCB_IO` plugin. `wxLogInfo` prints as `wxLogMessage` does.
    pub fn report(&mut self, text: &str, severity: Severity) {
        match severity {
            Severity::Error => self.error(text),
            Severity::Warning => self.warning(text),
            Severity::Info | Severity::Action => self.message(text),
        }
    }

    fn push(&mut self, prefix: &str, text: &str) {
        let line_feed = if text.ends_with('\n') { "" } else { "\n" };
        self.lines.push(format!("{}: {prefix}{text}{line_feed}", timestamp()));
    }
}

fn timestamp() -> String {
    let (hour, minute, second) = local_time();
    format!("{hour:02}:{minute:02}:{second:02}")
}

#[cfg(windows)]
fn local_time() -> (u16, u16, u16) {
    #[repr(C)]
    #[derive(Default)]
    struct SystemTime {
        year: u16,
        month: u16,
        day_of_week: u16,
        day: u16,
        hour: u16,
        minute: u16,
        second: u16,
        milliseconds: u16,
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetLocalTime(time: *mut SystemTime);
    }
    let mut time = SystemTime::default();
    unsafe { GetLocalTime(&mut time) };
    (time.hour, time.minute, time.second)
}

#[cfg(unix)]
fn local_time() -> (u16, u16, u16) {
    unsafe extern "C" {
        fn time(out: *mut i64) -> i64;
        fn localtime_r(clock: *const i64, result: *mut [i32; 16]) -> *mut [i32; 16];
    }
    let mut tm = [0i32; 16];
    unsafe {
        let now = time(std::ptr::null_mut());
        localtime_r(&now, &mut tm);
    }
    (tm[2] as u16, tm[1] as u16, tm[0] as u16)
}
