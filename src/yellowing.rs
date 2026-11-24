//! Submodul M6.4: Deteksi Klorosis dan Penuaan Dini Daun (*Yellowing*).
//!
//! Mengisolasi piksel kanopi aktif yang mengalami degradasi klorofil berdasarkan
//! pergeseran sudut *Hue* HSL ke spektrum kuning ($50^\circ \le \text{Hue} \le 75^\circ$)
//! dengan tingkat saturasi kromatik memadai ($\text{Saturation} > 0.20$).
//!
//! # Scientific Grounding
//! Coswosk et al. (2024) — *Remote Sensing* 16(16), 3015 menunjukkan transisi sudut *Hue*
//! dari spektrum hijau ($>90^\circ$) ke rentang $50^\circ\text{--}75^\circ$ berkorelasi erat
//! dengan defisiensi nitrogen dan klorosis daun.

use crate::color::rgb_to_hsl;
use crate::types::{BinaryMask, CanopyView, YellowingFilter};

/// Menghitung persentase piksel masker kondisi tertentu terhadap total kanopi aktif.
///
/// # Arguments
/// * `hits` - Referensi masker biner piksel gejala yang terdeteksi.
/// * `canopy` - Referensi masker kanopi vegetasi aktif.
///
/// # Returns
/// Persentase luasan gejala pada kanopi aktif dalam rentang `[0.0, 100.0]`.
///
/// # Examples
/// ```
/// use vegetation_condition::types::BinaryMask;
/// use vegetation_condition::yellowing::canopy_hit_percentage;
///
/// let hits = BinaryMask { width: 4, height: 1, data: vec![1, 0, 0, 0] };
/// let canopy = BinaryMask { width: 4, height: 1, data: vec![1, 1, 0, 0] };
/// assert!((canopy_hit_percentage(&hits, &canopy) - 50.0).abs() < 1e-9);
/// ```
pub fn canopy_hit_percentage(hits: &BinaryMask, canopy: &BinaryMask) -> f64 {
    let total_canopy = canopy.count_active();
    if total_canopy == 0 {
        0.0
    } else {
        let total_hits = hits.count_active();
        (total_hits as f64 / total_canopy as f64) * 100.0
    }
}

/// Membuat predikat murni deteksi klorosis/penguningan daun melalui *currying*.
///
/// # Arguments
/// * `filter` - Konfigurasi jendela *Hue* dan saturasi minimum ([`YellowingFilter`]).
///
/// # Returns
/// *Closure* murni `impl Fn((u8, &[f64; 3])) -> u8` yang menghasilkan `1` bila piksel klorotik.
///
/// # Examples
/// ```
/// use vegetation_condition::types::YellowingFilter;
/// use vegetation_condition::yellowing::make_yellowing_predicate;
///
/// let pred = make_yellowing_predicate(YellowingFilter::canonical());
/// assert_eq!(pred((1, &[0.8, 0.8, 0.2])), 1);
/// assert_eq!(pred((1, &[0.2, 0.8, 0.2])), 0);
/// ```
pub fn make_yellowing_predicate(filter: YellowingFilter) -> impl Fn((u8, &[f64; 3])) -> u8 {
    move |(mask, pixel)| {
        if mask == 0 {
            return 0;
        }
        let hsl = rgb_to_hsl(pixel);
        u8::from(
            hsl.hue_deg >= filter.hue_min
                && hsl.hue_deg <= filter.hue_max
                && hsl.saturation > filter.sat_min,
        )
    }
}

/// Mendeteksi piksel klorosis pada kanopi aktif beserta persentase luasannya.
///
/// # Arguments
/// * `view` - Konteks gabungan citra RGB ternormalisasi dan masker kanopi ([`CanopyView`]).
/// * `filter` - Referensi ambang batas jendela *Hue* dan saturasi ([`YellowingFilter`]).
///
/// # Returns
/// Pasangan `(yellowing_mask, yellowing_pct)`.
///
/// # Examples
/// ```
/// use vegetation_condition::types::{BinaryMask, CanopyView, NormalizedRgb, YellowingFilter};
/// use vegetation_condition::yellowing::detect_yellowing;
///
/// let rgb = NormalizedRgb {
///     width: 2,
///     height: 1,
///     pixels: vec![[0.8, 0.8, 0.2], [0.2, 0.8, 0.2]],
/// };
/// let canopy = BinaryMask { width: 2, height: 1, data: vec![1, 1] };
/// let view = CanopyView { rgb: &rgb, canopy: &canopy };
/// let (mask, pct) = detect_yellowing(&view, &YellowingFilter::canonical());
/// assert_eq!(mask.data, vec![1, 0]);
/// assert!((pct - 50.0).abs() < 1e-6);
/// ```
pub fn detect_yellowing(view: &CanopyView<'_>, filter: &YellowingFilter) -> (BinaryMask, f64) {
    let predicate = make_yellowing_predicate(*filter);
    let data = view
        .canopy
        .data
        .iter()
        .copied()
        .zip(view.rgb.pixels.iter())
        .map(predicate)
        .collect();
    let mask = BinaryMask {
        width: view.rgb.width,
        height: view.rgb.height,
        data,
    };
    let pct = canopy_hit_percentage(&mask, view.canopy);
    (mask, pct)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::NormalizedRgb;

    #[test]
    fn graying_low_saturation_is_not_classified_as_yellowing() {
        let rgb = NormalizedRgb {
            width: 1,
            height: 1,
            pixels: vec![[0.5, 0.5, 0.49]],
        };
        let canopy = BinaryMask {
            width: 1,
            height: 1,
            data: vec![1],
        };
        let view = CanopyView {
            rgb: &rgb,
            canopy: &canopy,
        };
        let (mask, pct) = detect_yellowing(&view, &YellowingFilter::canonical());
        assert_eq!(mask.data, vec![0]);
        assert_eq!(pct, 0.0);
    }
}
