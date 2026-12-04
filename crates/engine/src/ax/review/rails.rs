use crate::font::strings::unescape_string;
use crate::pcb::board::Board;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Rail {
    Ground,
    Power(Option<f64>),
    Signal,
}

const GROUND_WORDS: [&str; 4] = ["GND", "VSS", "EARTH", "0V"];
const POWER_PREFIXES: [&str; 19] = ["VCC", "VDD", "VBUS", "VBAT", "VIN", "VSYS", "VCCIO", "AVCC", "AVDD", "DVDD", "DVCC", "VDDA", "VDDIO", "VDDQ", "VCORE", "VPP", "VMOT", "VLED", "V+"];
const SIGNAL_WORDS: [&str; 15] = ["_EN", "EN_", "ENABLE", "SENSE", "_PG", "PGOOD", "FB", "DET", "MON", "CTRL", "ADC", "_OK", "BUT", "BTN", "KEY"];

pub fn rail_of(net: &str) -> Rail {
    let shown = unescape_string(net);
    let leaf = shown.rsplit('/').next().unwrap_or(&shown).trim().to_ascii_uppercase();
    if leaf.is_empty() || leaf.starts_with("NET-(") || leaf.starts_with("UNCONNECTED-(") {
        return Rail::Signal;
    }
    if GROUND_WORDS.iter().any(|word| leaf == *word || leaf.starts_with(word) || leaf.ends_with(word)) {
        return Rail::Ground;
    }
    if SIGNAL_WORDS.iter().any(|word| leaf.contains(word)) {
        return Rail::Signal;
    }
    let volts = volts_of(&leaf);
    let signed = leaf.starts_with('+') || leaf.starts_with('-');
    if (signed && volts.is_some()) || POWER_PREFIXES.iter().any(|prefix| leaf.starts_with(prefix)) || volts.is_some() {
        return Rail::Power(volts);
    }
    Rail::Signal
}

pub fn volts_of(name: &str) -> Option<f64> {
    let chars: Vec<char> = name.chars().collect();
    for (at, &c) in chars.iter().enumerate() {
        if !c.is_ascii_digit() || (at > 0 && (chars[at - 1].is_ascii_digit() || matches!(chars[at - 1], '.' | ','))) {
            continue;
        }
        let whole: String = chars[at..].iter().take_while(|c| c.is_ascii_digit()).collect();
        let mut end = at + whole.len();
        let mut fraction = String::new();
        if matches!(chars.get(end), Some('.' | ',' | 'P')) {
            let digits: String = chars[end + 1..].iter().take_while(|c| c.is_ascii_digit()).collect();
            if !digits.is_empty() && chars.get(end + 1 + digits.len()) == Some(&'V') {
                fraction = digits;
                end += 1 + fraction.len();
            }
        }
        if chars.get(end) != Some(&'V') {
            continue;
        }
        let after: String = chars[end + 1..].iter().take_while(|c| c.is_ascii_digit()).collect();
        let before_ok = at == 0 || !chars[at - 1].is_ascii_alphabetic() || matches!(chars[at - 1], 'P' | 'V' | 'N') || !after.is_empty() || !fraction.is_empty();
        if !before_ok {
            continue;
        }
        let text = if !fraction.is_empty() {
            format!("{whole}.{fraction}")
        } else if !after.is_empty() {
            format!("{whole}.{after}")
        } else {
            whole
        };
        if let Ok(volts) = text.parse::<f64>() {
            let negative = name.starts_with('-') && at == 1;
            return Some(if negative { -volts } else { volts });
        }
    }
    None
}

pub struct Rails {
    pub of: Vec<Rail>,
}

impl Rails {
    pub fn of(board: &Board) -> Rails {
        Rails { of: board.nets.iter().enumerate().map(|(code, name)| if code == 0 { Rail::Signal } else { rail_of(name) }).collect() }
    }

    pub fn rail(&self, net: i32) -> Rail {
        usize::try_from(net).ok().and_then(|code| self.of.get(code)).copied().unwrap_or(Rail::Signal)
    }

    pub fn is_ground(&self, net: i32) -> bool {
        self.rail(net) == Rail::Ground
    }

    pub fn is_power(&self, net: i32) -> bool {
        matches!(self.rail(net), Rail::Power(_))
    }
}
