use super::{mix, ChaCha8Rng};
use std::hint::black_box;

const N: usize = 64;
const TILE: usize = 16;
const ROWS: usize = 4;
const VARIANTS: usize = 4;

type Packed = [[[i8; TILE * 4]; N / 4]; N / TILE];

struct Matrices {
    lhs: [[i8; N]; N],
    rhs: Packed,
    #[cfg(target_arch = "x86_64")]
    // VNNI multiplies unsigned activations by signed weights. Subtract the
    // exact zero-point correction for each column after shifting A by 128.
    correction: [[i32; TILE]; N / TILE],
}

pub(super) struct Input(Vec<Matrices>);

pub(super) fn input(seed: u64) -> Input {
    let mut rng = ChaCha8Rng::new(seed, 7);
    Input(
        (0..VARIANTS)
            .map(|_| {
                let lhs = std::array::from_fn(|_| std::array::from_fn(|_| rng.next_u64() as i8));
                let rhs = std::array::from_fn(|_| {
                    std::array::from_fn(|_| std::array::from_fn(|_| rng.next_u64() as i8))
                });
                #[cfg(target_arch = "x86_64")]
                let correction = std::array::from_fn(|tile| {
                    std::array::from_fn(|col| {
                        rhs[tile]
                            .iter()
                            .map(|group| {
                                group[col * 4..col * 4 + 4]
                                    .iter()
                                    .map(|&v| i32::from(v))
                                    .sum::<i32>()
                            })
                            .sum::<i32>()
                            * -128
                    })
                });
                Matrices {
                    lhs,
                    rhs,
                    #[cfg(target_arch = "x86_64")]
                    correction,
                }
            })
            .collect(),
    )
}

type Multiply = unsafe fn(&Matrices, &mut [[i32; N]]);

#[derive(Clone, Copy)]
pub(super) struct Dispatch {
    multiply: Multiply,
    pub isa: Option<&'static str>,
}

impl Dispatch {
    pub fn detect() -> Self {
        #[cfg(target_arch = "x86_64")]
        {
            if std::arch::is_x86_feature_detected!("avx512f")
                && std::arch::is_x86_feature_detected!("avx512vnni")
            {
                return Self {
                    multiply: vnni,
                    isa: Some("VNNI"),
                };
            }
            if std::arch::is_x86_feature_detected!("avx2") {
                return Self {
                    multiply: avx2,
                    isa: Some("AVX2"),
                };
            }
        }
        #[cfg(target_arch = "aarch64")]
        {
            if std::arch::is_aarch64_feature_detected!("dotprod") {
                return Self {
                    multiply: dotprod,
                    isa: Some("DotProd"),
                };
            }
            if std::arch::is_aarch64_feature_detected!("neon") {
                return Self {
                    multiply: neon,
                    isa: Some("NEON"),
                };
            }
        }
        Self::scalar()
    }

    pub fn scalar() -> Self {
        Self {
            multiply: scalar,
            isa: None,
        }
    }
}

fn scalar(data: &Matrices, output: &mut [[i32; N]]) {
    for (lhs, out) in data.lhs.iter().zip(output) {
        for (rhs, cols) in data.rhs.iter().zip(out.as_chunks_mut::<TILE>().0) {
            for (column, dst) in cols.iter_mut().enumerate() {
                *dst = lhs
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .zip(rhs)
                    .map(|(a, b)| {
                        let b = &b.as_chunks::<4>().0[column];
                        (0..4)
                            .map(|i| i32::from(a[i]) * i32::from(b[i]))
                            .sum::<i32>()
                    })
                    .sum();
            }
        }
    }
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx512f,avx512vnni")]
unsafe fn vnni(data: &Matrices, output: &mut [[i32; N]]) {
    use std::arch::x86_64::*;
    for (tile, rhs) in data.rhs.iter().enumerate() {
        let col = tile * TILE;
        // SAFETY: a packed group and a correction row both contain 64 bytes.
        let correction = unsafe { _mm512_loadu_si512(data.correction[tile].as_ptr().cast()) };
        for (lhs, out) in data
            .lhs
            .as_chunks::<ROWS>()
            .0
            .iter()
            .zip(output.as_chunks_mut::<ROWS>().0)
        {
            let mut acc = [correction; ROWS];
            for (k, b) in rhs.iter().enumerate() {
                let weights = unsafe { _mm512_loadu_si512(b.as_ptr().cast()) };
                for row in 0..ROWS {
                    let a =
                        i32::from_le_bytes(lhs[row].as_chunks::<4>().0[k].map(|v| v as u8 ^ 0x80));
                    acc[row] = _mm512_dpbusd_epi32(acc[row], _mm512_set1_epi32(a), weights);
                }
            }
            for row in 0..ROWS {
                unsafe {
                    _mm512_storeu_si512(out[row][col..][..TILE].as_mut_ptr().cast(), acc[row])
                };
            }
        }
    }
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn avx2(data: &Matrices, output: &mut [[i32; N]]) {
    use std::arch::x86_64::*;
    let ones = _mm256_set1_epi16(1);
    let low_mask = _mm256_set1_epi8(0x7f);
    let high_mask = _mm256_set1_epi8(i8::MIN);
    for (tile, rhs) in data.rhs.iter().enumerate() {
        for (lhs, out) in data
            .lhs
            .as_chunks::<ROWS>()
            .0
            .iter()
            .zip(output.as_chunks_mut::<ROWS>().0)
        {
            let mut acc = [[_mm256_setzero_si256(); 2]; ROWS];
            for (k, b) in rhs.iter().enumerate() {
                // SAFETY: each half of the packed group contains 32 bytes.
                let weights: [_; 2] = std::array::from_fn(|i| unsafe {
                    _mm256_loadu_si256(b.as_chunks::<32>().0[i].as_ptr().cast())
                });
                for row in 0..ROWS {
                    let a = _mm256_set1_epi32(i32::from_le_bytes(
                        lhs[row].as_chunks::<4>().0[k].map(|v| v as u8),
                    ));
                    // Signed A is low 7 bits minus the high bit's value.
                    // Each pair fits i16: even 2 * 128 * -128 is exactly -32768.
                    let low = _mm256_and_si256(a, low_mask);
                    let high = _mm256_and_si256(a, high_mask);
                    for (&b, dst) in weights.iter().zip(&mut acc[row]) {
                        let lo = _mm256_madd_epi16(_mm256_maddubs_epi16(low, b), ones);
                        let hi = _mm256_madd_epi16(_mm256_maddubs_epi16(high, b), ones);
                        *dst = _mm256_add_epi32(*dst, _mm256_sub_epi32(lo, hi));
                    }
                }
            }
            for (row, vectors) in out.iter_mut().zip(acc) {
                for (dst, value) in row.as_chunks_mut::<8>().0[tile * 2..][..2]
                    .iter_mut()
                    .zip(vectors)
                {
                    unsafe { _mm256_storeu_si256(dst.as_mut_ptr().cast(), value) };
                }
            }
        }
    }
}

#[cfg(target_arch = "aarch64")]
use std::arch::aarch64::*;

#[cfg(target_arch = "aarch64")]
#[inline(always)]
fn neon_tiled(
    data: &Matrices,
    output: &mut [[i32; N]],
    dot: impl Fn(int32x4_t, int8x16_t, int8x16_t) -> int32x4_t,
) {
    // SAFETY: both callers enable NEON; loads and stores use full lane chunks.
    unsafe {
        for (tile, rhs) in data.rhs.iter().enumerate() {
            for (lhs, out) in data
                .lhs
                .as_chunks::<ROWS>()
                .0
                .iter()
                .zip(output.as_chunks_mut::<ROWS>().0)
            {
                let mut acc = [[vdupq_n_s32(0); 4]; ROWS];
                for (k, group) in rhs.iter().enumerate() {
                    let weights: [_; 4] =
                        std::array::from_fn(|i| vld1q_s8(group.as_chunks::<16>().0[i].as_ptr()));
                    for row in 0..ROWS {
                        let word =
                            i32::from_le_bytes(lhs[row].as_chunks::<4>().0[k].map(|v| v as u8));
                        let a = vreinterpretq_s8_s32(vdupq_n_s32(word));
                        for (dst, b) in acc[row].iter_mut().zip(weights) {
                            *dst = dot(*dst, a, b);
                        }
                    }
                }
                for (row, vectors) in out.iter_mut().zip(acc) {
                    for (dst, value) in row.as_chunks_mut::<4>().0[tile * 4..][..4]
                        .iter_mut()
                        .zip(vectors)
                    {
                        vst1q_s32(dst.as_mut_ptr(), value);
                    }
                }
            }
        }
    }
}

#[cfg(target_arch = "aarch64")]
#[target_feature(enable = "neon,dotprod")]
unsafe fn dotprod(data: &Matrices, output: &mut [[i32; N]]) {
    neon_tiled(data, output, |acc, a, b| vdotq_s32(acc, a, b));
}

#[cfg(target_arch = "aarch64")]
#[target_feature(enable = "neon")]
unsafe fn neon(data: &Matrices, output: &mut [[i32; N]]) {
    neon_tiled(data, output, |acc, a, b| {
        let low = vpaddlq_s16(vmull_s8(vget_low_s8(a), vget_low_s8(b)));
        let high = vpaddlq_s16(vmull_high_s8(a, b));
        vaddq_s32(acc, vpaddq_s32(low, high))
    });
}

pub(super) struct Scratch(Vec<[i32; N]>);

impl Scratch {
    pub fn new() -> Self {
        Self(vec![[0; N]; N])
    }

    pub fn run(&mut self, dispatch: Dispatch, data: &Input, unit: usize) {
        // SAFETY: the function pointer was chosen after runtime ISA detection.
        unsafe { (dispatch.multiply)(&data.0[unit % VARIANTS], &mut self.0) };
        black_box(&self.0);
    }

    pub fn digest(&self) -> u64 {
        self.0
            .iter()
            .flatten()
            .fold(0, |digest, &value| mix(digest, value as u32 as u64))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_available_path_handles_signed_extremes_without_saturation() {
        let mut data = input(123);
        for (a, b) in [(-128, -128), (-128, 127), (127, -128), (127, 127)] {
            let mut edge = input(42).0.remove(0);
            edge.lhs.fill([a; N]);
            edge.rhs.fill([[b; TILE * 4]; N / 4]);
            #[cfg(target_arch = "x86_64")]
            edge.correction.fill([-128 * i32::from(b) * N as i32; TILE]);
            let mut reference = Scratch::new();
            scalar(&edge, &mut reference.0);
            assert!(reference
                .0
                .iter()
                .flatten()
                .all(|&x| x == i32::from(a) * i32::from(b) * N as i32));
            data.0.push(edge);
        }
        let mut paths = vec![Dispatch::scalar().multiply, Dispatch::detect().multiply];
        #[cfg(target_arch = "x86_64")]
        if std::arch::is_x86_feature_detected!("avx2") {
            paths.push(avx2);
        }
        #[cfg(target_arch = "aarch64")]
        if std::arch::is_aarch64_feature_detected!("neon") {
            paths.push(neon);
        }
        let mut expected = Scratch::new();
        let mut actual = Scratch::new();
        for matrices in &data.0 {
            scalar(matrices, &mut expected.0);
            for &path in &paths {
                // SAFETY: the test only includes paths available on this CPU.
                unsafe { path(matrices, &mut actual.0) };
                assert_eq!(actual.0, expected.0);
                assert_eq!(actual.digest(), expected.digest());
            }
        }
    }
}
