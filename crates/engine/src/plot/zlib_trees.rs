// Port of zlib 1.3.1 trees.c (block coding for deflate). Copyright (C) 1995-2024 Jean-loup Gailly and Mark Adler,
// zlib licence. This notice may not be removed or altered from any source distribution.

use std::sync::OnceLock;

const MAX_BITS: usize = 15;
const MAX_BL_BITS: usize = 7;
const L_CODES: usize = 286;
const D_CODES: usize = 30;
const BL_CODES: usize = 19;
const HEAP_SIZE: usize = 2 * L_CODES + 1;
const LITERALS: usize = 256;
const LENGTH_CODES: usize = 29;
const END_BLOCK: usize = 256;
const REP_3_6: usize = 16;
const REPZ_3_10: usize = 17;
const REPZ_11_138: usize = 18;
const STORED_BLOCK: u32 = 0;
const STATIC_TREES: u32 = 1;
const DYN_TREES: u32 = 2;
const SMALLEST: usize = 1;

const EXTRA_LBITS: [u8; LENGTH_CODES] = [0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0];
const EXTRA_DBITS: [u8; D_CODES] = [0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13, 13];
const EXTRA_BLBITS: [u8; BL_CODES] = [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2, 3, 7];
const BL_ORDER: [usize; BL_CODES] = [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15];

/// `ct_data`: `fc` is `Freq` or `Code`, `dl` is `Dad` or `Len`.
#[derive(Clone, Copy, Default)]
struct Ct {
    fc: u16,
    dl: u16,
}

struct Tables {
    static_ltree: [Ct; L_CODES + 2],
    static_dtree: [Ct; D_CODES],
    dist_code: [u8; 512],
    length_code: [u8; 256],
    base_length: [i32; LENGTH_CODES],
    base_dist: [i32; D_CODES],
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Literal,
    Distance,
    BitLength,
}

impl Kind {
    fn elems(self) -> usize {
        match self {
            Kind::Literal => L_CODES,
            Kind::Distance => D_CODES,
            Kind::BitLength => BL_CODES,
        }
    }

    fn extra_bits(self) -> &'static [u8] {
        match self {
            Kind::Literal => &EXTRA_LBITS,
            Kind::Distance => &EXTRA_DBITS,
            Kind::BitLength => &EXTRA_BLBITS,
        }
    }

    fn extra_base(self) -> usize {
        if self == Kind::Literal { LITERALS + 1 } else { 0 }
    }

    fn max_length(self) -> usize {
        if self == Kind::BitLength { MAX_BL_BITS } else { MAX_BITS }
    }
}

fn bi_reverse(mut code: u32, mut len: u32) -> u32 {
    let mut res = 0;
    loop {
        res |= code & 1;
        code >>= 1;
        res <<= 1;
        len -= 1;
        if len == 0 {
            break;
        }
    }
    res >> 1
}

fn gen_codes(tree: &mut [Ct], max_code: i32, bl_count: &[u16; MAX_BITS + 1]) {
    let mut next_code = [0u16; MAX_BITS + 1];
    let mut code: u32 = 0;
    for bits in 1..=MAX_BITS {
        code = (code + u32::from(bl_count[bits - 1])) << 1;
        next_code[bits] = code as u16;
    }
    for n in 0..=max_code as usize {
        let len = u32::from(tree[n].dl);
        if len == 0 {
            continue;
        }
        tree[n].fc = bi_reverse(u32::from(next_code[len as usize]), len) as u16;
        next_code[len as usize] += 1;
    }
}

fn tables() -> &'static Tables {
    static TABLES: OnceLock<Tables> = OnceLock::new();
    TABLES.get_or_init(|| {
        let mut t = Tables {
            static_ltree: [Ct::default(); L_CODES + 2],
            static_dtree: [Ct::default(); D_CODES],
            dist_code: [0; 512],
            length_code: [0; 256],
            base_length: [0; LENGTH_CODES],
            base_dist: [0; D_CODES],
        };
        let mut length = 0usize;
        let mut code = 0usize;
        while code < LENGTH_CODES - 1 {
            t.base_length[code] = length as i32;
            for _ in 0..(1usize << EXTRA_LBITS[code]) {
                t.length_code[length] = code as u8;
                length += 1;
            }
            code += 1;
        }
        t.length_code[length - 1] = code as u8;
        let mut dist = 0usize;
        code = 0;
        while code < 16 {
            t.base_dist[code] = dist as i32;
            for _ in 0..(1usize << EXTRA_DBITS[code]) {
                t.dist_code[dist] = code as u8;
                dist += 1;
            }
            code += 1;
        }
        dist >>= 7;
        while code < D_CODES {
            t.base_dist[code] = (dist << 7) as i32;
            for _ in 0..(1usize << (EXTRA_DBITS[code] - 7)) {
                t.dist_code[256 + dist] = code as u8;
                dist += 1;
            }
            code += 1;
        }
        let mut bl_count = [0u16; MAX_BITS + 1];
        let mut n = 0;
        while n <= 143 {
            t.static_ltree[n].dl = 8;
            bl_count[8] += 1;
            n += 1;
        }
        while n <= 255 {
            t.static_ltree[n].dl = 9;
            bl_count[9] += 1;
            n += 1;
        }
        while n <= 279 {
            t.static_ltree[n].dl = 7;
            bl_count[7] += 1;
            n += 1;
        }
        while n <= 287 {
            t.static_ltree[n].dl = 8;
            bl_count[8] += 1;
            n += 1;
        }
        gen_codes(&mut t.static_ltree, (L_CODES + 1) as i32, &bl_count);
        for n in 0..D_CODES {
            t.static_dtree[n].dl = 5;
            t.static_dtree[n].fc = bi_reverse(n as u32, 5) as u16;
        }
        t
    })
}

fn d_code(t: &Tables, dist: usize) -> usize {
    if dist < 256 { t.dist_code[dist] as usize } else { t.dist_code[256 + (dist >> 7)] as usize }
}

fn smaller(tree: &[Ct], n: usize, m: usize, depth: &[u8]) -> bool {
    tree[n].fc < tree[m].fc || (tree[n].fc == tree[m].fc && depth[n] <= depth[m])
}

fn pqdownheap(heap: &mut [usize; HEAP_SIZE], heap_len: usize, tree: &[Ct], depth: &[u8], mut k: usize) {
    let v = heap[k];
    let mut j = k << 1;
    while j <= heap_len {
        if j < heap_len && smaller(tree, heap[j + 1], heap[j], depth) {
            j += 1;
        }
        if smaller(tree, v, heap[j], depth) {
            break;
        }
        heap[k] = heap[j];
        k = j;
        j <<= 1;
    }
    heap[k] = v;
}

/// The bit writer of deflate, least significant bit first.
#[derive(Default)]
pub struct Bits {
    pub out: Vec<u8>,
    acc: u64,
    count: u32,
}

impl Bits {
    fn send(&mut self, value: u32, length: u32) {
        self.acc |= u64::from(value) << self.count;
        self.count += length;
        while self.count >= 8 {
            self.out.push(self.acc as u8);
            self.acc >>= 8;
            self.count -= 8;
        }
    }

    fn windup(&mut self) {
        if self.count > 0 {
            self.out.push(self.acc as u8);
        }
        self.acc = 0;
        self.count = 0;
    }
}

/// The block state of `deflate_state` that `trees.c` owns.
pub struct Trees {
    ltree: Vec<Ct>,
    dtree: Vec<Ct>,
    bltree: Vec<Ct>,
    l_max_code: i32,
    d_max_code: i32,
    bl_max_code: i32,
    heap: [usize; HEAP_SIZE],
    heap_len: usize,
    heap_max: usize,
    depth: [u8; HEAP_SIZE],
    bl_count: [u16; MAX_BITS + 1],
    opt_len: u64,
    static_len: u64,
    sym: Vec<u8>,
    sym_end: usize,
    pub bits: Bits,
    tables: &'static Tables,
}

impl Trees {
    /// `_tr_init` and `init_block`, for `lit_bufsize` symbols per block.
    pub fn new(lit_bufsize: usize) -> Trees {
        let mut trees = Trees {
            ltree: vec![Ct::default(); HEAP_SIZE],
            dtree: vec![Ct::default(); 2 * D_CODES + 1],
            bltree: vec![Ct::default(); 2 * BL_CODES + 1],
            l_max_code: 0,
            d_max_code: 0,
            bl_max_code: 0,
            heap: [0; HEAP_SIZE],
            heap_len: 0,
            heap_max: 0,
            depth: [0; HEAP_SIZE],
            bl_count: [0; MAX_BITS + 1],
            opt_len: 0,
            static_len: 0,
            sym: Vec::new(),
            sym_end: (lit_bufsize - 1) * 3,
            bits: Bits::default(),
            tables: tables(),
        };
        trees.init_block();
        trees
    }

    fn init_block(&mut self) {
        for node in &mut self.ltree[..L_CODES] {
            node.fc = 0;
        }
        for node in &mut self.dtree[..D_CODES] {
            node.fc = 0;
        }
        for node in &mut self.bltree[..BL_CODES] {
            node.fc = 0;
        }
        self.ltree[END_BLOCK].fc = 1;
        self.opt_len = 0;
        self.static_len = 0;
        self.sym.clear();
    }

    /// `_tr_tally_lit`: true when the block is full.
    pub fn tally_literal(&mut self, c: u8) -> bool {
        self.sym.extend_from_slice(&[0, 0, c]);
        self.ltree[c as usize].fc += 1;
        self.sym.len() == self.sym_end
    }

    /// `_tr_tally_dist`: `distance` is the match distance and `length` the match length minus `MIN_MATCH`.
    pub fn tally_distance(&mut self, distance: usize, length: usize) -> bool {
        self.sym.extend_from_slice(&[distance as u8, (distance >> 8) as u8, length as u8]);
        let t = self.tables;
        self.ltree[t.length_code[length] as usize + LITERALS + 1].fc += 1;
        self.dtree[d_code(t, distance - 1)].fc += 1;
        self.sym.len() == self.sym_end
    }

    fn with_tree(&mut self, kind: Kind, body: impl FnOnce(&mut Trees, &mut Vec<Ct>)) {
        let mut tree = match kind {
            Kind::Literal => std::mem::take(&mut self.ltree),
            Kind::Distance => std::mem::take(&mut self.dtree),
            Kind::BitLength => std::mem::take(&mut self.bltree),
        };
        body(self, &mut tree);
        match kind {
            Kind::Literal => self.ltree = tree,
            Kind::Distance => self.dtree = tree,
            Kind::BitLength => self.bltree = tree,
        }
    }

    fn static_tree(&self, kind: Kind) -> Option<&'static [Ct]> {
        match kind {
            Kind::Literal => Some(&self.tables.static_ltree[..]),
            Kind::Distance => Some(&self.tables.static_dtree[..]),
            Kind::BitLength => None,
        }
    }

    fn build_tree(&mut self, kind: Kind) {
        self.with_tree(kind, |s, tree| {
            let stree = s.static_tree(kind);
            let elems = kind.elems();
            let mut max_code: i32 = -1;
            s.heap_len = 0;
            s.heap_max = HEAP_SIZE;
            for n in 0..elems {
                if tree[n].fc != 0 {
                    s.heap_len += 1;
                    s.heap[s.heap_len] = n;
                    max_code = n as i32;
                    s.depth[n] = 0;
                } else {
                    tree[n].dl = 0;
                }
            }
            while s.heap_len < 2 {
                let node = if max_code < 2 {
                    max_code += 1;
                    max_code as usize
                } else {
                    0
                };
                s.heap_len += 1;
                s.heap[s.heap_len] = node;
                tree[node].fc = 1;
                s.depth[node] = 0;
                s.opt_len = s.opt_len.wrapping_sub(1);
                if let Some(stree) = stree {
                    s.static_len = s.static_len.wrapping_sub(u64::from(stree[node].dl));
                }
            }
            match kind {
                Kind::Literal => s.l_max_code = max_code,
                Kind::Distance => s.d_max_code = max_code,
                Kind::BitLength => s.bl_max_code = max_code,
            }
            for n in (1..=s.heap_len / 2).rev() {
                pqdownheap(&mut s.heap, s.heap_len, tree, &s.depth, n);
            }
            let mut node = elems;
            loop {
                let n = s.heap[SMALLEST];
                s.heap[SMALLEST] = s.heap[s.heap_len];
                s.heap_len -= 1;
                pqdownheap(&mut s.heap, s.heap_len, tree, &s.depth, SMALLEST);
                let m = s.heap[SMALLEST];
                s.heap_max -= 1;
                s.heap[s.heap_max] = n;
                s.heap_max -= 1;
                s.heap[s.heap_max] = m;
                tree[node].fc = tree[n].fc.wrapping_add(tree[m].fc);
                s.depth[node] = s.depth[n].max(s.depth[m]) + 1;
                tree[n].dl = node as u16;
                tree[m].dl = node as u16;
                s.heap[SMALLEST] = node;
                node += 1;
                pqdownheap(&mut s.heap, s.heap_len, tree, &s.depth, SMALLEST);
                if s.heap_len < 2 {
                    break;
                }
            }
            s.heap_max -= 1;
            s.heap[s.heap_max] = s.heap[SMALLEST];
            s.gen_bitlen(kind, tree, max_code, stree);
            gen_codes(tree, max_code, &s.bl_count);
        });
    }

    fn gen_bitlen(&mut self, kind: Kind, tree: &mut [Ct], max_code: i32, stree: Option<&[Ct]>) {
        let extra = kind.extra_bits();
        let base = kind.extra_base();
        let max_length = kind.max_length();
        let mut overflow: i32 = 0;
        self.bl_count = [0; MAX_BITS + 1];
        tree[self.heap[self.heap_max]].dl = 0;
        let mut h = self.heap_max + 1;
        while h < HEAP_SIZE {
            let n = self.heap[h];
            let mut bits = tree[tree[n].dl as usize].dl as usize + 1;
            if bits > max_length {
                bits = max_length;
                overflow += 1;
            }
            tree[n].dl = bits as u16;
            if n as i32 > max_code {
                h += 1;
                continue;
            }
            self.bl_count[bits] += 1;
            let xbits = if n >= base { extra[n - base] as usize } else { 0 };
            let f = u64::from(tree[n].fc);
            self.opt_len = self.opt_len.wrapping_add(f * (bits + xbits) as u64);
            if let Some(stree) = stree {
                self.static_len = self.static_len.wrapping_add(f * (stree[n].dl as usize + xbits) as u64);
            }
            h += 1;
        }
        if overflow == 0 {
            return;
        }
        loop {
            let mut bits = max_length - 1;
            while self.bl_count[bits] == 0 {
                bits -= 1;
            }
            self.bl_count[bits] -= 1;
            self.bl_count[bits + 1] += 2;
            self.bl_count[max_length] -= 1;
            overflow -= 2;
            if overflow <= 0 {
                break;
            }
        }
        let mut bits = max_length;
        while bits != 0 {
            let mut n = self.bl_count[bits];
            while n != 0 {
                h -= 1;
                let m = self.heap[h];
                if m as i32 > max_code {
                    continue;
                }
                if tree[m].dl as usize != bits {
                    self.opt_len = self.opt_len.wrapping_add((bits as u64).wrapping_sub(u64::from(tree[m].dl)).wrapping_mul(u64::from(tree[m].fc)));
                    tree[m].dl = bits as u16;
                }
                n -= 1;
            }
            bits -= 1;
        }
    }

    fn scan_tree(bltree: &mut [Ct], tree: &mut [Ct], max_code: i32) {
        let mut prevlen: i32 = -1;
        let mut nextlen = i32::from(tree[0].dl);
        let mut count = 0;
        let (mut max_count, mut min_count) = if nextlen == 0 { (138, 3) } else { (7, 4) };
        tree[(max_code + 1) as usize].dl = 0xffff;
        for n in 0..=max_code as usize {
            let curlen = nextlen;
            nextlen = i32::from(tree[n + 1].dl);
            count += 1;
            if count < max_count && curlen == nextlen {
                continue;
            } else if count < min_count {
                bltree[curlen as usize].fc += count as u16;
            } else if curlen != 0 {
                if curlen != prevlen {
                    bltree[curlen as usize].fc += 1;
                }
                bltree[REP_3_6].fc += 1;
            } else if count <= 10 {
                bltree[REPZ_3_10].fc += 1;
            } else {
                bltree[REPZ_11_138].fc += 1;
            }
            count = 0;
            prevlen = curlen;
            (max_count, min_count) = if nextlen == 0 {
                (138, 3)
            } else if curlen == nextlen {
                (6, 3)
            } else {
                (7, 4)
            };
        }
    }

    fn send_code(bits: &mut Bits, c: usize, tree: &[Ct]) {
        bits.send(u32::from(tree[c].fc), u32::from(tree[c].dl));
    }

    fn send_tree(bits: &mut Bits, bltree: &[Ct], tree: &[Ct], max_code: i32) {
        let mut prevlen: i32 = -1;
        let mut nextlen = i32::from(tree[0].dl);
        let mut count = 0;
        let (mut max_count, mut min_count) = if nextlen == 0 { (138, 3) } else { (7, 4) };
        for n in 0..=max_code as usize {
            let curlen = nextlen;
            nextlen = i32::from(tree[n + 1].dl);
            count += 1;
            if count < max_count && curlen == nextlen {
                continue;
            } else if count < min_count {
                loop {
                    Self::send_code(bits, curlen as usize, bltree);
                    count -= 1;
                    if count == 0 {
                        break;
                    }
                }
            } else if curlen != 0 {
                if curlen != prevlen {
                    Self::send_code(bits, curlen as usize, bltree);
                    count -= 1;
                }
                Self::send_code(bits, REP_3_6, bltree);
                bits.send((count - 3) as u32, 2);
            } else if count <= 10 {
                Self::send_code(bits, REPZ_3_10, bltree);
                bits.send((count - 3) as u32, 3);
            } else {
                Self::send_code(bits, REPZ_11_138, bltree);
                bits.send((count - 11) as u32, 7);
            }
            count = 0;
            prevlen = curlen;
            (max_count, min_count) = if nextlen == 0 {
                (138, 3)
            } else if curlen == nextlen {
                (6, 3)
            } else {
                (7, 4)
            };
        }
    }

    fn build_bl_tree(&mut self) -> usize {
        let l_max = self.l_max_code;
        let d_max = self.d_max_code;
        Self::scan_tree(&mut self.bltree, &mut self.ltree, l_max);
        Self::scan_tree(&mut self.bltree, &mut self.dtree, d_max);
        self.build_tree(Kind::BitLength);
        let mut max_blindex = BL_CODES - 1;
        while max_blindex >= 3 {
            if self.bltree[BL_ORDER[max_blindex]].dl != 0 {
                break;
            }
            max_blindex -= 1;
        }
        self.opt_len = self.opt_len.wrapping_add(3 * (max_blindex as u64 + 1) + 5 + 5 + 4);
        max_blindex
    }

    fn send_all_trees(&mut self, lcodes: usize, dcodes: usize, blcodes: usize) {
        self.bits.send((lcodes - 257) as u32, 5);
        self.bits.send((dcodes - 1) as u32, 5);
        self.bits.send((blcodes - 4) as u32, 4);
        for rank in 0..blcodes {
            self.bits.send(u32::from(self.bltree[BL_ORDER[rank]].dl), 3);
        }
        Self::send_tree(&mut self.bits, &self.bltree, &self.ltree, lcodes as i32 - 1);
        Self::send_tree(&mut self.bits, &self.bltree, &self.dtree, dcodes as i32 - 1);
    }

    fn compress_block(&mut self, dynamic: bool) {
        let t = self.tables;
        let (ltree, dtree): (&[Ct], &[Ct]) = if dynamic { (&self.ltree, &self.dtree) } else { (&t.static_ltree, &t.static_dtree) };
        let mut sx = 0;
        while sx < self.sym.len() {
            let mut dist = usize::from(self.sym[sx]) + (usize::from(self.sym[sx + 1]) << 8);
            let mut lc = usize::from(self.sym[sx + 2]);
            sx += 3;
            if dist == 0 {
                Self::send_code(&mut self.bits, lc, ltree);
            } else {
                let code = t.length_code[lc] as usize;
                Self::send_code(&mut self.bits, code + LITERALS + 1, ltree);
                let extra = EXTRA_LBITS[code];
                if extra != 0 {
                    lc -= t.base_length[code] as usize;
                    self.bits.send(lc as u32, u32::from(extra));
                }
                dist -= 1;
                let code = d_code(t, dist);
                Self::send_code(&mut self.bits, code, dtree);
                let extra = EXTRA_DBITS[code];
                if extra != 0 {
                    dist -= t.base_dist[code] as usize;
                    self.bits.send(dist as u32, u32::from(extra));
                }
            }
        }
        Self::send_code(&mut self.bits, END_BLOCK, ltree);
    }

    /// `_tr_flush_block`: `buf` is the block's input when it is still in the window.
    pub fn flush_block(&mut self, buf: Option<&[u8]>, stored_len: usize, last: bool) {
        self.build_tree(Kind::Literal);
        self.build_tree(Kind::Distance);
        let max_blindex = self.build_bl_tree();
        let mut opt_lenb = (self.opt_len + 3 + 7) >> 3;
        let static_lenb = (self.static_len + 3 + 7) >> 3;
        if static_lenb <= opt_lenb {
            opt_lenb = static_lenb;
        }
        let last = u32::from(last);
        if stored_len as u64 + 4 <= opt_lenb && buf.is_some() {
            self.bits.send((STORED_BLOCK << 1) + last, 3);
            self.bits.windup();
            self.bits.out.extend_from_slice(&(stored_len as u16).to_le_bytes());
            self.bits.out.extend_from_slice(&(!(stored_len as u16)).to_le_bytes());
            self.bits.out.extend_from_slice(&buf.unwrap_or_default()[..stored_len]);
        } else if static_lenb == opt_lenb {
            self.bits.send((STATIC_TREES << 1) + last, 3);
            self.compress_block(false);
        } else {
            self.bits.send((DYN_TREES << 1) + last, 3);
            self.send_all_trees((self.l_max_code + 1) as usize, (self.d_max_code + 1) as usize, max_blindex + 1);
            self.compress_block(true);
        }
        self.init_block();
        if last != 0 {
            self.bits.windup();
        }
    }
}
