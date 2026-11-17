// Port of zint 2.15.0.9 backend/dmatrix.c (Data Matrix ECC 200 with the default minimal encodation of dm_minimalenc; the FAST_MODE
// look-ahead encodation dm_isoenc, Structured Append, GS1, and Reader Initialisation are not reached from PCB_BARCODE).

use super::common::{ctoi, Symbol};
use super::dmatrix_tables::*;
use super::reedsol::Rs;
use super::{error, ZintError};

const DM_ASCII: u8 = 1;
const DM_C40: u8 = 2;
const DM_TEXT: u8 = 3;
const DM_X12: u8 = 4;
const DM_EDIFACT: u8 = 5;
const DM_BASE256: u8 = 6;
const DM_NUM_MODES: usize = 6;
const DMSIZESCOUNT: usize = 48;
const DMINTSYMBOL144: usize = 47;

fn placement_bit(array: &mut [i32], nr: i32, nc: i32, mut r: i32, mut c: i32, p: i32, b: i32) {
    if r < 0 {
        r += nr;
        c += 4 - ((nr + 4) % 8);
    }
    if c < 0 {
        c += nc;
        r += 4 - ((nc + 4) % 8);
    }
    if r >= nr {
        r -= nr;
    }
    array[(r * nc + c) as usize] = (p << 3) + b;
}

fn placement_block(array: &mut [i32], nr: i32, nc: i32, r: i32, c: i32, p: i32) {
    placement_bit(array, nr, nc, r - 2, c - 2, p, 7);
    placement_bit(array, nr, nc, r - 2, c - 1, p, 6);
    placement_bit(array, nr, nc, r - 1, c - 2, p, 5);
    placement_bit(array, nr, nc, r - 1, c - 1, p, 4);
    placement_bit(array, nr, nc, r - 1, c, p, 3);
    placement_bit(array, nr, nc, r, c - 2, p, 2);
    placement_bit(array, nr, nc, r, c - 1, p, 1);
    placement_bit(array, nr, nc, r, c, p, 0);
}

fn placement_corner_a(array: &mut [i32], nr: i32, nc: i32, p: i32) {
    placement_bit(array, nr, nc, nr - 1, 0, p, 7);
    placement_bit(array, nr, nc, nr - 1, 1, p, 6);
    placement_bit(array, nr, nc, nr - 1, 2, p, 5);
    placement_bit(array, nr, nc, 0, nc - 2, p, 4);
    placement_bit(array, nr, nc, 0, nc - 1, p, 3);
    placement_bit(array, nr, nc, 1, nc - 1, p, 2);
    placement_bit(array, nr, nc, 2, nc - 1, p, 1);
    placement_bit(array, nr, nc, 3, nc - 1, p, 0);
}

fn placement_corner_b(array: &mut [i32], nr: i32, nc: i32, p: i32) {
    placement_bit(array, nr, nc, nr - 3, 0, p, 7);
    placement_bit(array, nr, nc, nr - 2, 0, p, 6);
    placement_bit(array, nr, nc, nr - 1, 0, p, 5);
    placement_bit(array, nr, nc, 0, nc - 4, p, 4);
    placement_bit(array, nr, nc, 0, nc - 3, p, 3);
    placement_bit(array, nr, nc, 0, nc - 2, p, 2);
    placement_bit(array, nr, nc, 0, nc - 1, p, 1);
    placement_bit(array, nr, nc, 1, nc - 1, p, 0);
}

fn placement_corner_c(array: &mut [i32], nr: i32, nc: i32, p: i32) {
    placement_bit(array, nr, nc, nr - 3, 0, p, 7);
    placement_bit(array, nr, nc, nr - 2, 0, p, 6);
    placement_bit(array, nr, nc, nr - 1, 0, p, 5);
    placement_bit(array, nr, nc, 0, nc - 2, p, 4);
    placement_bit(array, nr, nc, 0, nc - 1, p, 3);
    placement_bit(array, nr, nc, 1, nc - 1, p, 2);
    placement_bit(array, nr, nc, 2, nc - 1, p, 1);
    placement_bit(array, nr, nc, 3, nc - 1, p, 0);
}

fn placement_corner_d(array: &mut [i32], nr: i32, nc: i32, p: i32) {
    placement_bit(array, nr, nc, nr - 1, 0, p, 7);
    placement_bit(array, nr, nc, nr - 1, nc - 1, p, 6);
    placement_bit(array, nr, nc, 0, nc - 3, p, 5);
    placement_bit(array, nr, nc, 0, nc - 2, p, 4);
    placement_bit(array, nr, nc, 0, nc - 1, p, 3);
    placement_bit(array, nr, nc, 1, nc - 3, p, 2);
    placement_bit(array, nr, nc, 1, nc - 2, p, 1);
    placement_bit(array, nr, nc, 1, nc - 1, p, 0);
}

/// `dm_placement`: the Annex F placement algorithm.
fn placement(array: &mut [i32], nr: i32, nc: i32) {
    let mut p = 1;
    let mut r = 4;
    let mut c = 0;
    loop {
        if r == nr && c == 0 {
            placement_corner_a(array, nr, nc, p);
            p += 1;
        }
        if r == nr - 2 && c == 0 && nc % 4 != 0 {
            placement_corner_b(array, nr, nc, p);
            p += 1;
        }
        if r == nr - 2 && c == 0 && nc % 8 == 4 {
            placement_corner_c(array, nr, nc, p);
            p += 1;
        }
        if r == nr + 4 && c == 2 && nc % 8 == 0 {
            placement_corner_d(array, nr, nc, p);
            p += 1;
        }
        loop {
            if r < nr && c >= 0 && array[(r * nc + c) as usize] == 0 {
                placement_block(array, nr, nc, r, c, p);
                p += 1;
            }
            r -= 2;
            c += 2;
            if !(r >= 0 && c < nc) {
                break;
            }
        }
        r += 1;
        c += 3;
        loop {
            if r >= 0 && c < nc && array[(r * nc + c) as usize] == 0 {
                placement_block(array, nr, nc, r, c, p);
                p += 1;
            }
            r += 2;
            c -= 2;
            if !(r < nr && c >= 0) {
                break;
            }
        }
        r += 3;
        c += 1;
        if !(r < nr || c < nc) {
            break;
        }
    }
    let last = (nr * nc - 1) as usize;
    if array[last] == 0 {
        array[last] = 1;
        array[(nr * nc - nc - 2) as usize] = 1;
    }
}

/// `dm_ecc`: calculate and append the ECC codewords, and interleave.
fn ecc(binary: &mut [u8], bytes: usize, datablock: usize, rsblock: usize, skew: bool) {
    let blocks = (bytes + 2) / datablock;
    let rsblocks = rsblock * blocks;
    let rs = Rs::new(0x12d, rsblock, 1);
    for b in 0..blocks {
        let buf: Vec<u8> = (b..bytes).step_by(blocks).map(|n| binary[n]).collect();
        let ecc = rs.encode(&buf);
        let mut p = 0;
        let mut n = b;
        while n < rsblocks {
            if skew {
                if b < 8 {
                    binary[bytes + n + 2] = ecc[p];
                } else {
                    binary[bytes + n - 8] = ecc[p];
                }
            } else {
                binary[bytes + n] = ecc[p];
            }
            n += blocks;
            p += 1;
        }
    }
}

fn is_c40(input: u8) -> bool {
    if input <= b'9' {
        return input >= b'0' || input == b' ';
    }
    input.is_ascii_uppercase()
}

fn is_text(input: u8) -> bool {
    if input <= b'9' {
        return input >= b'0' || input == b' ';
    }
    input.is_ascii_lowercase()
}

fn is_c40text(current_mode: u8, input: u8) -> bool {
    if current_mode == DM_C40 {
        is_c40(input)
    } else {
        is_text(input)
    }
}

fn is_x12(input: u8) -> bool {
    is_c40(input) || input == 13 || input == b'*' || input == b'>'
}

fn is_edifact(input: u8) -> bool {
    (b' '..=b'^').contains(&input)
}

/// `dm_get_symbolsize` with `option_2` and `option_3` unset.
fn get_symbolsize(minimum: usize) -> usize {
    if minimum > 1304 {
        return if minimum <= 1558 { DMSIZESCOUNT - 1 } else { 0 };
    }
    let mut i = if minimum >= 62 { 23 } else { 0 };
    while minimum > DM_MATRIXBYTES[i] as usize {
        i += 1;
    }
    while DM_ISDMRE[i] != 0 {
        i += 1;
    }
    i
}

/// `dm_codewords_remaining`: may be negative.
fn codewords_remaining(tp: usize, process_p: usize) -> i32 {
    let symbolsize = get_symbolsize(tp + process_p);
    DM_MATRIXBYTES[symbolsize] as i32 - tp as i32
}

/// `dm_c40text_cnt`.
fn c40text_cnt(current_mode: u8, input: u8) -> i32 {
    let mut cnt = 1;
    let mut input = input;
    if input & 0x80 != 0 {
        cnt += 2;
        input -= 128;
    }
    if (current_mode == DM_C40 && DM_C40_SHIFT[input as usize] != 0) || (current_mode == DM_TEXT && DM_TEXT_SHIFT[input as usize] != 0) {
        cnt += 1;
    }
    cnt
}

fn ctx_buffer_xfer(process_buffer: &mut [i32; 8], process_p: usize, target: &mut Vec<u8>) -> usize {
    let process_e = (process_p / 3) * 3;
    for i in (0..process_e).step_by(3) {
        let iv = 1600 * process_buffer[i] + 40 * process_buffer[i + 1] + process_buffer[i + 2] + 1;
        target.push((iv >> 8) as u8);
        target.push((iv & 0xFF) as u8);
    }
    let left = process_p - process_e;
    if left != 0 {
        process_buffer.copy_within(process_e..process_e + left, 0);
    }
    left
}

fn edi_buffer_xfer(process_buffer: &mut [i32; 8], process_p: usize, target: &mut Vec<u8>, empty: bool) -> usize {
    let process_e = (process_p / 4) * 4;
    let b = process_buffer;
    for i in (0..process_e).step_by(4) {
        target.push((b[i] << 2 | (b[i + 1] & 0x30) >> 4) as u8);
        target.push(((b[i + 1] & 0x0f) << 4 | (b[i + 2] & 0x3c) >> 2) as u8);
        target.push(((b[i + 2] & 0x03) << 6 | b[i + 3]) as u8);
    }
    let mut left = process_p - process_e;
    if left != 0 {
        b.copy_within(process_e..process_e + left, 0);
        if empty {
            let i = process_e;
            if left == 3 {
                target.push((b[i] << 2 | (b[i + 1] & 0x30) >> 4) as u8);
                target.push(((b[i + 1] & 0x0f) << 4 | (b[i + 2] & 0x3c) >> 2) as u8);
                target.push(((b[i + 2] & 0x03) << 6) as u8);
            } else if left == 2 {
                target.push((b[i] << 2 | (b[i + 1] & 0x30) >> 4) as u8);
                target.push(((b[i + 1] & 0x0f) << 4) as u8);
            } else {
                target.push((b[i] << 2) as u8);
            }
            left = 0;
        }
    }
    left
}

fn update_b256_field_length(target: &mut Vec<u8>, b256_start: usize) {
    let b256_count = target.len() - (b256_start + 1);
    if b256_count <= 249 {
        target[b256_start] = b256_count as u8;
    } else {
        target.insert(b256_start + 1, (b256_count % 250) as u8);
        target[b256_start] = (249 + b256_count / 250) as u8;
    }
}

fn switch_mode(next_mode: u8, target: &mut Vec<u8>, b256_start: &mut usize) {
    match next_mode {
        DM_C40 => target.push(230),
        DM_TEXT => target.push(239),
        DM_X12 => target.push(238),
        DM_EDIFACT => target.push(240),
        DM_BASE256 => {
            target.push(231);
            *b256_start = target.len();
            target.push(0);
        }
        _ => {}
    }
}

#[derive(Clone, Copy, Default)]
struct Edge {
    mode: u8,
    end_mode: u8,
    from: u16,
    len: u16,
    size: u16,
    bytes: u16,
    previous: u16,
}

/// `dm_last_ascii`.
fn last_ascii(source: &[u8], from: usize) -> i32 {
    let length = source.len();
    if length - from.min(length) > 4 || from >= length {
        return 0;
    }
    match length - from {
        1 => (source[from] & 0x80 == 0) as i32,
        2 => {
            if source[from] & 0x80 != 0 || source[from + 1] & 0x80 != 0 {
                0
            } else if source[from].is_ascii_digit() && source[from + 1].is_ascii_digit() {
                1
            } else {
                2
            }
        }
        3 => {
            if source[from].is_ascii_digit() && source[from + 1].is_ascii_digit() && source[from + 2] & 0x80 == 0 {
                2
            } else if source[from + 1].is_ascii_digit() && source[from + 2].is_ascii_digit() && source[from] & 0x80 == 0 {
                2
            } else {
                0
            }
        }
        _ => {
            if source[from..from + 4].iter().all(u8::is_ascii_digit) {
                2
            } else {
                0
            }
        }
    }
}

/// `dm_getEndMode`.
fn get_end_mode(source: &[u8], mode: u8, from: usize, len: usize, size: i32) -> u8 {
    if mode == DM_EDIFACT {
        if len < 4 {
            return DM_ASCII;
        }
        let last = last_ascii(source, from + len);
        if last != 0 {
            let symbols_left = codewords_remaining((size + last) as usize, 0);
            if symbols_left <= 2 - last {
                return DM_ASCII;
            }
        }
    }
    mode
}

/// `dm_getNumberOfC40Words`: returns the codeword count and the number of characters encoded.
fn number_of_c40_words(source: &[u8], from: usize, mode: u8) -> (i32, usize) {
    let length = source.len();
    let mut thirds_count = 0;
    for i in from..length {
        let ci = source[i];
        if is_c40text(mode, ci) {
            thirds_count += 1;
        } else if ci & 0x80 == 0 {
            thirds_count += 2;
        } else if is_c40text(mode, ci & 0x7F) {
            thirds_count += 3;
        } else {
            thirds_count += 4;
        }
        let remainder = thirds_count % 3;
        if remainder == 0 || (remainder == 2 && i + 1 == length) {
            return (((thirds_count + 2) / 3) * 2, i - from + 1);
        }
    }
    (0, 0)
}

/// `dm_new_Edge`.
fn new_edge(source: &[u8], edges: &[Edge], mode: u8, from: usize, len: usize, previous: Option<usize>, cwds: i32) -> Edge {
    let length = source.len();
    let mut edge = Edge { mode, end_mode: mode, from: from as u16, len: len as u16, bytes: 0, ..Edge::default() };
    let (previous_mode, mut size) = match previous {
        Some(index) => {
            edge.previous = index as u16;
            (edges[index].end_mode, edges[index].size as i32)
        }
        None => (DM_ASCII, 0),
    };
    match mode {
        DM_ASCII => {
            size += 1;
            if source[from] & 0x80 != 0 {
                size += 1;
            }
            if previous_mode != DM_ASCII && previous_mode != DM_BASE256 {
                size += 1;
            }
        }
        DM_BASE256 => {
            size += 1;
            if previous_mode != DM_BASE256 {
                size += 2;
                if previous_mode != DM_ASCII {
                    size += 1;
                }
                edge.bytes = 1;
            } else {
                edge.bytes = 1 + edges[previous.unwrap()].bytes;
                if edge.bytes == 250 {
                    size += 1;
                }
            }
        }
        DM_C40 | DM_TEXT => {
            size += cwds;
            if previous_mode != mode {
                size += 1;
                if previous_mode != DM_ASCII && previous_mode != DM_BASE256 {
                    size += 1;
                }
            }
            if from + len + 2 >= length {
                let last = last_ascii(source, from + len);
                let symbols_left = codewords_remaining((size + last) as usize, 0);
                if symbols_left > 0 {
                    size += 1;
                }
            }
        }
        DM_X12 => {
            size += 2;
            if previous_mode != DM_X12 {
                size += 1;
                if previous_mode != DM_ASCII && previous_mode != DM_BASE256 {
                    size += 1;
                }
            }
            if from + len + 2 >= length {
                let last = last_ascii(source, from + len);
                if last == 2 {
                    size += 1;
                } else {
                    let symbols_left = codewords_remaining((size + last) as usize, 0);
                    if symbols_left > 0 {
                        size += 1;
                    }
                }
            }
        }
        DM_EDIFACT => {
            size += 3;
            if previous_mode != DM_EDIFACT {
                size += 1;
                if previous_mode != DM_ASCII && previous_mode != DM_BASE256 {
                    size += 1;
                }
            }
            edge.end_mode = get_end_mode(source, mode, from, len, size);
        }
        _ => unreachable!(),
    }
    edge.size = size as u16;
    edge
}

/// `dm_addEdge`.
fn add_edge(source: &[u8], edges: &mut [Edge], mode: u8, from: usize, len: usize, previous: Option<usize>, cwds: i32) {
    let edge = new_edge(source, edges, mode, from, len, previous, cwds);
    let vertex_index = from + len;
    let v_ij = vertex_index * DM_NUM_MODES + edge.end_mode as usize - 1;
    if edges[v_ij].mode == 0 || edges[v_ij].size > edge.size {
        edges[v_ij] = edge;
    }
}

/// `dm_addEdges`.
fn add_edges(source: &[u8], edges: &mut [Edge], from: usize, previous: Option<usize>) {
    let length = source.len();
    if previous.map_or(true, |p| edges[p].end_mode != DM_EDIFACT) {
        if source[from].is_ascii_digit() && from + 1 < length && source[from + 1].is_ascii_digit() {
            add_edge(source, edges, DM_ASCII, from, 2, previous, 0);
            if previous.map_or(false, |p| edges[p].mode == DM_ASCII) {
                return;
            }
        } else {
            add_edge(source, edges, DM_ASCII, from, 1, previous, 0);
        }
        for mode in [DM_C40, DM_TEXT] {
            let (cwds, len) = number_of_c40_words(source, from, mode);
            if cwds != 0 {
                add_edge(source, edges, mode, from, len, previous, cwds);
            }
        }
        if from + 2 < length && is_x12(source[from]) && is_x12(source[from + 1]) && is_x12(source[from + 2]) {
            add_edge(source, edges, DM_X12, from, 3, previous, 0);
        }
        add_edge(source, edges, DM_BASE256, from, 1, previous, 0);
    }
    if is_edifact(source[from]) {
        let mut pos = from + 1;
        let mut i = 1;
        while i < 4 && pos < length && is_edifact(source[pos]) {
            add_edge(source, edges, DM_EDIFACT, from, i + 1, previous, 0);
            i += 1;
            pos += 1;
        }
    }
}

/// `dm_define_mode`: calculate optimized encoding modes.
fn define_mode(source: &[u8]) -> Vec<u8> {
    let length = source.len();
    let mut edges = vec![Edge::default(); (length + 1) * DM_NUM_MODES];
    add_edges(source, &mut edges, 0, None);
    for i in 1..length {
        let v_i = i * DM_NUM_MODES;
        for j in 0..DM_NUM_MODES {
            if edges[v_i + j].mode != 0 {
                add_edges(source, &mut edges, i, Some(v_i + j));
            }
        }
    }
    let v_i = length * DM_NUM_MODES;
    let mut minimal_j = None;
    let mut minimal_size = i32::MAX;
    for j in 0..DM_NUM_MODES {
        let edge = edges[v_i + j];
        if edge.mode != 0 && (edge.size as i32) < minimal_size {
            minimal_size = edge.size as i32;
            minimal_j = Some(j);
        }
    }
    let mut modes = vec![0u8; length];
    let mut edge = Some(v_i + minimal_j.expect("a final edge exists"));
    let mut mode_len = 0;
    let mut mode_end = length;
    while let Some(index) = edge {
        let current = edges[index];
        mode_len += current.len as usize;
        edge = if current.previous != 0 { Some(current.previous as usize) } else { None };
        if edge.map_or(true, |p| edges[p].mode != current.mode) {
            for m in &mut modes[mode_end - mode_len..mode_end] {
                *m = current.mode;
            }
            mode_end -= mode_len;
            mode_len = 0;
        }
    }
    modes
}

struct Encoder {
    target: Vec<u8>,
    process_buffer: [i32; 8],
    process_p: usize,
    b256_start: usize,
    current_mode: u8,
}

impl Encoder {
    /// `dm_minimalenc`.
    fn minimalenc(&mut self, source: &[u8]) -> Result<(), ZintError> {
        let length = source.len();
        if length == 0 {
            return Ok(());
        }
        let modes = define_mode(source);
        let mut sp = 0;
        while sp < length {
            if modes[sp] != self.current_mode {
                match self.current_mode {
                    DM_C40 | DM_TEXT | DM_X12 => {
                        self.process_p = 0;
                        self.target.push(254);
                    }
                    DM_EDIFACT => {
                        let last = last_ascii(source, sp);
                        if last == 0 {
                            self.process_buffer[self.process_p] = 31;
                            self.process_p += 1;
                        } else {
                            let symbols_left = codewords_remaining(self.target.len() + last as usize, self.process_p);
                            if symbols_left > 2 - last {
                                self.process_buffer[self.process_p] = 31;
                                self.process_p += 1;
                            }
                        }
                        self.process_p = edi_buffer_xfer(&mut self.process_buffer, self.process_p, &mut self.target, true);
                    }
                    DM_BASE256 => {
                        update_b256_field_length(&mut self.target, self.b256_start);
                        for i in self.b256_start..self.target.len() {
                            let prn = ((149 * (i + 1)) % 255) + 1;
                            self.target[i] = ((self.target[i] as usize + prn) & 0xFF) as u8;
                        }
                    }
                    _ => {}
                }
                switch_mode(modes[sp], &mut self.target, &mut self.b256_start);
            }
            self.current_mode = modes[sp];
            match self.current_mode {
                DM_ASCII => {
                    if sp + 1 < length && source[sp].is_ascii_digit() && source[sp + 1].is_ascii_digit() {
                        self.target.push((10 * ctoi(source[sp]) + ctoi(source[sp + 1]) + 130) as u8);
                        sp += 2;
                    } else {
                        if source[sp] & 0x80 != 0 {
                            self.target.push(235);
                            self.target.push((source[sp] - 128) + 1);
                        } else {
                            self.target.push(source[sp] + 1);
                        }
                        sp += 1;
                    }
                }
                DM_C40 | DM_TEXT => {
                    let (ct_shift, ct_value) = if self.current_mode == DM_C40 {
                        (&DM_C40_SHIFT, &DM_C40_VALUE)
                    } else {
                        (&DM_TEXT_SHIFT, &DM_TEXT_VALUE)
                    };
                    let (shift_set, value);
                    if source[sp] & 0x80 != 0 {
                        self.process_buffer[self.process_p] = 1;
                        self.process_buffer[self.process_p + 1] = 30;
                        self.process_p += 2;
                        shift_set = ct_shift[(source[sp] - 128) as usize] as i32;
                        value = ct_value[(source[sp] - 128) as usize] as i32;
                    } else {
                        shift_set = ct_shift[source[sp] as usize] as i32;
                        value = ct_value[source[sp] as usize] as i32;
                    }
                    if shift_set != 0 {
                        self.process_buffer[self.process_p] = shift_set - 1;
                        self.process_p += 1;
                    }
                    self.process_buffer[self.process_p] = value;
                    self.process_p += 1;
                    if self.process_p >= 3 {
                        self.process_p = ctx_buffer_xfer(&mut self.process_buffer, self.process_p, &mut self.target);
                    }
                    sp += 1;
                }
                DM_X12 => {
                    let value = if source[sp].is_ascii_digit() {
                        (source[sp] - b'0') as i32 + 4
                    } else if source[sp].is_ascii_uppercase() {
                        (source[sp] - b'A') as i32 + 14
                    } else {
                        b"\x0d*> ".iter().position(|&c| c == source[sp]).map_or(-1, |p| p as i32)
                    };
                    self.process_buffer[self.process_p] = value;
                    self.process_p += 1;
                    if self.process_p >= 3 {
                        self.process_p = ctx_buffer_xfer(&mut self.process_buffer, self.process_p, &mut self.target);
                    }
                    sp += 1;
                }
                DM_EDIFACT => {
                    let mut value = source[sp] as i32;
                    if value >= 64 {
                        value -= 64;
                    }
                    self.process_buffer[self.process_p] = value;
                    self.process_p += 1;
                    sp += 1;
                    if self.process_p >= 4 {
                        self.process_p = edi_buffer_xfer(&mut self.process_buffer, self.process_p, &mut self.target, false);
                    }
                }
                DM_BASE256 => {
                    self.target.push(source[sp]);
                    sp += 1;
                }
                _ => unreachable!(),
            }
            if self.target.len() > 1558 {
                return Err(error(729, "Input too long, requires too many codewords (maximum 1558)"));
            }
        }
        Ok(())
    }

    /// `dm_encode`.
    fn encode(&mut self, source: &[u8], eci: i32) -> Result<(), ZintError> {
        let length = source.len();
        if eci > 0 {
            self.target.push(241);
            if eci <= 126 {
                self.target.push((eci + 1) as u8);
            } else if eci <= 16382 {
                self.target.push(((eci - 127) / 254 + 128) as u8);
                self.target.push(((eci - 127) % 254 + 1) as u8);
            } else {
                self.target.push(((eci - 16383) / 64516 + 192) as u8);
                self.target.push((((eci - 16383) / 254) % 254 + 1) as u8);
                self.target.push(((eci - 16383) % 254 + 1) as u8);
            }
        }
        self.minimalenc(source)?;
        let symbols_left = codewords_remaining(self.target.len(), self.process_p);
        let process_p = self.process_p;
        match self.current_mode {
            DM_C40 | DM_TEXT => {
                if process_p == 0 {
                    if symbols_left > 0 {
                        self.target.push(254);
                    }
                } else if process_p == 2 && symbols_left == 2 {
                    self.process_buffer[process_p] = 0;
                    ctx_buffer_xfer(&mut self.process_buffer, process_p + 1, &mut self.target);
                } else if process_p == 1 && symbols_left <= 2 && is_c40text(self.current_mode, source[length - 1]) {
                    if symbols_left > 1 {
                        self.target.push(254);
                    }
                    self.target.push(source[length - 1] + 1);
                } else {
                    let mut sp = length;
                    let mut process_p = process_p as i32;
                    let mut total_cnt = 0;
                    while sp > 0 && process_p % 3 != 0 {
                        sp -= 1;
                        let cnt = c40text_cnt(self.current_mode, source[sp]);
                        total_cnt += cnt;
                        process_p -= cnt;
                    }
                    let keep = self.target.len() - (total_cnt / 3) as usize * 2;
                    self.target.truncate(keep);
                    self.target.push(254);
                    while sp < length {
                        if sp + 1 < length && source[sp].is_ascii_digit() && source[sp + 1].is_ascii_digit() {
                            self.target.push((10 * ctoi(source[sp]) + ctoi(source[sp + 1]) + 130) as u8);
                            sp += 1;
                        } else if source[sp] & 0x80 != 0 {
                            self.target.push(235);
                            self.target.push((source[sp] - 128) + 1);
                        } else {
                            self.target.push(source[sp] + 1);
                        }
                        sp += 1;
                    }
                }
            }
            DM_X12 => {
                if symbols_left == 1 && process_p == 1 {
                    self.target.push(source[length - 1] + 1);
                } else {
                    if symbols_left > 0 {
                        self.target.push(254);
                    }
                    if process_p == 1 {
                        self.target.push(source[length - 1] + 1);
                    } else if process_p == 2 {
                        self.target.push(source[length - 2] + 1);
                        self.target.push(source[length - 1] + 1);
                    }
                }
            }
            DM_EDIFACT => {
                if symbols_left <= 2 && process_p as i32 <= symbols_left {
                    if process_p == 1 {
                        self.target.push(source[length - 1] + 1);
                    } else if process_p == 2 {
                        self.target.push(source[length - 2] + 1);
                        self.target.push(source[length - 1] + 1);
                    }
                } else {
                    let mut process_p = process_p;
                    if process_p <= 3 {
                        self.process_buffer[process_p] = 31;
                        process_p += 1;
                    }
                    edi_buffer_xfer(&mut self.process_buffer, process_p, &mut self.target, true);
                }
            }
            DM_BASE256 => {
                if symbols_left > 0 {
                    update_b256_field_length(&mut self.target, self.b256_start);
                }
                for i in self.b256_start..self.target.len() {
                    let prn = ((149 * (i + 1)) % 255) + 1;
                    self.target[i] = ((self.target[i] as usize + prn) & 0xFF) as u8;
                }
            }
            _ => {}
        }
        Ok(())
    }
}

/// `dm_encode_segs` for one segment without Structured Append, GS1, or Reader Initialisation.
fn encode_segs(source: &[u8], eci: i32) -> Result<Vec<u8>, ZintError> {
    if source.len() > 3116 {
        return Err(error(719, format!("Input length {} too long (maximum 3116)", source.len())));
    }
    let mut encoder = Encoder { target: Vec::new(), process_buffer: [0; 8], process_p: 0, b256_start: 0, current_mode: DM_ASCII };
    let mut data = source;
    if source.len() >= 9
        && source.len() >= 2
        && source[..4] == [b'[', b')', b'>', 0x1e]
        && source[4] == b'0'
        && (source[5] == b'5' || source[5] == b'6')
        && source[6] == 0x1d
        && source[source.len() - 1] == 0x04
        && source[source.len() - 2] == 0x1e
    {
        encoder.target.push(if source[5] == b'5' { 236 } else { 237 });
        data = &source[7..source.len() - 2];
    }
    encoder.encode(data, eci)?;
    Ok(encoder.target)
}

/// `dm_add_tail`: add pad codewords.
fn add_tail(binary: &mut [u8], tp: usize, tail_length: usize) {
    let mut tp = tp;
    binary[tp] = 129;
    tp += 1;
    for _ in 1..tail_length {
        let prn = ((149 * (tp + 1)) % 253) + 1;
        let temp = 129 + prn;
        binary[tp] = if temp <= 254 { temp as u8 } else { (temp - 254) as u8 };
        tp += 1;
    }
}

/// `dm_ecc200` and `datamatrix`.
pub fn datamatrix(symbol: &mut Symbol, source: &[u8]) -> Result<(), ZintError> {
    let data = encode_segs(source, symbol.eci)?;
    let binlen = data.len();
    let symbolsize = get_symbolsize(binlen);
    if binlen > DM_MATRIXBYTES[symbolsize] as usize {
        return Err(error(523, format!("Input too long, requires {binlen} codewords (maximum 1558)")));
    }
    let h = DM_MATRIXH[symbolsize] as i32;
    let w = DM_MATRIXW[symbolsize] as i32;
    let fh = DM_MATRIXFH[symbolsize] as i32;
    let fw = DM_MATRIXFW[symbolsize] as i32;
    let bytes = DM_MATRIXBYTES[symbolsize] as usize;
    let datablock = DM_MATRIXDATABLOCK[symbolsize] as usize;
    let rsblock = DM_MATRIXRSBLOCK[symbolsize] as usize;
    let mut binary = vec![0u8; 2200];
    binary[..binlen].copy_from_slice(&data);
    let taillength = bytes - binlen;
    if taillength != 0 {
        add_tail(&mut binary, binlen, taillength);
    }
    ecc(&mut binary, bytes, datablock, rsblock, symbolsize == DMINTSYMBOL144);

    let nc = w - 2 * (w / fw);
    let nr = h - 2 * (h / fh);
    let mut places = vec![0i32; (nc * nr) as usize];
    placement(&mut places, nr, nc);
    let mut y = 0;
    while y < h {
        for x in 0..w {
            symbol.set_module(((h - y) - 1) as usize, x as usize);
        }
        for x in (0..w).step_by(2) {
            symbol.set_module(y as usize, x as usize);
        }
        y += fh;
    }
    let mut x = 0;
    while x < w {
        for y in 0..h {
            symbol.set_module(((h - y) - 1) as usize, x as usize);
        }
        for y in (0..h).step_by(2) {
            symbol.set_module(((h - y) - 1) as usize, (x + fw - 1) as usize);
        }
        x += fw;
    }
    for y in 0..nr {
        for x in 0..nc {
            let v = places[((nr - y - 1) * nc + x) as usize];
            if v == 1 || (v > 7 && binary[((v >> 3) - 1) as usize] & (1 << (v & 7)) != 0) {
                symbol.set_module((h - (1 + y + 2 * (y / (fh - 2))) - 1) as usize, (1 + x + 2 * (x / (fw - 2))) as usize);
            }
        }
    }
    for y in 0..h as usize {
        symbol.set_row_height(y, 1.0);
    }
    symbol.height = h as f32;
    symbol.rows = h as usize;
    symbol.width = w as usize;
    Ok(())
}
