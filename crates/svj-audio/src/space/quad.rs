//! Four floats at once, for the one loop that runs a hundred times per sample. The same arithmetic
//! in the same order on every target.
#[cfg(all(target_arch = "wasm32", target_feature = "simd128"))]
mod imp {
    use core::arch::wasm32::*;
    pub type Raw = v128;
    #[inline(always)]
    pub fn load(v: &[f32; 4]) -> Raw {
        // SAFETY: the array is 16 readable bytes; the instruction has no alignment demand.
        unsafe { v128_load(v.as_ptr().cast()) }
    }
    #[inline(always)]
    pub fn splat(v: f32) -> Raw {
        f32x4_splat(v)
    }
    #[inline(always)]
    pub fn add(a: Raw, b: Raw) -> Raw {
        f32x4_add(a, b)
    }
    #[inline(always)]
    pub fn mul(a: Raw, b: Raw) -> Raw {
        f32x4_mul(a, b)
    }
    #[inline(always)]
    pub fn sum(a: Raw) -> f32 {
        let pairs = f32x4_add(a, i32x4_shuffle::<2, 3, 0, 1>(a, a));
        f32x4_extract_lane::<0>(pairs) + f32x4_extract_lane::<1>(pairs)
    }
}

#[cfg(target_arch = "x86_64")]
mod imp {
    use core::arch::x86_64::*;
    pub type Raw = __m128;
    // SAFETY, for all of these: SSE2 is part of every x86-64 processor.
    #[inline(always)]
    pub fn load(v: &[f32; 4]) -> Raw {
        unsafe { _mm_loadu_ps(v.as_ptr()) }
    }
    #[inline(always)]
    pub fn splat(v: f32) -> Raw {
        unsafe { _mm_set1_ps(v) }
    }
    #[inline(always)]
    pub fn add(a: Raw, b: Raw) -> Raw {
        unsafe { _mm_add_ps(a, b) }
    }
    #[inline(always)]
    pub fn mul(a: Raw, b: Raw) -> Raw {
        unsafe { _mm_mul_ps(a, b) }
    }
    #[inline(always)]
    pub fn sum(a: Raw) -> f32 {
        unsafe {
            let pairs = _mm_add_ps(a, _mm_movehl_ps(a, a));
            _mm_cvtss_f32(_mm_add_ss(pairs, _mm_shuffle_ps::<1>(pairs, pairs)))
        }
    }
}

#[cfg(not(any(target_arch = "x86_64", all(target_arch = "wasm32", target_feature = "simd128"))))]
mod imp {
    pub type Raw = [f32; 4];
    pub fn load(v: &[f32; 4]) -> Raw {
        *v
    }
    pub fn splat(v: f32) -> Raw {
        [v; 4]
    }
    pub fn add(a: Raw, b: Raw) -> Raw {
        core::array::from_fn(|i| a[i] + b[i])
    }
    pub fn mul(a: Raw, b: Raw) -> Raw {
        core::array::from_fn(|i| a[i] * b[i])
    }
    pub fn sum(a: Raw) -> f32 {
        (a[0] + a[2]) + (a[1] + a[3])
    }
}

pub use imp::{add, load, mul, splat, sum, Raw};
