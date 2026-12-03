//! Fixture bersama untuk unit test.

use vegetation_condition::{BinaryMask, CanopyView, NormalizedRgb};

/// Membuat [`NormalizedRgb`] berukuran `(width, height)`.
pub fn rgb(size: (usize, usize), pixels: Vec<[f64; 3]>) -> NormalizedRgb {
    NormalizedRgb {
        width: size.0,
        height: size.1,
        pixels,
    }
}

/// Membuat [`BinaryMask`] berukuran `(width, height)`.
pub fn mask(size: (usize, usize), data: Vec<u8>) -> BinaryMask {
    BinaryMask {
        width: size.0,
        height: size.1,
        data,
    }
}

/// Membuat [`CanopyView`] dari citra dan mask kanopi.
pub fn view<'a>(rgb: &'a NormalizedRgb, canopy: &'a BinaryMask) -> CanopyView<'a> {
    CanopyView { rgb, canopy }
}
