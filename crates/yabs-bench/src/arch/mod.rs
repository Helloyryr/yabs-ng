pub(crate) mod sha256;

use yabs_core::bench_model::NativeCpuKernel;

#[cfg(target_arch = "aarch64")]
mod aarch64;
#[cfg(target_arch = "x86_64")]
mod x86_64;

type DotProduct = unsafe fn(&[f64; 512], &[f64; 512], f64) -> f64;

#[derive(Clone, Copy)]
pub(super) struct DotKernel {
    pub kind: NativeCpuKernel,
    dot: DotProduct,
}

impl DotKernel {
    pub fn detect() -> Self {
        #[cfg(target_arch = "aarch64")]
        if std::arch::is_aarch64_feature_detected!("neon") {
            return Self {
                kind: NativeCpuKernel::Neon,
                dot: aarch64::fp64_dot8_neon,
            };
        }
        #[cfg(target_arch = "x86_64")]
        if std::arch::is_x86_feature_detected!("avx2") && std::arch::is_x86_feature_detected!("fma")
        {
            return Self {
                kind: NativeCpuKernel::Avx2Fma,
                dot: x86_64::fp64_dot8_avx2,
            };
        }
        Self::scalar()
    }

    pub fn scalar() -> Self {
        Self {
            kind: NativeCpuKernel::Scalar,
            dot: fp64_dot8_scalar,
        }
    }

    pub fn run(self, a: &[f64; 512], b: &[f64; 512], seed: f64) -> f64 {
        // SAFETY: detect stores a SIMD implementation only after verifying its features.
        unsafe { (self.dot)(a, b, seed) }
    }
}

/// Every implementation uses the same eight fused accumulators and reduction tree.
fn reduce(lanes: [f64; 8]) -> f64 {
    ((lanes[0] + lanes[1]) + (lanes[2] + lanes[3]))
        + ((lanes[4] + lanes[5]) + (lanes[6] + lanes[7]))
}

fn fp64_dot8_scalar(a: &[f64; 512], b: &[f64; 512], seed_f: f64) -> f64 {
    let mut lanes = [seed_f; 8];
    for chunk in 0..64 {
        let base = chunk * 8;
        for k in 0..8 {
            lanes[k] = a[base + k].mul_add(b[base + k], lanes[k]);
        }
    }
    reduce(lanes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selected_kernel_matches_scalar_bits() {
        let kernel = DotKernel::detect();
        let a = std::array::from_fn(|i| (i as f64 - 172.0) / 13.0);
        let b = std::array::from_fn(|i| ((i * 167 % 373) as f64 - 256.0) / 71.0);
        for seed in [0.0, 0.0023, -0.51, 123.456] {
            assert_eq!(
                kernel.run(&a, &b, seed).to_bits(),
                fp64_dot8_scalar(&a, &b, seed).to_bits()
            );
        }
        #[cfg(target_arch = "aarch64")]
        if std::arch::is_aarch64_feature_detected!("neon") {
            assert_eq!(kernel.kind, NativeCpuKernel::Neon);
        }
    }
}
