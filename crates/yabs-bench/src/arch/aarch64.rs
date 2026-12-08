#[target_feature(enable = "neon")]
pub(super) unsafe fn fp64_dot8_neon(a: &[f64; 512], b: &[f64; 512], seed_f: f64) -> f64 {
    use std::arch::aarch64::{vdupq_n_f64, vfmaq_f64, vld1q_f64, vst1q_f64};
    let mut acc = [vdupq_n_f64(seed_f); 4];
    for base in (0..512).step_by(8) {
        for (lane, sum) in acc.iter_mut().enumerate() {
            let offset = base + lane * 2;
            // SAFETY: Each offset covers two initialized elements within both arrays.
            unsafe {
                *sum = vfmaq_f64(
                    *sum,
                    vld1q_f64(a.as_ptr().add(offset)),
                    vld1q_f64(b.as_ptr().add(offset)),
                );
            }
        }
    }
    let mut lanes = [0.0; 8];
    for (index, sum) in acc.into_iter().enumerate() {
        // SAFETY: each store covers two lanes inside the eight-element array.
        unsafe { vst1q_f64(lanes.as_mut_ptr().add(index * 2), sum) };
    }
    super::reduce(lanes)
}
