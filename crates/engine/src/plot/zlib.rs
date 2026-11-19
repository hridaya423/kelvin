// Port of zlib 1.3.1 deflate.c (deflateInit2, deflate with Z_FINISH, deflate_slow, longest_match, fill_window) for the
// settings of libpng's IDAT stream: level 6, Z_FILTERED, memLevel 8. KiCad's wxImage PNG handler writes through
// libpng and zlib, so equal bytes need this exact algorithm. Copyright (C) 1995-2024 Jean-loup Gailly and Mark
// Adler, zlib licence. This notice may not be removed or altered from any source distribution.

use super::zlib_trees::Trees;

const MIN_MATCH: usize = 3;
const MAX_MATCH: usize = 258;
const MIN_LOOKAHEAD: usize = MAX_MATCH + MIN_MATCH + 1;
const WIN_INIT: usize = MAX_MATCH;
const MEM_LEVEL: usize = 8;
const HASH_BITS: u32 = MEM_LEVEL as u32 + 7;
const HASH_SIZE: usize = 1 << HASH_BITS;
const HASH_MASK: u32 = HASH_SIZE as u32 - 1;
const HASH_SHIFT: u32 = (HASH_BITS + MIN_MATCH as u32 - 1) / MIN_MATCH as u32;
const LIT_BUFSIZE: usize = 1 << (MEM_LEVEL + 6);
const GOOD_MATCH: usize = 8;
const MAX_LAZY: usize = 16;
const NICE_MATCH: usize = 128;
const MAX_CHAIN: usize = 128;

struct Deflate<'a> {
    input: &'a [u8],
    next_in: usize,
    w_size: usize,
    w_mask: usize,
    window: Vec<u8>,
    window_size: usize,
    prev: Vec<u16>,
    head: Vec<u16>,
    ins_h: u32,
    block_start: i64,
    match_length: usize,
    prev_match: usize,
    match_available: bool,
    strstart: usize,
    match_start: usize,
    lookahead: usize,
    prev_length: usize,
    insert: usize,
    high_water: usize,
    trees: Trees,
}

fn adler32(data: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for chunk in data.chunks(5552) {
        for &byte in chunk {
            a += u32::from(byte);
            b += a;
        }
        a %= 65521;
        b %= 65521;
    }
    (b << 16) | a
}

/// `deflateInit2( level 6, Z_DEFLATED, window_bits, 8, Z_FILTERED )` and one `deflate( Z_FINISH )` call over `data`:
/// the zlib stream that libpng writes for an image whose filtered rows are `data`.
pub fn compress_filtered(data: &[u8], window_bits: u32) -> Vec<u8> {
    let w_size = 1usize << window_bits;
    let mut state = Deflate {
        input: data,
        next_in: 0,
        w_size,
        w_mask: w_size - 1,
        window: vec![0; 2 * w_size],
        window_size: 2 * w_size,
        prev: vec![0; w_size],
        head: vec![0; HASH_SIZE],
        ins_h: 0,
        block_start: 0,
        match_length: MIN_MATCH - 1,
        prev_match: 0,
        match_available: false,
        strstart: 0,
        match_start: 0,
        lookahead: 0,
        prev_length: MIN_MATCH - 1,
        insert: 0,
        high_water: 0,
        trees: Trees::new(LIT_BUFSIZE),
    };
    let header = ((8 + ((window_bits - 8) << 4)) << 8) | (2 << 6);
    let header = header + 31 - (header % 31);
    state.trees.bits.out.extend_from_slice(&(header as u16).to_be_bytes());
    state.deflate_slow();
    let mut out = state.trees.bits.out;
    out.extend_from_slice(&adler32(data).to_be_bytes());
    out
}

impl Deflate<'_> {
    fn max_dist(&self) -> usize {
        self.w_size - MIN_LOOKAHEAD
    }

    fn insert_string(&mut self, position: usize) -> usize {
        self.ins_h = ((self.ins_h << HASH_SHIFT) ^ u32::from(self.window[position + MIN_MATCH - 1])) & HASH_MASK;
        let head = self.head[self.ins_h as usize];
        self.prev[position & self.w_mask] = head;
        self.head[self.ins_h as usize] = position as u16;
        usize::from(head)
    }

    fn slide_hash(&mut self) {
        let wsize = self.w_size as u16 as usize;
        for entry in self.head.iter_mut().chain(self.prev.iter_mut()) {
            let m = usize::from(*entry);
            *entry = if m >= wsize { (m - wsize) as u16 } else { 0 };
        }
    }

    fn fill_window(&mut self) {
        let wsize = self.w_size;
        loop {
            let mut more = self.window_size - self.lookahead - self.strstart;
            if self.strstart >= wsize + self.max_dist() {
                self.window.copy_within(wsize..wsize + (wsize - more), 0);
                self.match_start = self.match_start.wrapping_sub(wsize);
                self.strstart -= wsize;
                self.block_start -= wsize as i64;
                if self.insert > self.strstart {
                    self.insert = self.strstart;
                }
                self.slide_hash();
                more += wsize;
            }
            if self.next_in >= self.input.len() {
                break;
            }
            let n = more.min(self.input.len() - self.next_in);
            let at = self.strstart + self.lookahead;
            self.window[at..at + n].copy_from_slice(&self.input[self.next_in..self.next_in + n]);
            self.next_in += n;
            self.lookahead += n;
            if self.lookahead + self.insert >= MIN_MATCH {
                let mut position = self.strstart - self.insert;
                self.ins_h = u32::from(self.window[position]);
                self.ins_h = ((self.ins_h << HASH_SHIFT) ^ u32::from(self.window[position + 1])) & HASH_MASK;
                while self.insert != 0 {
                    self.ins_h = ((self.ins_h << HASH_SHIFT) ^ u32::from(self.window[position + MIN_MATCH - 1])) & HASH_MASK;
                    self.prev[position & self.w_mask] = self.head[self.ins_h as usize];
                    self.head[self.ins_h as usize] = position as u16;
                    position += 1;
                    self.insert -= 1;
                    if self.lookahead + self.insert < MIN_MATCH {
                        break;
                    }
                }
            }
            if !(self.lookahead < MIN_LOOKAHEAD && self.next_in < self.input.len()) {
                break;
            }
        }
        if self.high_water < self.window_size {
            let curr = self.strstart + self.lookahead;
            if self.high_water < curr {
                let init = (self.window_size - curr).min(WIN_INIT);
                self.window[curr..curr + init].fill(0);
                self.high_water = curr + init;
            } else if self.high_water < curr + WIN_INIT {
                let init = (curr + WIN_INIT - self.high_water).min(self.window_size - self.high_water);
                self.window[self.high_water..self.high_water + init].fill(0);
                self.high_water += init;
            }
        }
    }

    fn longest_match(&mut self, mut cur_match: usize) -> usize {
        let mut chain_length = MAX_CHAIN;
        let scan = self.strstart;
        let mut best_len = self.prev_length;
        let mut nice_match = NICE_MATCH;
        let limit = if self.strstart > self.max_dist() { self.strstart - self.max_dist() } else { 0 };
        let window = &self.window;
        let mut scan_end1 = window[scan + best_len - 1];
        let mut scan_end = window[scan + best_len];
        if self.prev_length >= GOOD_MATCH {
            chain_length >>= 2;
        }
        if nice_match > self.lookahead {
            nice_match = self.lookahead;
        }
        loop {
            let m = cur_match;
            if window[m + best_len] == scan_end && window[m + best_len - 1] == scan_end1 && window[m] == window[scan] && window[m + 1] == window[scan + 1] {
                let mut len = MIN_MATCH;
                while len < MAX_MATCH && window[scan + len] == window[m + len] {
                    len += 1;
                }
                if len > best_len {
                    self.match_start = cur_match;
                    best_len = len;
                    if len >= nice_match {
                        break;
                    }
                    scan_end1 = window[scan + best_len - 1];
                    scan_end = window[scan + best_len];
                }
            }
            cur_match = usize::from(self.prev[cur_match & self.w_mask]);
            if cur_match <= limit {
                break;
            }
            chain_length -= 1;
            if chain_length == 0 {
                break;
            }
        }
        best_len.min(self.lookahead)
    }

    fn flush_block(&mut self, last: bool) {
        let stored_len = (self.strstart as i64 - self.block_start) as usize;
        let buf = (self.block_start >= 0).then(|| &self.window[self.block_start as usize..]);
        self.trees.flush_block(buf, stored_len, last);
        self.block_start = self.strstart as i64;
    }

    fn deflate_slow(&mut self) {
        loop {
            if self.lookahead < MIN_LOOKAHEAD {
                self.fill_window();
                if self.lookahead == 0 {
                    break;
                }
            }
            let mut hash_head = 0;
            if self.lookahead >= MIN_MATCH {
                hash_head = self.insert_string(self.strstart);
            }
            self.prev_length = self.match_length;
            self.prev_match = self.match_start;
            self.match_length = MIN_MATCH - 1;
            if hash_head != 0 && self.prev_length < MAX_LAZY && self.strstart.wrapping_sub(hash_head) <= self.max_dist() {
                self.match_length = self.longest_match(hash_head);
                if self.match_length <= 5 {
                    self.match_length = MIN_MATCH - 1;
                }
            }
            if self.prev_length >= MIN_MATCH && self.match_length <= self.prev_length {
                let max_insert = (self.strstart + self.lookahead).wrapping_sub(MIN_MATCH);
                let flush = self.trees.tally_distance(self.strstart - 1 - self.prev_match, self.prev_length - MIN_MATCH);
                self.lookahead -= self.prev_length - 1;
                self.prev_length -= 2;
                loop {
                    self.strstart += 1;
                    if self.strstart <= max_insert {
                        self.insert_string(self.strstart);
                    }
                    self.prev_length -= 1;
                    if self.prev_length == 0 {
                        break;
                    }
                }
                self.match_available = false;
                self.match_length = MIN_MATCH - 1;
                self.strstart += 1;
                if flush {
                    self.flush_block(false);
                }
            } else if self.match_available {
                let flush = self.trees.tally_literal(self.window[self.strstart - 1]);
                if flush {
                    self.flush_block(false);
                }
                self.strstart += 1;
                self.lookahead -= 1;
            } else {
                self.match_available = true;
                self.strstart += 1;
                self.lookahead -= 1;
            }
        }
        if self.match_available {
            self.trees.tally_literal(self.window[self.strstart - 1]);
            self.match_available = false;
        }
        self.insert = self.strstart.min(MIN_MATCH - 1);
        self.flush_block(true);
    }
}

#[cfg(test)]
mod tests {
    use super::compress_filtered;
    use crate::plot::png::crc32;

    fn lcg_bytes(count: usize, seed: u32) -> Vec<u8> {
        let mut x = seed;
        (0..count)
            .map(|_| {
                x = x.wrapping_mul(1103515245).wrapping_add(12345);
                (x >> 16) as u8
            })
            .collect()
    }

    fn check(name: &str, data: &[u8], window_bits: u32, length: usize, crc: u32) {
        let out = compress_filtered(data, window_bits);
        assert_eq!((out.len(), crc32(&out)), (length, crc), "{name}");
    }

    // The expected values are the output of zlib 1.3.1 (`zlib1.dll` of KiCad 10.0.8) with deflateInit2( 6, Z_DEFLATED,
    // window_bits, 8, Z_FILTERED ).
    #[test]
    fn the_stream_equals_that_of_zlib_1_3_1() {
        check("empty", b"", 15, 8, 0xc36c0b3c);
        check("one", b"a", 15, 9, 0xe02fa872);
        check("hello", b"hello hello hello hello", 15, 16, 0xa13e5f96);
        check("text", &b"The quick brown fox jumps over the lazy dog. ".repeat(200), 15, 95, 0x413bb4fe);
        check("text13", &b"The quick brown fox jumps over the lazy dog. ".repeat(20), 13, 63, 0x9d09b686);
        check("random", &lcg_bytes(70000, 1), 15, 70031, 0xfb4ef1a1);
        let noise = lcg_bytes(180000, 7);
        let image: Vec<u8> = (0..180000).map(|i| ((i * 7 + (i >> 8) * 3) as u8) ^ (noise[i] & 3)).collect();
        check("image", &image, 15, 168861, 0x50106229);
    }
}
