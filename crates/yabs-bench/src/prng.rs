/// 纯 Rust RFC 8439 ChaCha8 确定性高熵生成器：
/// 1) 零第三方 rand 依赖，跨 x86_64/ARM64/RISC-V/macOS 逐字节可复现
/// 2) 高熵不可压缩字节流，彻底封堵 ZFS/Btrfs/NVMe 透明压缩作弊
pub struct ChaCha8Rng {
    state: [u32; 16],
    buf: [u8; 64],
    pos: usize,
}

impl ChaCha8Rng {
    pub fn new(seed: u64, stream_id: u64) -> Self {
        let mut state = [0u32; 16];
        // "expand 32-byte k"
        state[0] = 0x6170_7865;
        state[1] = 0x3320_646e;
        state[2] = 0x7962_2d32;
        state[3] = 0x6b20_6574;

        let s_lo = seed as u32;
        let s_hi = (seed >> 32) as u32;
        let id_lo = stream_id as u32;
        let id_hi = (stream_id >> 32) as u32;

        state[4] = s_lo;
        state[5] = s_hi;
        state[6] = id_lo;
        state[7] = id_hi;
        state[8] = s_lo ^ 0x9e37_79b9;
        state[9] = s_hi ^ 0x7f4a_7c15;
        state[10] = id_lo ^ 0xf39c_c060;
        state[11] = id_hi ^ 0x5ced_c834;

        state[12] = 0; // block counter
        state[13] = 0;
        state[14] = s_lo.rotate_left(13);
        state[15] = id_hi.rotate_right(7);

        Self {
            state,
            buf: [0u8; 64],
            pos: 64,
        }
    }

    #[inline(always)]
    fn qr(x: &mut [u32; 16], a: usize, b: usize, c: usize, d: usize) {
        x[a] = x[a].wrapping_add(x[b]);
        x[d] ^= x[a];
        x[d] = x[d].rotate_left(16);

        x[c] = x[c].wrapping_add(x[d]);
        x[b] ^= x[c];
        x[b] = x[b].rotate_left(12);

        x[a] = x[a].wrapping_add(x[b]);
        x[d] ^= x[a];
        x[d] = x[d].rotate_left(8);

        x[c] = x[c].wrapping_add(x[d]);
        x[b] ^= x[c];
        x[b] = x[b].rotate_left(7);
    }

    fn refill(&mut self) {
        let mut x = self.state;
        for _ in 0..4 {
            // column rounds
            Self::qr(&mut x, 0, 4, 8, 12);
            Self::qr(&mut x, 1, 5, 9, 13);
            Self::qr(&mut x, 2, 6, 10, 14);
            Self::qr(&mut x, 3, 7, 11, 15);
            // diagonal rounds
            Self::qr(&mut x, 0, 5, 10, 15);
            Self::qr(&mut x, 1, 6, 11, 12);
            Self::qr(&mut x, 2, 7, 8, 13);
            Self::qr(&mut x, 3, 4, 9, 14);
        }
        for i in 0..16 {
            let word = x[i].wrapping_add(self.state[i]).to_le_bytes();
            self.buf[i * 4..i * 4 + 4].copy_from_slice(&word);
        }
        self.state[12] = self.state[12].wrapping_add(1);
        if self.state[12] == 0 {
            self.state[13] = self.state[13].wrapping_add(1);
        }
        self.pos = 0;
    }

    pub fn next_u64(&mut self) -> u64 {
        let mut bytes = [0u8; 8];
        self.fill_bytes(&mut bytes);
        u64::from_le_bytes(bytes)
    }

    pub fn fill_bytes(&mut self, mut dest: &mut [u8]) {
        while !dest.is_empty() {
            if self.pos >= 64 {
                self.refill();
            }
            let avail = 64 - self.pos;
            let take = avail.min(dest.len());
            dest[..take].copy_from_slice(&self.buf[self.pos..self.pos + take]);
            self.pos += take;
            dest = &mut dest[take..];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chacha8_is_deterministic_and_high_entropy() {
        let mut r1 = ChaCha8Rng::new(0x5941_4253, 1);
        let mut r2 = ChaCha8Rng::new(0x5941_4253, 1);
        let mut b1 = vec![0u8; 8192];
        let mut b2 = vec![0u8; 8192];
        r1.fill_bytes(&mut b1);
        r2.fill_bytes(&mut b2);
        assert_eq!(b1, b2);

        let mut seen = [false; 256];
        for &b in &b1 {
            seen[b as usize] = true;
        }
        assert!(seen.iter().all(|&v| v), "all 256 byte values must appear in 8KiB stream");
    }
}
