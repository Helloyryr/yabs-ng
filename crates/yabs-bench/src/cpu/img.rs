use super::{gemm, mix, ChaCha8Rng};
use std::hint::black_box;
use yabs_core::bench_model::NativeCpuKernel;

const WIDTH: usize = 96;
const HEIGHT: usize = 96;
const STRIDE: usize = WIDTH + 8;
const SOURCE_STRIDE: usize = STRIDE + 4;
const BLUR_HEIGHT: usize = HEIGHT + 2;
const SOURCE_HEIGHT: usize = BLUR_HEIGHT + 4;
const VARIANTS: usize = 4;

pub(super) struct Input(Vec<Vec<f32>>);

pub(super) fn input(seed: u64) -> Input {
    let mut rng = ChaCha8Rng::new(seed, 8);
    Input(
        (0..VARIANTS)
            .map(|_| {
                (0..SOURCE_STRIDE * SOURCE_HEIGHT)
                    .map(|_| (rng.next_u64() & 255) as f32)
                    .collect()
            })
            .collect(),
    )
}

pub(super) struct Scratch {
    horizontal: Vec<f32>,
    blur: Vec<f32>,
    edges: Vec<f32>,
}

impl Scratch {
    pub fn new() -> Self {
        Self {
            horizontal: vec![0.; STRIDE * SOURCE_HEIGHT],
            blur: vec![0.; STRIDE * BLUR_HEIGHT],
            edges: vec![0.; WIDTH * HEIGHT],
        }
    }

    pub fn run(&mut self, dispatch: gemm::Dispatch, input: &Input, unit: usize) {
        let pixels = &input.0[unit % VARIANTS];
        match dispatch.kind() {
            // SAFETY: these private entry points are selected by runtime ISA detection.
            #[cfg(target_arch = "x86_64")]
            NativeCpuKernel::Avx2Fma => unsafe { avx2_fma(pixels, self) },
            #[cfg(target_arch = "aarch64")]
            NativeCpuKernel::Neon => unsafe { neon(pixels, self) },
            _ => scalar(pixels, self),
        }
        black_box(&self.edges);
    }

    pub fn digest(&self) -> u64 {
        self.edges
            .iter()
            .fold(0, |hash, value| mix(hash, value.to_bits().into()))
    }
}

// Full-height halo plus padded columns so every implementation does the same
// work without a special vector tail. The 5-tap Gaussian is applied on each
// axis, then a 3×3 Sobel stencil emits the L1 magnitude of the two gradients.
// Integer pixels and dyadic Gaussian weights keep intermediates exact in f32.
#[inline(always)]
fn filter<const LANES: usize, V: Copy>(
    input: &[f32],
    scratch: &mut Scratch,
    load: impl Fn(&[f32]) -> V,
    store: impl Fn(&mut [f32; LANES], V),
    gaussian: impl Fn([V; 5]) -> V,
    sobel: impl Fn([V; 8]) -> V,
) {
    for (src, dst) in input
        .as_chunks::<SOURCE_STRIDE>()
        .0
        .iter()
        .zip(scratch.horizontal.as_chunks_mut::<STRIDE>().0)
    {
        for (i, group) in dst.as_chunks_mut::<LANES>().0.iter_mut().enumerate() {
            let x = i * LANES;
            store(
                group,
                gaussian(std::array::from_fn(|offset| load(&src[x + offset..]))),
            );
        }
    }
    for y in 0..BLUR_HEIGHT {
        let dst = &mut scratch.blur[y * STRIDE..][..STRIDE];
        for (i, group) in dst.as_chunks_mut::<LANES>().0.iter_mut().enumerate() {
            let x = i * LANES;
            store(
                group,
                gaussian(std::array::from_fn(|dy| {
                    load(&scratch.horizontal[(y + dy) * STRIDE + x..])
                })),
            );
        }
    }
    for y in 0..HEIGHT {
        let src = &scratch.blur[y * STRIDE..];
        let dst = &mut scratch.edges[y * WIDTH..][..WIDTH];
        for (i, group) in dst.as_chunks_mut::<LANES>().0.iter_mut().enumerate() {
            let x = i * LANES;
            let offsets = [
                0,
                1,
                2,
                STRIDE,
                STRIDE + 2,
                2 * STRIDE,
                2 * STRIDE + 1,
                2 * STRIDE + 2,
            ];
            store(group, sobel(offsets.map(|offset| load(&src[x + offset..]))));
        }
    }
}

fn scalar(input: &[f32], scratch: &mut Scratch) {
    filter::<1, _>(
        input,
        scratch,
        |src| src[0],
        |dst, v| dst[0] = v,
        |[a, b, c, d, e]| (a + e + 4.0 * (b + d) + 6.0 * c) * (1.0 / 16.0),
        |[tl, tc, tr, ml, mr, bl, bc, br]| {
            let gx = (tr - tl) + (br - bl) + 2.0 * (mr - ml);
            let gy = (bl - tl) + (br - tr) + 2.0 * (bc - tc);
            gx.abs() + gy.abs()
        },
    );
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,fma")]
unsafe fn avx2_fma(input: &[f32], scratch: &mut Scratch) {
    use std::arch::x86_64::*;
    filter::<8, _>(
        // SAFETY: the padded halo supplies at least eight lanes for each read.
        input,
        scratch,
        |src| unsafe { _mm256_loadu_ps(src.as_ptr()) },
        |dst, v| unsafe { _mm256_storeu_ps(dst.as_mut_ptr(), v) },
        |[a, b, c, d, e]| {
            let wings =
                _mm256_fmadd_ps(_mm256_set1_ps(4.), _mm256_add_ps(b, d), _mm256_add_ps(a, e));
            _mm256_mul_ps(
                _mm256_set1_ps(1. / 16.),
                _mm256_fmadd_ps(_mm256_set1_ps(6.), c, wings),
            )
        },
        |[tl, tc, tr, ml, mr, bl, bc, br]| {
            let difference = |a, b, c, d, e, f| {
                _mm256_fmadd_ps(
                    _mm256_set1_ps(2.),
                    _mm256_sub_ps(e, f),
                    _mm256_add_ps(_mm256_sub_ps(a, b), _mm256_sub_ps(c, d)),
                )
            };
            let mask = _mm256_castsi256_ps(_mm256_set1_epi32(i32::MAX));
            let gx = _mm256_and_ps(difference(tr, tl, br, bl, mr, ml), mask);
            let gy = _mm256_and_ps(difference(bl, tl, br, tr, bc, tc), mask);
            _mm256_add_ps(gx, gy)
        },
    );
}

#[cfg(target_arch = "aarch64")]
#[target_feature(enable = "neon")]
unsafe fn neon(input: &[f32], scratch: &mut Scratch) {
    use std::arch::aarch64::*;

    const {
        assert!(WIDTH.is_multiple_of(16));
        assert!(STRIDE % 16 == 8);
    }

    // One block owns four independent vector accumulators, so the Gaussian
    // FMAs for adjacent pixels can overlap. Keeping the work in 16-pixel
    // blocks also amortizes loop control. The halo rows have a final 8 pixels.
    #[inline]
    #[target_feature(enable = "neon")]
    unsafe fn gaussian<const VECTORS: usize>(src: *const f32, dst: *mut f32, tap_stride: usize) {
        let tap = |offset: usize| -> [float32x4_t; VECTORS] {
            // SAFETY: callers provide the complete 5-tap halo for the block.
            std::array::from_fn(|i| unsafe { vld1q_f32(src.add(offset * tap_stride + i * 4)) })
        };
        let [a, b, c, d, e] = [tap(0), tap(1), tap(2), tap(3), tap(4)];
        let wings: [float32x4_t; VECTORS] =
            std::array::from_fn(|i| vfmaq_n_f32(vaddq_f32(a[i], e[i]), vaddq_f32(b[i], d[i]), 4.));
        for (i, wings) in wings.into_iter().enumerate() {
            let value = vfmaq_n_f32(wings, c[i], 6.);
            // SAFETY: the destination holds VECTORS consecutive vectors.
            unsafe { vst1q_f32(dst.add(i * 4), value) };
        }
    }

    let width_blocks = STRIDE / 16 * 16;
    for (src, dst) in input
        .as_chunks::<SOURCE_STRIDE>()
        .0
        .iter()
        .zip(scratch.horizontal.as_chunks_mut::<STRIDE>().0)
    {
        // SAFETY: each row has a 4-pixel horizontal halo. The final block
        // writes eight pixels and uses the same halo as the larger blocks.
        unsafe {
            for x in (0..width_blocks).step_by(16) {
                gaussian::<4>(src.as_ptr().add(x), dst.as_mut_ptr().add(x), 1);
            }
            gaussian::<2>(
                src.as_ptr().add(width_blocks),
                dst.as_mut_ptr().add(width_blocks),
                1,
            );
        }
    }
    for (y, dst) in scratch
        .blur
        .as_chunks_mut::<STRIDE>()
        .0
        .iter_mut()
        .enumerate()
    {
        // SAFETY: SOURCE_HEIGHT == BLUR_HEIGHT + 4, with whole padded rows.
        unsafe {
            let src = scratch.horizontal.as_ptr().add(y * STRIDE);
            for x in (0..width_blocks).step_by(16) {
                gaussian::<4>(src.add(x), dst.as_mut_ptr().add(x), STRIDE);
            }
            gaussian::<2>(
                src.add(width_blocks),
                dst.as_mut_ptr().add(width_blocks),
                STRIDE,
            );
        }
    }
    for (y, dst) in scratch
        .edges
        .as_chunks_mut::<WIDTH>()
        .0
        .iter_mut()
        .enumerate()
    {
        // SAFETY: BLUR_HEIGHT == HEIGHT + 2. WIDTH is a multiple of 16
        // and STRIDE includes the right halo required for Sobel.
        unsafe {
            let src = scratch.blur.as_ptr().add(y * STRIDE);
            for x in (0..WIDTH).step_by(16) {
                let load = |offset| -> [float32x4_t; 4] {
                    std::array::from_fn(|i| vld1q_f32(src.add(x + offset + i * 4)))
                };
                let [tl, tc, tr] = [load(0), load(1), load(2)];
                let [ml, mr] = [load(STRIDE), load(STRIDE + 2)];
                let [bl, bc, br] = [load(2 * STRIDE), load(2 * STRIDE + 1), load(2 * STRIDE + 2)];
                let edges: [float32x4_t; 4] = std::array::from_fn(|i| {
                    // Reuse the two diagonal differences in both gradients.
                    // All intermediates remain exact dyadic FP32 values.
                    let a = vsubq_f32(tr[i], bl[i]);
                    let b = vsubq_f32(br[i], tl[i]);
                    let gx = vfmaq_n_f32(vaddq_f32(b, a), vsubq_f32(mr[i], ml[i]), 2.);
                    let gy = vfmaq_n_f32(vsubq_f32(b, a), vsubq_f32(bc[i], tc[i]), 2.);
                    // Delay both Gaussian divisions until the edge magnitude.
                    // The integer intermediates are exact below 2^24.
                    vmulq_n_f32(vaddq_f32(vabsq_f32(gx), vabsq_f32(gy)), 1. / 256.)
                });
                for (i, edge) in edges.into_iter().enumerate() {
                    vst1q_f32(dst.as_mut_ptr().add(x + i * 4), edge);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn separable_gaussian_and_sobel_match_an_independent_stencil() {
        let mut sample = input(42);
        let mut scratch = Scratch::new();
        sample.0[0].fill(255.);
        scratch.run(gemm::Dispatch::scalar(), &sample, 0);
        assert!(scratch.edges.iter().all(|&v| v == 0.));
        // A ramp survives the Gaussian. Sobel gives 8× the constant slope.
        for row in sample.0[0].as_chunks_mut::<SOURCE_STRIDE>().0 {
            for (x, pixel) in row.iter_mut().enumerate() {
                *pixel = x as f32;
            }
        }
        scratch.run(gemm::Dispatch::scalar(), &sample, 0);
        assert!(scratch.edges.iter().all(|&v| v == 8.));

        let sample = input(123);
        let mut expected = Scratch::new();
        let dispatch = gemm::Dispatch::detect();
        for unit in 0..VARIANTS {
            expected.run(gemm::Dispatch::scalar(), &sample, unit);
            scratch.run(dispatch, &sample, unit);
            assert!(scratch
                .edges
                .iter()
                .zip(&expected.edges)
                .all(|(&got, &want)| {
                    got.is_finite() && (got - want).abs() / want.abs().max(1.0) < 1e-5
                }));
            assert_eq!(scratch.digest(), expected.digest());
        }
    }
}
