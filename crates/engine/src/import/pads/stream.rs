// Port of the parts of C++ `std::istringstream`, `std::stoi` and `std::stod` that the PADS parsers rely on.

/// `std::istringstream`: extraction skips white space, a failed extraction sets the fail state, and nothing is
/// extracted while the fail state is set.
pub struct Iss<'a> {
    text: &'a str,
    pos: usize,
    fail: bool,
    eof: bool,
}

fn is_space(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r')
}

impl<'a> Iss<'a> {
    pub fn new(text: &'a str) -> Iss<'a> {
        Iss { text, pos: 0, fail: false, eof: false }
    }

    /// `iss.tellg()`: an unformatted input function, so it fails once the end of the text was reached, and gives
    /// `None` (`-1`) then.
    pub fn tellg(&mut self) -> Option<usize> {
        if self.eof {
            self.fail = true;
        }
        (!self.fail).then_some(self.pos)
    }

    /// `iss >> std::ws`.
    pub fn ws(&mut self) {
        if self.fail || self.eof {
            self.fail = true;
            return;
        }
        let bytes = self.text.as_bytes();
        while bytes.get(self.pos).is_some_and(|byte| is_space(*byte)) {
            self.pos += 1;
        }
        if self.pos >= self.text.len() {
            self.eof = true;
        }
    }

    /// `iss.clear()`.
    pub fn clear(&mut self) {
        self.fail = false;
        self.eof = false;
    }

    /// `iss.clear(); iss.seekg( pos )`: a position of `None` (`-1`) sets the fail state again.
    pub fn clear_and_seek(&mut self, pos: Option<usize>) {
        self.eof = false;
        match pos {
            Some(pos) => {
                self.fail = false;
                self.pos = pos;
            }
            None => self.fail = true,
        }
    }

    /// `iss.fail()`.
    pub fn fail(&self) -> bool {
        self.fail
    }

    /// The sentry of a formatted extraction: false when the stream cannot extract.
    fn sentry(&mut self) -> bool {
        if self.fail || self.eof {
            self.fail = true;
            return false;
        }
        let bytes = self.text.as_bytes();
        while bytes.get(self.pos).is_some_and(|byte| is_space(*byte)) {
            self.pos += 1;
        }
        if self.pos >= bytes.len() {
            self.eof = true;
            self.fail = true;
            return false;
        }
        true
    }

    /// `iss >> std::string`.
    pub fn word(&mut self, out: &mut String) {
        if !self.sentry() {
            return;
        }
        let bytes = self.text.as_bytes();
        let start = self.pos;
        while bytes.get(self.pos).is_some_and(|byte| !is_space(*byte)) {
            self.pos += 1;
        }
        if self.pos >= bytes.len() {
            self.eof = true;
        }
        *out = self.text[start..self.pos].to_string();
    }

    /// `iss >> std::string` into a fresh string, empty when the extraction fails.
    pub fn next_word(&mut self) -> String {
        let mut word = String::new();
        self.word(&mut word);
        word
    }

    /// `iss >> double`.
    pub fn f64(&mut self, out: &mut f64) {
        if !self.sentry() {
            return;
        }
        let end = float_end(self.text.as_bytes(), self.pos);
        match self.text[self.pos..end].parse::<f64>() {
            Ok(value) if end > self.pos => {
                *out = value;
                self.pos = end;
            }
            _ => {
                *out = 0.0;
                self.fail = true;
            }
        }
        if self.pos >= self.text.len() {
            self.eof = true;
        }
    }

    fn integer(&mut self) -> Option<(i64, bool)> {
        if !self.sentry() {
            return None;
        }
        let bytes = self.text.as_bytes();
        let mut end = self.pos;
        if matches!(bytes.get(end), Some(b'+' | b'-')) {
            end += 1;
        }
        let digits = end;
        while bytes.get(end).is_some_and(u8::is_ascii_digit) {
            end += 1;
        }
        if end == digits {
            self.fail = true;
            return Some((0, false));
        }
        let negative = bytes[self.pos] == b'-';
        let value = self.text[self.pos..end].parse::<i64>();
        self.pos = end;
        if self.pos >= bytes.len() {
            self.eof = true;
        }
        Some(match value {
            Ok(value) => (value, true),
            Err(_) => (if negative { i64::MIN } else { i64::MAX }, true),
        })
    }

    /// `iss >> int`.
    pub fn i32(&mut self, out: &mut i32) {
        let Some((value, parsed)) = self.integer() else { return };
        if !parsed {
            *out = 0;
        } else if let Ok(value) = i32::try_from(value) {
            *out = value;
        } else {
            *out = if value < 0 { i32::MIN } else { i32::MAX };
            self.fail = true;
        }
    }

    /// `iss >> long long`.
    pub fn i64(&mut self, out: &mut i64) {
        let Some((value, parsed)) = self.integer() else { return };
        if !parsed {
            *out = 0;
        } else {
            *out = value;
            if value == i64::MIN || value == i64::MAX {
                self.fail = true;
            }
        }
    }

    /// `iss >> char`.
    pub fn char(&mut self, out: &mut char) {
        if !self.sentry() {
            return;
        }
        let c = self.text[self.pos..].chars().next().expect("the sentry found a character");
        *out = c;
        self.pos += c.len_utf8();
        if self.pos >= self.text.len() {
            self.eof = true;
        }
    }

    /// `std::getline( iss, text )`: nothing once the fail state or the end of the text is set.
    pub fn rest(&mut self) -> String {
        if self.fail || self.eof {
            self.fail = true;
            return String::new();
        }
        let rest = self.text[self.pos..].to_string();
        self.pos = self.text.len();
        self.eof = true;
        rest
    }
}

/// The end of the longest text at `start` that has the syntax of a decimal floating point number.
fn float_end(bytes: &[u8], start: usize) -> usize {
    let mut end = start;
    if matches!(bytes.get(end), Some(b'+' | b'-')) {
        end += 1;
    }
    let mut digits = 0;
    while bytes.get(end).is_some_and(u8::is_ascii_digit) {
        end += 1;
        digits += 1;
    }
    if bytes.get(end) == Some(&b'.') {
        end += 1;
        while bytes.get(end).is_some_and(u8::is_ascii_digit) {
            end += 1;
            digits += 1;
        }
    }
    if digits == 0 {
        return start;
    }
    if matches!(bytes.get(end), Some(b'e' | b'E')) {
        let mut exp = end + 1;
        if matches!(bytes.get(exp), Some(b'+' | b'-')) {
            exp += 1;
        }
        let exp_digits = exp;
        while bytes.get(exp).is_some_and(u8::is_ascii_digit) {
            exp += 1;
        }
        if exp > exp_digits {
            end = exp;
        }
    }
    end
}

fn skip_leading_spaces(bytes: &[u8]) -> usize {
    bytes.iter().take_while(|byte| is_space(**byte)).count()
}

/// `std::stoi( text, &pos )`: the value and the length of the text it read. `None` when `std::stoi` throws.
pub fn stoi(text: &str) -> Option<(i32, usize)> {
    let bytes = text.as_bytes();
    let start = skip_leading_spaces(bytes);
    let mut end = start;
    if matches!(bytes.get(end), Some(b'+' | b'-')) {
        end += 1;
    }
    let digits = end;
    while bytes.get(end).is_some_and(u8::is_ascii_digit) {
        end += 1;
    }
    if end == digits {
        return None;
    }
    let value: i64 = text[start..end].parse().ok()?;
    Some((i32::try_from(value).ok()?, end))
}

/// `std::stoi( text, &pos, 0 )`: the prefix `0x` selects hexadecimal and `0` octal.
pub fn stoi_auto_base(text: &str) -> Option<(i32, usize)> {
    let bytes = text.as_bytes();
    let start = skip_leading_spaces(bytes);
    let mut at = start;
    let negative = bytes.get(at) == Some(&b'-');
    if matches!(bytes.get(at), Some(b'+' | b'-')) {
        at += 1;
    }
    let hex = bytes.get(at) == Some(&b'0') && matches!(bytes.get(at + 1), Some(b'x' | b'X')) && bytes.get(at + 2).is_some_and(u8::is_ascii_hexdigit);
    let (radix, first) = if hex {
        (16, at + 2)
    } else if bytes.get(at) == Some(&b'0') {
        (8, at)
    } else {
        (10, at)
    };
    let mut end = first;
    while bytes.get(end).is_some_and(|byte| (*byte as char).is_digit(radix)) {
        end += 1;
    }
    if end == first {
        return None;
    }
    let magnitude = i64::from_str_radix(&text[first..end], radix).ok()?;
    let value = if negative { -magnitude } else { magnitude };
    Some((i32::try_from(value).ok()?, end))
}

/// `std::stod( text, &pos )`: the value and the length of the text it read. `None` when `std::stod` throws.
pub fn stod(text: &str) -> Option<(f64, usize)> {
    let bytes = text.as_bytes();
    let start = skip_leading_spaces(bytes);
    let end = float_end(bytes, start);
    if end == start {
        return None;
    }
    let value: f64 = text[start..end].parse().ok()?;
    value.is_finite().then_some((value, end))
}
