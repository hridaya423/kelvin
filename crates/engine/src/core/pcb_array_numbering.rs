// Port of KiCad 10.0.8 common/array_axis.cpp (ARRAY_AXIS), AlphabeticFromIndex of common/increment.cpp and
// pcbnew/array_pad_number_provider.cpp (ARRAY_PAD_NUMBER_PROVIDER).

use std::collections::HashSet;

use super::pcb_array::ArrayOptions;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum NumberingType {
    Numeric,
    Hex,
    AlphaNoIosqxz,
    AlphaFull,
}

impl NumberingType {
    fn is_numeric(self) -> bool {
        matches!(self, NumberingType::Numeric | NumberingType::Hex)
    }

    fn non_unit_cols_start_at_0(self) -> bool {
        matches!(self, NumberingType::AlphaFull | NumberingType::AlphaNoIosqxz)
    }

    fn alphabet(self) -> &'static [u8] {
        match self {
            NumberingType::Numeric => b"0123456789",
            NumberingType::Hex => b"0123456789ABCDEF",
            NumberingType::AlphaNoIosqxz => b"ABCDEFGHJKLMNPRTUVWY",
            NumberingType::AlphaFull => b"ABCDEFGHIJKLMNOPQRSTUVWXYZ",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) struct ArrayAxis {
    pub(super) numbering_type: NumberingType,
    pub(super) offset: i32,
    pub(super) step: i32,
    use_lowercase: bool,
}

impl Default for ArrayAxis {
    fn default() -> ArrayAxis {
        ArrayAxis { numbering_type: NumberingType::Numeric, offset: 0, step: 1, use_lowercase: false }
    }
}

impl ArrayAxis {
    fn numbering_offset(&self, text: &str) -> Option<i32> {
        if text.is_empty() {
            return None;
        }
        let alphabet = self.numbering_type.alphabet();
        let radix = alphabet.len() as i32;
        let last = text.chars().count() - 1;
        let mut offset = 0_i32;
        for (i, ch) in text.chars().enumerate() {
            let ch = if !self.numbering_type.is_numeric() && ch.is_ascii_lowercase() { ch.to_ascii_uppercase() } else { ch };
            let mut index = alphabet.iter().position(|&letter| char::from(letter) == ch)? as i32;
            if self.numbering_type.non_unit_cols_start_at_0() && i < last {
                index += 1;
            }
            offset = offset.wrapping_mul(radix).wrapping_add(index);
        }
        Some(offset)
    }

    pub(super) fn set_offset_name(&mut self, name: &str) -> bool {
        let Some(offset) = self.numbering_offset(name) else { return false };
        self.use_lowercase = !self.numbering_type.is_numeric() && name.starts_with(|c: char| c.is_ascii_lowercase());
        self.offset = offset;
        true
    }

    pub(super) fn item_number(&self, n: i32) -> String {
        let alphabet = self.numbering_type.alphabet();
        let mut n = self.offset.wrapping_add(self.step.wrapping_mul(n)) as usize;
        let radix = alphabet.len();
        let zero_based_non_unit_cols = self.numbering_type.non_unit_cols_start_at_0();
        let mut digits = Vec::new();
        let mut first_round = true;
        loop {
            let mut digit = n % radix;
            if zero_based_non_unit_cols && !first_round {
                digit = (digit + radix - 1) % radix;
            }
            digits.push(alphabet[digit]);
            n /= radix;
            first_round = false;
            if n == 0 {
                break;
            }
        }
        digits.reverse();
        let text = String::from_utf8(digits).expect("an alphabet is ASCII");
        if self.use_lowercase { text.to_lowercase() } else { text }
    }
}

pub(super) struct ArrayPadNumberProvider<'a> {
    options: &'a ArrayOptions,
    existing: HashSet<String>,
    current_index: i32,
}

impl<'a> ArrayPadNumberProvider<'a> {
    pub(super) fn new(existing_pad_numbers: &HashSet<String>, options: &'a ArrayOptions) -> ArrayPadNumberProvider<'a> {
        let existing = if options.numbering_start_is_specified() { HashSet::new() } else { existing_pad_numbers.clone() };
        ArrayPadNumberProvider { options, existing, current_index: 0 }
    }

    pub(super) fn next_pad_number(&mut self) -> String {
        loop {
            let number = self.options.item_number(self.current_index);
            self.current_index += 1;
            if !self.existing.contains(&number) {
                return number;
            }
        }
    }
}
