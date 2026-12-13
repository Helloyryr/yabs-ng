use super::{mix, ChaCha8Rng};
use yabs_core::bench_model::NativeCpuKernel;

const N: usize = 64;
const VARIANTS: usize = 8;
const BLOCK: usize = 16;

pub(super) struct Images(Vec<[Vec<f32>; 2]>);

pub(super) fn input(seed: u64) -> Images {
    let mut rng = ChaCha8Rng::new(seed, 5);
    Images(
        (0..VARIANTS)
            .map(|_| {
                std::array::from_fn(|_| {
                    (0..N * N)
                        .map(|_| ((rng.next_u64() & 255) as f32 - 128.0) / 64.0)
                        .collect()
                })
            })
            .collect(),
    )
}

type MulAdd = unsafe fn(&mut [f32], &[f32], f32);

#[derive(Clone, Copy)]
pub(super) struct Dispatch {
    kind: NativeCpuKernel,
    mul_add: MulAdd,
}

impl Dispatch {
    pub fn kind(self) -> NativeCpuKernel {
        self.kind
    }

    pub fn detect() -> Self {
        #[cfg(target_arch = "x86_64")]
        if std::arch::is_x86_feature_detected!("avx2") && std::arch::is_x86_feature_detected!("fma")
        {
            return Self {
                kind: NativeCpuKernel::Avx2Fma,
                mul_add: avx2_fma,
            };
        }
        #[cfg(target_arch = "aarch64")]
        if std::arch::is_aarch64_feature_detected!("neon") {
            return Self {
                kind: NativeCpuKernel::Neon,
                mul_add: neon,
            };
        }
        Self::scalar()
    }

    pub(super) fn scalar() -> Self {
        Self {
            kind: NativeCpuKernel::Scalar,
            mul_add: scalar,
        }
    }
}

fn scalar(dst: &mut [f32], src: &[f32], value: f32) {
    for (dst, &src) in dst.iter_mut().zip(src) {
        *dst += value * src;
    }
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,fma")]
unsafe fn avx2_fma(dst: &mut [f32], src: &[f32], value: f32) {
    use std::arch::x86_64::*;
    let vector = _mm256_set1_ps(value);
    for (out, input) in dst
        .as_chunks_mut::<8>()
        .0
        .iter_mut()
        .zip(src.as_chunks::<8>().0)
    {
        // SAFETY: both chunks contain exactly eight lanes and support unaligned access.
        unsafe {
            let combined = _mm256_fmadd_ps(
                _mm256_loadu_ps(input.as_ptr()),
                vector,
                _mm256_loadu_ps(out.as_ptr()),
            );
            _mm256_storeu_ps(out.as_mut_ptr(), combined);
        }
    }
}

#[cfg(target_arch = "aarch64")]
#[target_feature(enable = "neon")]
unsafe fn neon(dst: &mut [f32], src: &[f32], value: f32) {
    use std::arch::aarch64::*;
    let vector = vdupq_n_f32(value);
    for (out, input) in dst
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .zip(src.as_chunks::<4>().0)
    {
        // SAFETY: both chunks contain exactly four lanes and support unaligned access.
        unsafe {
            let combined = vfmaq_f32(vld1q_f32(out.as_ptr()), vld1q_f32(input.as_ptr()), vector);
            vst1q_f32(out.as_mut_ptr(), combined);
        }
    }
}

pub(super) struct Scratch {
    matrix: Vec<f32>,
    image: Vec<f32>,
}

impl Scratch {
    pub fn new() -> Self {
        Self {
            matrix: vec![0.0; N * N],
            image: vec![0.0; N * N],
        }
    }

    fn filter(&mut self, dispatch: Dispatch, images: &Images, unit: usize) {
        let [a, b] = &images.0[unit % VARIANTS];
        self.matrix.fill(0.0);
        for k0 in (0..N).step_by(BLOCK) {
            for x0 in (0..N).step_by(BLOCK) {
                for (out, row) in self
                    .matrix
                    .as_chunks_mut::<N>()
                    .0
                    .iter_mut()
                    .zip(a.as_chunks::<N>().0)
                {
                    for k in k0..k0 + BLOCK {
                        let src = &b[k * N + x0..k * N + x0 + BLOCK];
                        // SAFETY: dispatch verifies the ISA and the block is divisible by both lane widths.
                        unsafe { (dispatch.mul_add)(&mut out[x0..x0 + BLOCK], src, row[k]) };
                    }
                }
            }
        }
        // A 3x3 separable Gaussian window with wrapping boundaries plus a signed tone map.
        for y in 0..N {
            let top = &self.matrix[(y + N - 1) % N * N..][..N];
            let mid = &self.matrix[y * N..][..N];
            let bottom = &self.matrix[(y + 1) % N * N..][..N];
            for x in 0..N {
                let left = (x + N - 1) % N;
                let right = (x + 1) % N;
                let blur = |row: &[f32]| row[left] + 2.0 * row[x] + row[right];
                let pixel = (blur(top) + 2.0 * blur(mid) + blur(bottom)) * (1.0 / 16.0);
                self.image[y * N + x] = pixel / (1.0 + pixel.abs());
            }
        }
    }

    // One counted unit is one image, with no batching across slice boundaries.
    pub fn run(&mut self, dispatch: Dispatch, images: &Images, unit: usize) -> u64 {
        self.filter(dispatch, images, unit);
        self.matrix
            .iter()
            .chain(&self.image)
            .fold(0, |sum, value| mix(sum, value.to_bits().into()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reference_work_units_keep_the_calibrated_checksum() {
        let images = input(0x5941_4253);
        let mut scratch = Scratch::new();
        for dispatch in [Dispatch::scalar(), Dispatch::detect()] {
            let digest = [0, 17, 29].into_iter().fold(0, |digest, unit| {
                mix(digest, scratch.run(dispatch, &images, unit))
            });
            assert_eq!(digest, 0xea75_93fe_8a4c_655c);
        }
    }

    #[test]
    fn detected_simd_matches_scalar_reference() {
        let input = input(123);
        let detected = Dispatch::detect();
        let mut a = Scratch::new();
        let mut b = Scratch::new();
        for index in 0..VARIANTS {
            let digest = a.run(detected, &input, index);
            assert_eq!(digest, b.run(Dispatch::scalar(), &input, index));
            for (actual, expected) in a
                .matrix
                .iter()
                .chain(&a.image)
                .zip(b.matrix.iter().chain(&b.image))
            {
                assert!((actual - expected).abs() / expected.abs().max(1e-7) < 1e-4);
            }
        }
    }
}
