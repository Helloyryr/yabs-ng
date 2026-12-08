#[target_feature(enable = "avx2", enable = "fma")]
pub(super) unsafe fn fp64_dot8_avx2(a: &[f64; 512], b: &[f64; 512], seed_f: f64) -> f64 {
    use std::arch::x86_64::{_mm256_fmadd_pd, _mm256_loadu_pd, _mm256_set1_pd, _mm256_storeu_pd};
    let mut acc = [_mm256_set1_pd(seed_f); 2];
    for base in (0..512).step_by(8) {
        for (lane, sum) in acc.iter_mut().enumerate() {
            let offset = base + lane * 4;
            // SAFETY: Each unaligned load covers four elements within both arrays.
            unsafe {
                *sum = _mm256_fmadd_pd(
                    _mm256_loadu_pd(a.as_ptr().add(offset)),
                    _mm256_loadu_pd(b.as_ptr().add(offset)),
                    *sum,
                );
            }
        }
    }
    let mut lanes = [0.0; 8];
    // SAFETY: The two nonoverlapping stores cover exactly the eight output lanes.
    unsafe {
        _mm256_storeu_pd(lanes.as_mut_ptr(), acc[0]);
        _mm256_storeu_pd(lanes.as_mut_ptr().add(4), acc[1]);
    }
    super::reduce(lanes)
}
