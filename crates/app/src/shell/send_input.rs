use std::time::{Duration, Instant};

use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBDINPUT, KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP, KEYEVENTF_UNICODE, MOUSE_EVENT_FLAGS, MOUSEEVENTF_ABSOLUTE, MOUSEEVENTF_LEFTDOWN,
    MOUSEEVENTF_LEFTUP, MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP, MOUSEEVENTF_MOVE, MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP, MOUSEINPUT, SendInput, VIRTUAL_KEY,
};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, FindWindowW, GetClassNameW, GetSystemMetrics, GetWindowTextW, GetWindowThreadProcessId, IsWindowVisible, PostMessageW, SM_CXSCREEN, SM_CYSCREEN, WM_CLOSE,
};
use windows::core::{BOOL, PCWSTR};

#[derive(Clone, Copy)]
pub enum Button {
    Left,
    Middle,
    Right,
}

fn send(inputs: &[INPUT]) {
    let sent = unsafe { SendInput(inputs, std::mem::size_of::<INPUT>() as i32) };
    assert_eq!(sent as usize, inputs.len(), "SendInput was blocked: run this test on the desktop of the user");
}

fn keyboard(key: VIRTUAL_KEY, unit: u16, flags: KEYBD_EVENT_FLAGS) -> INPUT {
    INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: key, wScan: unit, dwFlags: flags, time: 0, dwExtraInfo: 0 } } }
}

fn mouse(flags: MOUSE_EVENT_FLAGS, x: i32, y: i32) -> INPUT {
    INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { dx: x, dy: y, mouseData: 0, dwFlags: flags, time: 0, dwExtraInfo: 0 } } }
}

pub fn type_text(text: &str) {
    for unit in text.encode_utf16() {
        send(&[keyboard(VIRTUAL_KEY(0), unit, KEYEVENTF_UNICODE), keyboard(VIRTUAL_KEY(0), unit, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP)]);
        std::thread::sleep(Duration::from_millis(4));
    }
}

pub fn key_down(key: VIRTUAL_KEY) {
    send(&[keyboard(key, 0, KEYBD_EVENT_FLAGS(0))]);
}

pub fn key_up(key: VIRTUAL_KEY) {
    send(&[keyboard(key, 0, KEYEVENTF_KEYUP)]);
}

pub fn key_press(key: VIRTUAL_KEY) {
    key_down(key);
    key_up(key);
}

pub fn move_to(x: i32, y: i32) {
    let (width, height) = unsafe { (GetSystemMetrics(SM_CXSCREEN).max(2), GetSystemMetrics(SM_CYSCREEN).max(2)) };
    let scale = |position: i32, extent: i32| (f64::from(position) * 65535.0 / f64::from(extent - 1)).round() as i32;
    send(&[mouse(MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE, scale(x, width), scale(y, height))]);
}

pub fn button_down(button: Button) {
    send(&[mouse(
        match button {
            Button::Left => MOUSEEVENTF_LEFTDOWN,
            Button::Middle => MOUSEEVENTF_MIDDLEDOWN,
            Button::Right => MOUSEEVENTF_RIGHTDOWN,
        },
        0,
        0,
    )]);
}

pub fn button_up(button: Button) {
    send(&[mouse(
        match button {
            Button::Left => MOUSEEVENTF_LEFTUP,
            Button::Middle => MOUSEEVENTF_MIDDLEUP,
            Button::Right => MOUSEEVENTF_RIGHTUP,
        },
        0,
        0,
    )]);
}

pub fn drag(button: Button, from: (i32, i32), to: (i32, i32), steps: i32) {
    move_to(from.0, from.1);
    std::thread::sleep(Duration::from_millis(50));
    button_down(button);
    for step in 1..=steps {
        std::thread::sleep(Duration::from_millis(16));
        move_to(from.0 + (to.0 - from.0) * step / steps, from.1 + (to.1 - from.1) * step / steps);
    }
    std::thread::sleep(Duration::from_millis(50));
    button_up(button);
}

pub fn wait_for_window(title: &str, seconds: u64) -> bool {
    let wide: Vec<u16> = title.encode_utf16().chain(std::iter::once(0)).collect();
    let started = Instant::now();
    while started.elapsed() < Duration::from_secs(seconds) {
        if unsafe { FindWindowW(PCWSTR::null(), PCWSTR(wide.as_ptr())) }.is_ok() {
            std::thread::sleep(Duration::from_millis(400));
            return true;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    false
}

pub struct TopWindow {
    pub window: HWND,
    pub class: String,
    pub title: String,
    pub process: u32,
    pub visible: bool,
}

pub fn top_windows() -> Vec<TopWindow> {
    unsafe extern "system" fn visit(window: HWND, parameter: LPARAM) -> BOOL {
        let found = unsafe { &mut *(parameter.0 as *mut Vec<TopWindow>) };
        let mut class = [0u16; 64];
        let class_length = unsafe { GetClassNameW(window, &mut class) }.max(0) as usize;
        let mut title = [0u16; 512];
        let title_length = unsafe { GetWindowTextW(window, &mut title) }.max(0) as usize;
        let mut process = 0;
        unsafe { GetWindowThreadProcessId(window, Some(&mut process)) };
        found.push(TopWindow {
            window,
            class: String::from_utf16_lossy(&class[..class_length]),
            title: String::from_utf16_lossy(&title[..title_length]),
            process,
            visible: unsafe { IsWindowVisible(window) }.as_bool(),
        });
        BOOL(1)
    }
    let mut found = Vec::new();
    let _ = unsafe { EnumWindows(Some(visit), LPARAM(&mut found as *mut Vec<TopWindow> as isize)) };
    found
}

fn explorer_windows(folder: &str) -> Vec<HWND> {
    top_windows()
        .into_iter()
        .filter(|top| top.class == "CabinetWClass" && (top.title == folder || top.title.strip_prefix(folder).is_some_and(|rest| rest.starts_with(" - "))))
        .map(|top| top.window)
        .collect()
}

pub fn visible_titles_containing(fragment: &str) -> Vec<String> {
    top_windows().into_iter().filter(|top| top.visible && top.title.contains(fragment)).map(|top| top.title).collect()
}

pub fn wait_for_title_containing(fragment: &str, seconds: u64) -> Option<String> {
    let started = Instant::now();
    while started.elapsed() < Duration::from_secs(seconds) {
        if let Some(title) = visible_titles_containing(fragment).into_iter().next() {
            std::thread::sleep(Duration::from_millis(400));
            return Some(title);
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    None
}

pub fn close_windows_titled_containing(fragment: &str) -> usize {
    let windows = top_windows().into_iter().filter(|top| top.visible && top.title.contains(fragment));
    windows.filter(|top| unsafe { PostMessageW(Some(top.window), WM_CLOSE, WPARAM(0), LPARAM(0)) }.is_ok()).count()
}

pub fn process_window_titles(process: u32) -> Vec<String> {
    top_windows().into_iter().filter(|top| top.process == process && top.visible && !top.title.is_empty()).map(|top| top.title).collect()
}

pub fn wait_for_process_window_title(process: u32, wanted: &str, seconds: u64) -> bool {
    let started = Instant::now();
    while started.elapsed() < Duration::from_secs(seconds) {
        if process_window_titles(process).iter().any(|title| title == wanted) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    false
}

pub fn wait_for_explorer_window(folder: &str, seconds: u64) -> bool {
    let started = Instant::now();
    while started.elapsed() < Duration::from_secs(seconds) {
        if !explorer_windows(folder).is_empty() {
            std::thread::sleep(Duration::from_millis(400));
            return true;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    false
}

pub fn close_explorer_windows(folder: &str) -> usize {
    explorer_windows(folder).into_iter().filter(|window| unsafe { PostMessageW(Some(*window), WM_CLOSE, WPARAM(0), LPARAM(0)) }.is_ok()).count()
}
