// Port of zint 2.15.0.9 backend/reedsol.c (rs_init_gf, rs_init_code, rs_encode for symbols of up to 8 bits). The log and antilog tables of
// reedsol_logs.h are computed with the algorithm of rs_uint_init_gf.

pub struct Rs {
    logt: [u8; 256],
    alog: [u8; 510],
    rspoly: Vec<u8>,
    log_rspoly: Vec<u8>,
    nsym: usize,
    zero: bool,
}

impl Rs {
    /// `rs_init_gf` and `rs_init_code`.
    pub fn new(prime_poly: u32, nsym: usize, index: usize) -> Rs {
        let mut logt = [0u8; 256];
        let mut alog = [0u8; 510];
        let mut p = 1u32;
        for v in 0..255 {
            alog[v] = p as u8;
            alog[255 + v] = p as u8;
            logt[p as usize] = v as u8;
            p <<= 1;
            if p & 256 != 0 {
                p ^= prime_poly;
            }
        }
        let mut rs = Rs { logt, alog, rspoly: vec![0; nsym + 1], log_rspoly: vec![0; nsym + 1], nsym, zero: false };
        let mut index = index;
        rs.rspoly[0] = 1;
        for i in 1..=nsym {
            rs.rspoly[i] = 1;
            for k in (1..i).rev() {
                if rs.rspoly[k] != 0 {
                    rs.rspoly[k] = rs.alog[rs.logt[rs.rspoly[k] as usize] as usize + index];
                }
                rs.rspoly[k] ^= rs.rspoly[k - 1];
            }
            rs.rspoly[0] = rs.alog[rs.logt[rs.rspoly[0] as usize] as usize + index];
            index += 1;
        }
        for i in 0..=nsym {
            rs.log_rspoly[i] = rs.logt[rs.rspoly[i] as usize];
            rs.zero |= rs.rspoly[i] == 0;
        }
        rs
    }

    /// `rs_encode`.
    pub fn encode(&self, data: &[u8]) -> Vec<u8> {
        let nsym = self.nsym;
        let mut res = vec![0u8; nsym];
        for &byte in data {
            let m = (res[nsym - 1] ^ byte) as usize;
            if m != 0 {
                let log_m = self.logt[m] as usize;
                for k in (1..nsym).rev() {
                    res[k] = if self.zero && self.rspoly[k] == 0 {
                        res[k - 1]
                    } else {
                        res[k - 1] ^ self.alog[log_m + self.log_rspoly[k] as usize]
                    };
                }
                res[0] = self.alog[log_m + self.log_rspoly[0] as usize];
            } else {
                res.copy_within(0..nsym - 1, 1);
                res[0] = 0;
            }
        }
        res.reverse();
        res
    }
}
