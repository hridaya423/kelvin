// Port of KiCad 10.0.8 common/kiid.cpp.

use std::fmt;
use std::hash::{BuildHasher, Hasher, RandomState};

#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub struct Kiid(pub [u8; 16]);

impl Kiid {
    pub const NIL: Kiid = Kiid([0; 16]);

    pub fn random() -> Kiid {
        let mut bytes = [0u8; 16];
        bytes[..8].copy_from_slice(&RandomState::new().build_hasher().finish().to_le_bytes());
        bytes[8..].copy_from_slice(&RandomState::new().build_hasher().finish().to_le_bytes());
        bytes[6] = (bytes[6] & 0x0f) | 0x40;
        bytes[8] = (bytes[8] & 0x3f) | 0x80;
        Kiid(bytes)
    }

    /// Reads a UUID or a legacy timestamp of up to eight hex digits.
    /// KiCad replaces text it cannot read with a random identifier; the caller does the same with `Kiid::random`.
    pub fn parse(text: &str) -> Option<Kiid> {
        let is_hex = |s: &str| s.bytes().all(|b| b.is_ascii_hexdigit());
        if !text.is_empty() && text.len() <= 8 && is_hex(text) {
            let mut bytes = [0u8; 16];
            let padded = format!("{text:0>8}");
            for i in 0..4 {
                bytes[12 + i] = u8::from_str_radix(&padded[i * 2..i * 2 + 2], 16).expect("hex digits");
            }
            return Some(Kiid(bytes));
        }
        let hex: String = text.chars().filter(|c| *c != '-').collect();
        let hyphens_in_place = text.len() == 32 || (text.len() == 36 && [8, 13, 18, 23].iter().all(|i| text.as_bytes()[*i] == b'-'));
        if hex.len() != 32 || !is_hex(&hex) || !hyphens_in_place {
            return None;
        }
        let mut bytes = [0u8; 16];
        for (i, byte) in bytes.iter_mut().enumerate() {
            *byte = u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).expect("hex digits");
        }
        Some(Kiid(bytes))
    }

    pub fn as_legacy_timestamp(&self) -> u32 {
        u32::from_be_bytes([self.0[12], self.0[13], self.0[14], self.0[15]])
    }

    /// `KIID::Increment`: adds one to the identifier as a big-endian number.
    pub fn increment(&mut self) {
        for byte in self.0.iter_mut().rev() {
            *byte = byte.wrapping_add(1);
            if *byte != 0 {
                break;
            }
        }
    }

    /// `KIID::Combine`: the bytes of both identifiers exclusive-ored.
    pub fn combine(first: &Kiid, second: &Kiid) -> Kiid {
        Kiid(std::array::from_fn(|i| first.0[i] ^ second.0[i]))
    }
}

impl fmt::Display for Kiid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (i, byte) in self.0.iter().enumerate() {
            if matches!(i, 4 | 6 | 8 | 10) {
                f.write_str("-")?;
            }
            write!(f, "{byte:02x}")?;
        }
        Ok(())
    }
}

impl fmt::Debug for Kiid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Kiid({self})")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_uuids_and_legacy_timestamps() {
        let text = "a1b2c3d4-e5f6-4789-8abc-def012345678";
        assert_eq!(Kiid::parse(text).unwrap().to_string(), text);
        assert_eq!(Kiid::parse("5F0A1B2C").unwrap().to_string(), "00000000-0000-0000-0000-00005f0a1b2c");
        assert_eq!(Kiid::parse("1B2C").unwrap().as_legacy_timestamp(), 0x1b2c);
        assert_eq!(Kiid::parse("not-a-uuid"), None);
        assert_ne!(Kiid::random(), Kiid::random());
    }
}
