// Port of KiCad 10.0.8 pcbnew/drc/drc_engine.cpp (MatchDpSuffix).

/// `DRC_ENGINE::MatchDpSuffix`: the polarity of the net name (1 for `+` or `P`, -1 for `-` or `N`, 0 for none), the
/// name of the complement net, and the base name of the pair. Digits and `_` may follow the polarity character.
pub fn match_dp_suffix(net_name: &str) -> (i32, String, String) {
    let chars: Vec<char> = net_name.chars().collect();
    let mut polarity = 0;
    let mut count = 0;
    let mut complement = "";
    for &ch in chars.iter().rev() {
        count += 1;
        match ch {
            '0'..='9' | '_' => continue,
            '+' => (complement, polarity) = ("-", 1),
            '-' => (complement, polarity) = ("+", -1),
            'N' => (complement, polarity) = ("P", -1),
            'P' => (complement, polarity) = ("N", 1),
            _ => break,
        }
        break;
    }
    if polarity == 0 {
        return (0, String::new(), String::new());
    }
    let base: String = chars[..chars.len() - count].iter().collect();
    let tail: String = chars[chars.len() - (count - 1)..].iter().collect();
    (polarity, format!("{base}{complement}{tail}"), base)
}

#[cfg(test)]
mod tests {
    use super::match_dp_suffix;

    #[test]
    fn suffixes() {
        assert_eq!(match_dp_suffix("USB_D+"), (1, "USB_D-".into(), "USB_D".into()));
        assert_eq!(match_dp_suffix("CLK_N"), (-1, "CLK_P".into(), "CLK_".into()));
        assert_eq!(match_dp_suffix("LANE_P_1"), (1, "LANE_N_1".into(), "LANE_".into()));
        assert_eq!(match_dp_suffix("GND"), (0, String::new(), String::new()));
        assert_eq!(match_dp_suffix("123"), (0, String::new(), String::new()));
    }
}
