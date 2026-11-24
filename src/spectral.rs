//! Submodul M6.2: Analisis Karakteristik Spektral RGB & HSL Kanopi.
//!
//! Mengekstrak statistik distribusi fotometrik (rata-rata dan simpangan baku populasi kanal
//! Merah, Hijau, Biru) serta metrik kromatik ruang warna HSL (rata-rata sudut *Hue* dan saturasi)
//! secara eksklusif pada piksel kanopi aktif melalui akumulator *fold* murni.
//!
//! # Scientific Grounding
//! Coswosk et al. (2024) menunjukkan sudut *Hue* HSL ($r = 0.97\text{--}0.99$) tetap stabil
//! dalam membedakan kondisi fenologi tanaman meskipun terjadi variasi eksposur matahari drone.

use crate::color::rgb_to_hsl;
use crate::types::{
    BinaryMask, ColorStats, NormalizedRgb, SpectralMeanAccumulator, SpectralVarianceAccumulator,
};

/// Menghitung rata-rata dan simpangan baku RGB serta rata-rata Hue/Saturasi HSL pada kanopi aktif.
///
/// Menggunakan dua lintasan *immutable fold* ([`SpectralMeanAccumulator`] diikuti
/// [`SpectralVarianceAccumulator`]) sehingga bebas mutasi serta stabil secara numerik.
///
/// # Arguments
/// * `rgb` - Referensi citra RGB ternormalisasi `[0.0, 1.0]`.
/// * `canopy` - Referensi masker kanopi biner (`0` / `1`).
///
/// # Returns
/// [`ColorStats`] berisi seluruh metrik RGB dan HSL, atau nol seluruhnya bila kanopi kosong.
///
/// # Examples
/// ```
/// use vegetation_condition::spectral::analyze_color_characteristics;
/// use vegetation_condition::types::{BinaryMask, NormalizedRgb};
///
/// let rgb = NormalizedRgb {
///     width: 2,
///     height: 1,
///     pixels: vec![[1.0, 1.0, 0.0], [0.0, 0.0, 0.0]],
/// };
/// let canopy = BinaryMask { width: 2, height: 1, data: vec![1, 0] };
/// let stats = analyze_color_characteristics(&rgb, &canopy);
/// assert!((stats.mean_r - 1.0).abs() < 1e-9);
/// assert!((stats.mean_hue_deg - 60.0).abs() < 1e-6);
/// ```
pub fn analyze_color_characteristics(rgb: &NormalizedRgb, canopy: &BinaryMask) -> ColorStats {
    let mean_acc = rgb
        .pixels
        .iter()
        .zip(canopy.data.iter())
        .filter(|(_, &mask)| mask != 0)
        .map(|(&px, _)| (px, rgb_to_hsl(&px)))
        .fold(
            SpectralMeanAccumulator::default(),
            SpectralMeanAccumulator::next,
        );

    if mean_acc.count == 0 {
        return ColorStats::zeros();
    }

    let n = mean_acc.count as f64;
    let means = [mean_acc.sum_r / n, mean_acc.sum_g / n, mean_acc.sum_b / n];

    let var_acc = rgb
        .pixels
        .iter()
        .zip(canopy.data.iter())
        .filter(|(_, &mask)| mask != 0)
        .map(|(&px, _)| (px, means))
        .fold(
            SpectralVarianceAccumulator::default(),
            SpectralVarianceAccumulator::next,
        );

    ColorStats {
        mean_r: means[0],
        mean_g: means[1],
        mean_b: means[2],
        std_r: (var_acc.sq_r / n).sqrt(),
        std_g: (var_acc.sq_g / n).sqrt(),
        std_b: (var_acc.sq_b / n).sqrt(),
        mean_hue_deg: mean_acc.sum_hue / n,
        mean_saturation: mean_acc.sum_sat / n,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn population_std_matches_two_canopy_pixels() {
        let rgb = NormalizedRgb {
            width: 2,
            height: 1,
            pixels: vec![[0.0, 0.2, 0.0], [0.0, 0.4, 0.0]],
        };
        let canopy = BinaryMask {
            width: 2,
            height: 1,
            data: vec![1, 1],
        };
        let stats = analyze_color_characteristics(&rgb, &canopy);
        assert!((stats.mean_g - 0.3).abs() < 1e-9);
        assert!((stats.std_g - 0.1).abs() < 1e-9);
    }

    #[test]
    fn empty_canopy_returns_zero_color_stats() {
        let rgb = NormalizedRgb {
            width: 1,
            height: 1,
            pixels: vec![[0.5, 0.5, 0.5]],
        };
        let canopy = BinaryMask {
            width: 1,
            height: 1,
            data: vec![0],
        };
        assert_eq!(
            analyze_color_characteristics(&rgb, &canopy),
            ColorStats::zeros()
        );
    }
}
