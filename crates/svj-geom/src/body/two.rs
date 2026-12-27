//! Two numbers that the processor works on at once. The compiler does not pair them up by itself in the browser's module.
use bytemuck::{Pod, Zeroable};
use std::ops::{Add, Div, Mul, Sub};

#[cfg(target_arch = "wasm32")]
mod raw {
    pub use core::arch::wasm32::{f64x2 as pair, f64x2_add as add, f64x2_div as div, f64x2_mul as mul, f64x2_sub as sub, v128 as Raw};
}

#[cfg(not(target_arch = "wasm32"))]
mod raw {
    pub type Raw = [f64; 2];
    macro_rules! both {
        ($($name:ident $op:tt)*) => { $(#[inline(always)] pub fn $name(a: Raw, b: Raw) -> Raw { [a[0] $op b[0], a[1] $op b[1]] })* };
    }
    both!(add + sub - mul * div /);
    #[inline(always)]
    pub fn pair(a: f64, b: f64) -> Raw {
        [a, b]
    }
}

#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(transparent)]
pub struct Two(raw::Raw);

impl Two {
    #[inline(always)]
    pub fn new(a: f64, b: f64) -> Two {
        Two(raw::pair(a, b))
    }

    #[inline(always)]
    pub fn both(x: f64) -> Two {
        Two::new(x, x)
    }
}

macro_rules! operator {
    ($($name:ident $f:ident)*) => { $(impl $name for Two {
        type Output = Two;
        #[inline(always)]
        fn $f(self, o: Two) -> Two {
            Two(raw::$f(self.0, o.0))
        }
    })* };
}
operator!(Add add Sub sub Mul mul Div div);

/// The numbers of the pairs, one after the other.
pub fn flat(x: &[Two]) -> &[f64] {
    bytemuck::cast_slice(x)
}

pub fn flat_mut(x: &mut [Two]) -> &mut [f64] {
    bytemuck::cast_slice_mut(x)
}

pub fn twos(x: &[f64]) -> Vec<Two> {
    x.chunks_exact(2).map(|x| Two::new(x[0], x[1])).collect()
}
