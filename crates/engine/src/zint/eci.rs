// Port of zint 2.15.0.9 backend/eci.c (is_eci_convertible, utf8_to_eci for ECI 0 and 3, u_sjis_int, sjis_utf8). KiCad sets ECI 26 or none, so
// the other single-byte and multibyte conversions of utf8_to_eci are not reached.

use super::common::{decode_utf8, utf8_to_unicode_bmp};
use super::sjis_tables::{SJIS_MB, SJIS_U, SJIS_URO_MB_IND, SJIS_URO_U};
use super::{error, ZintError};

pub fn is_eci_convertible(eci: i32) -> bool {
    !(eci == 26 || (eci > 35 && eci != 170))
}

/// `utf8_to_eci` for ECI 0 and 3 (ISO/IEC 8859-1).
pub fn utf8_to_eci(eci: i32, source: &[u8]) -> Result<Vec<u8>, ()> {
    assert!(eci == 0 || eci == 3, "only ISO/IEC 8859-1 is reachable from PCB_BARCODE");
    let mut dest = Vec::with_capacity(source.len());
    let (mut state, mut codepoint) = (0, 0);
    let mut in_posn = 0;
    while in_posn < source.len() {
        loop {
            decode_utf8(&mut state, &mut codepoint, source[in_posn]);
            in_posn += 1;
            if !(in_posn < source.len() && state != 0 && state != 12) {
                break;
            }
        }
        if state != 0 {
            return Err(());
        }
        if codepoint >= 0x80 && !(0xA0..0x100).contains(&codepoint) {
            return Err(());
        }
        dest.push(codepoint as u8);
    }
    Ok(dest)
}

fn lookup_uro(u: u32) -> Option<u32> {
    let u2 = ((u - 0x4E00) >> 4) as usize;
    let v = 1u32 << (u & 0xF);
    let bits = SJIS_URO_U[u2] as u32;
    if bits & v == 0 {
        return None;
    }
    let prior = (bits & (v - 1)).count_ones() as usize;
    Some(SJIS_MB[SJIS_URO_MB_IND[u2] as usize + prior] as u32)
}

/// `u_sjis_int`.
pub fn u_sjis_int(u: u32) -> Option<u32> {
    if u < 0x80 && u != 0x5C && u != 0x7E {
        return Some(u);
    }
    if (0x4E00..=0xDFFF).contains(&u) {
        if u >= 0x9FB0 {
            return None;
        }
        return lookup_uro(u);
    }
    if (0xE000..=0xE757).contains(&u) {
        let u2 = u - 0xE000;
        let dv = u2 / 188;
        let md = u2 - dv * 188;
        return Some(((dv + 0xF0) << 8) | (md + 0x40 + (md >= 0x3F) as u32));
    }
    if u >= SJIS_U[0] as u32 && u <= SJIS_U[SJIS_U.len() - 1] as u32 {
        let (mut s, mut e) = (0i32, SJIS_U.len() as i32 - 1);
        while s <= e {
            let m = (s + e) >> 1;
            let mu = SJIS_U[m as usize] as u32;
            if mu < u {
                s = m + 1;
            } else if mu > u {
                e = m - 1;
            } else {
                let index = if u >= 0x4E00 { m as usize + 6356 } else { m as usize };
                return Some(SJIS_MB[index] as u32);
            }
        }
    }
    None
}

/// `sjis_utf8`.
pub fn sjis_utf8(source: &[u8]) -> Result<Vec<u32>, ZintError> {
    let unicode = utf8_to_unicode_bmp(source)?;
    unicode.into_iter().map(|u| u_sjis_int(u).ok_or_else(|| error(800, "Invalid character in input"))).collect()
}
