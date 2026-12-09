//! SHA-256 of the CPU workload's fixed-size input. The normal RustCrypto
//! backend remains the reference and performs SHA-NI dispatch on x86.
use sha2::{Digest, Sha256};

pub(crate) const MESSAGE_BYTES: usize = 4096;

#[derive(Clone, Copy)]
pub(crate) struct ShaKernel {
    pub name: &'static str,
    hash: unsafe fn(&[u8; MESSAGE_BYTES]) -> [u8; 32],
}

impl ShaKernel {
    pub fn detect() -> Self {
        #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
        if std::arch::is_aarch64_feature_detected!("sha2") {
            return Self {
                name: "arm_sha2",
                hash: arm::digest,
            };
        }
        #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
        if std::arch::is_x86_feature_detected!("sha")
            && std::arch::is_x86_feature_detected!("sse2")
            && std::arch::is_x86_feature_detected!("ssse3")
            && std::arch::is_x86_feature_detected!("sse4.1")
        {
            return Self {
                name: "sha_ni",
                hash: reference,
            };
        }
        Self::reference()
    }

    pub fn reference() -> Self {
        Self {
            name: "rustcrypto",
            hash: reference,
        }
    }

    pub fn digest(self, message: &[u8; MESSAGE_BYTES]) -> [u8; 32] {
        // SAFETY: only detect can install an accelerated backend. It verifies SHA2 first.
        unsafe { (self.hash)(message) }
    }
}

fn reference(message: &[u8; MESSAGE_BYTES]) -> [u8; 32] {
    Sha256::digest(message).into()
}

#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
mod arm {
    use super::MESSAGE_BYTES;
    use std::arch::aarch64::*;

    // SHA-256 IV and round constants from FIPS 180-4, sections 5.3.3 and 4.2.2.
    const IV: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    const PADDING: [u8; 64] = {
        assert!(MESSAGE_BYTES.is_multiple_of(64));
        let mut bytes = [0; 64];
        bytes[0] = 0x80;
        let len = (MESSAGE_BYTES as u64 * 8).to_be_bytes();
        let mut i = 0;
        while i < 8 {
            bytes[56 + i] = len[i];
            i += 1;
        }
        bytes
    };

    #[target_feature(enable = "sha2")]
    pub(super) unsafe fn digest(message: &[u8; MESSAGE_BYTES]) -> [u8; 32] {
        // SAFETY: vector loads and stores stay within fixed-size blocks and states.
        unsafe {
            let mut abcd = vld1q_u32(IV.as_ptr());
            let mut efgh = vld1q_u32(IV.as_ptr().add(4));
            let rounds = |head, tail, word, offset| {
                let wk = vaddq_u32(word, vld1q_u32(K.as_ptr().add(offset)));
                (
                    vsha256hq_u32(head, tail, wk),
                    vsha256h2q_u32(tail, head, wk),
                )
            };
            for block in message.as_chunks::<64>().0.iter().chain([&PADDING]) {
                let load =
                    |offset| vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(block.as_ptr().add(offset))));
                let [mut w0, mut w1, mut w2, mut w3] = [load(0), load(16), load(32), load(48)];
                let (head, tail) = (abcd, efgh);
                (abcd, efgh) = rounds(abcd, efgh, w0, 0);
                (abcd, efgh) = rounds(abcd, efgh, w1, 4);
                (abcd, efgh) = rounds(abcd, efgh, w2, 8);
                (abcd, efgh) = rounds(abcd, efgh, w3, 12);
                for i in (16..64).step_by(16) {
                    w0 = vsha256su1q_u32(vsha256su0q_u32(w0, w1), w2, w3);
                    (abcd, efgh) = rounds(abcd, efgh, w0, i);
                    w1 = vsha256su1q_u32(vsha256su0q_u32(w1, w2), w3, w0);
                    (abcd, efgh) = rounds(abcd, efgh, w1, i + 4);
                    w2 = vsha256su1q_u32(vsha256su0q_u32(w2, w3), w0, w1);
                    (abcd, efgh) = rounds(abcd, efgh, w2, i + 8);
                    w3 = vsha256su1q_u32(vsha256su0q_u32(w3, w0), w1, w2);
                    (abcd, efgh) = rounds(abcd, efgh, w3, i + 12);
                }
                abcd = vaddq_u32(abcd, head);
                efgh = vaddq_u32(efgh, tail);
            }
            let mut words = [0u32; 8];
            vst1q_u32(words.as_mut_ptr(), abcd);
            vst1q_u32(words.as_mut_ptr().add(4), efgh);
            let mut output = [0; 32];
            for (bytes, word) in output.as_chunks_mut::<4>().0.iter_mut().zip(words) {
                bytes.copy_from_slice(&word.to_be_bytes());
            }
            output
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selected_sha_backend_matches_rustcrypto_for_full_messages() {
        let kernel = ShaKernel::detect();
        for message in [
            [0; MESSAGE_BYTES],
            [0xff; MESSAGE_BYTES],
            std::array::from_fn(|i| (i ^ (i >> 8)) as u8),
        ] {
            assert_eq!(kernel.digest(&message), reference(&message));
        }
    }
}
