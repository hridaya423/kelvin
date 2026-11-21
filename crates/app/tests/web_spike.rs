#![cfg(windows)]

use std::process::Command;

#[test]
#[ignore = "opens an off-screen window for about 15 seconds"]
fn a_web_view_child_window_follows_its_rune_element_takes_focus_and_follows_the_frame_theme() {
    let out = std::env::temp_dir().join(format!("kelvin-web-spike-out-{}", std::process::id()));
    std::fs::create_dir_all(&out).unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_web_spike"));
    command.env("KELVIN_WEB_SPIKE_OUT", &out);
    if std::env::var_os("KELVIN_WEB_SPIKE_ON_SCREEN").is_some() {
        command.arg("--on-screen");
    }
    let output = command.output().unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    println!("{stdout}");
    assert!(output.status.success(), "the proof failed:\n{stdout}\n{}", String::from_utf8_lossy(&output.stderr));
    assert!(stdout.contains("web_spike result: 20 of 20 checks pass"), "{stdout}");
    let _ = std::fs::remove_dir_all(&out);
}
