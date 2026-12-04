#[cfg(all(target_os = "macos", not(test)))]
pub(super) fn ring() {
    #[link(name = "AppKit", kind = "framework")]
    unsafe extern "C" {
        safe fn NSBeep();
    }
    NSBeep();
}

#[cfg(all(windows, not(test)))]
pub(super) fn ring() {
    #[link(name = "user32")]
    unsafe extern "system" {
        safe fn MessageBeep(kind: u32) -> i32;
    }
    MessageBeep(0);
}

#[cfg(not(any(test, target_os = "macos", windows)))]
pub(super) fn ring() {}

#[cfg(test)]
thread_local! {
    pub(super) static RUNG: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

#[cfg(test)]
pub(super) fn ring() {
    RUNG.set(RUNG.get() + 1);
}
