use rune::{Key, KeyEvent, Mods};

const MAC: bool = cfg!(target_os = "macos");

pub(crate) fn primary() -> Mods {
    Mods { cmd: true, ctrl: !MAC, logo: MAC, ..Mods::default() }
}

pub(crate) fn control() -> Mods {
    Mods { cmd: !MAC, ctrl: true, ..Mods::default() }
}

pub(crate) fn event_of(chord: &str) -> KeyEvent {
    let mut mods = Mods::default();
    let mut key = None;
    for part in chord.split('+') {
        let held = match part {
            "mod" => primary(),
            "ctrl" => control(),
            "alt" => Mods { alt: true, ..Mods::default() },
            "shift" => Mods { shift: true, ..Mods::default() },
            _ => {
                key = Some(match part {
                    "enter" => Key::Enter,
                    "delete" => Key::Delete,
                    "backspace" => Key::Backspace,
                    "insert" => Key::Insert,
                    function if function.len() > 1 && function.starts_with('f') => Key::Function(function[1..].parse().expect("a function key")),
                    letter if mods.cmd => Key::Command(letter.chars().next().expect("the chord names a key")),
                    letter => Key::Text(letter.to_owned()),
                });
                continue;
            }
        };
        mods = Mods { cmd: mods.cmd || held.cmd, ctrl: mods.ctrl || held.ctrl, logo: mods.logo || held.logo, alt: mods.alt || held.alt, shift: mods.shift || held.shift };
    }
    KeyEvent { key: key.expect("the chord names a key"), mods }
}
