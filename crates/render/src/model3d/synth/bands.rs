use super::names::ohms;
use super::palette::{self, Finish};

const DIGITS: [Finish; 10] = [
    palette::BAND_BLACK,
    palette::BAND_BROWN,
    palette::BAND_RED,
    palette::BAND_ORANGE,
    palette::BAND_YELLOW,
    palette::BAND_GREEN,
    palette::BAND_BLUE,
    palette::BAND_VIOLET,
    palette::BAND_GREY,
    palette::BAND_WHITE,
];

pub struct Code {
    pub bands: Vec<Finish>,
    pub precision: bool,
}

pub fn resistor(value: &str) -> Option<Code> {
    let ohms = ohms(value)?;
    if ohms == 0.0 {
        return Some(Code { bands: vec![palette::BAND_BLACK], precision: false });
    }
    let precision = value.contains("0.1%") || value.contains("1%") || {
        let mut mantissa = ohms;
        while mantissa >= 100.0 {
            mantissa /= 10.0;
        }
        while mantissa < 10.0 {
            mantissa *= 10.0;
        }
        (mantissa - mantissa.round()).abs() > 1e-6
    };
    let significant = if precision { 3 } else { 2 };
    let floor = 10f64.powi(significant - 1);
    let mut mantissa = ohms;
    let mut exponent = 0i32;
    while mantissa >= floor * 10.0 - 1e-6 {
        mantissa /= 10.0;
        exponent += 1;
    }
    while mantissa < floor - 1e-6 {
        mantissa *= 10.0;
        exponent -= 1;
    }
    let digits = mantissa.round() as u64;
    let mut bands: Vec<Finish> = (0..significant).rev().map(|place| DIGITS[(digits / 10u64.pow(place as u32) % 10) as usize]).collect();
    bands.push(match exponent {
        -2 => palette::BAND_SILVER,
        -1 => palette::BAND_GOLD,
        0..=9 => DIGITS[exponent as usize],
        _ => return None,
    });
    bands.push(if precision { palette::BAND_BROWN } else { palette::BAND_GOLD });
    Some(Code { bands, precision })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(value: &str) -> Vec<&'static str> {
        resistor(value).map_or_else(Vec::new, |code| code.bands.iter().map(|band| &band.name[5..]).collect())
    }

    #[test]
    fn bands_follow_the_resistor_colour_code() {
        assert_eq!(names("4.7k"), ["yellow", "violet", "red", "gold"]);
        assert_eq!(names("10k"), ["brown", "black", "orange", "gold"]);
        assert_eq!(names("220"), ["red", "red", "brown", "gold"]);
        assert_eq!(names("1R"), ["brown", "black", "gold", "gold"]);
        assert_eq!(names("4.99k"), ["yellow", "white", "white", "brown", "brown"]);
        assert!(names("POT").is_empty());
    }
}
