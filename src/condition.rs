//! Submodul M6.3: Klasifikasi Tingkat Kondisi Kanopi Tiga Tingkat.
//!
//! Mendiskretisasi grid indeks VARI kontinu menjadi tiga kelas fisiologis kanopi
//! (*Vigorous*, *Moderate Stress*, *Severe Stress*) serta piksel latar belakang (*Non-Vegetation*),
//! menggunakan kombinasi fungsi tingkat tinggi (*currying*) dan akumulator *fold* murni.
//!
//! # Scientific Grounding
//! Berdasarkan Coswosk et al. (2024):
//! - **Class 3 (Vigorous)**: $\text{VARI} \ge 0.25$
//! - **Class 2 (Moderate Stress)**: $0.05 \le \text{VARI} < 0.25$
//! - **Class 1 (Severe Stress)**: $\text{VARI} < 0.05$
//! - **Class 0 (Non-vegetation)**: Piksel di luar masker kanopi.

use crate::types::{
    BinaryMask, ConditionAccumulator, ConditionClass, ConditionStats, ConditionThresholds,
    VariCanopyView,
};

/// Menghitung persentase bagian kelas terhadap total piksel kanopi aktif.
///
/// # Arguments
/// * `count` - Jumlah piksel dalam satu kelas kondisi.
/// * `total` - Jumlah total piksel kanopi aktif.
///
/// # Returns
/// Persentase `f64` dalam rentang `[0.0, 100.0]`, atau `0.0` apabila `total == 0`.
///
/// # Examples
/// ```
/// use vegetation_condition::condition::dominant_condition;
/// use vegetation_condition::types::ConditionStats;
///
/// let stats = ConditionStats::empty();
/// assert_eq!(dominant_condition(&stats), "none");
/// ```
fn class_share_pct(count: usize, total: usize) -> f64 {
    if total == 0 {
        0.0
    } else {
        (count as f64 / total as f64) * 100.0
    }
}

/// Membuat *closure* pengklasifikasi kondisi kanopi murni melalui teknik *currying*.
///
/// # Arguments
/// * `thresholds` - Pasangan ambang batas VARI ([`ConditionThresholds`]).
///
/// # Returns
/// Fungsi anonim murni `impl Fn((u8, f64)) -> ConditionClass` yang memetakan `(mask_flag, vari)`.
///
/// # Examples
/// ```
/// use vegetation_condition::condition::make_condition_classifier;
/// use vegetation_condition::types::{ConditionClass, ConditionThresholds};
///
/// let classify = make_condition_classifier(ConditionThresholds::canonical());
/// assert_eq!(classify((1, 0.30)), ConditionClass::Vigorous);
/// assert_eq!(classify((1, 0.15)), ConditionClass::ModerateStress);
/// assert_eq!(classify((1, 0.01)), ConditionClass::SevereStress);
/// assert_eq!(classify((0, 0.80)), ConditionClass::NonVegetation);
/// ```
pub fn make_condition_classifier(
    thresholds: ConditionThresholds,
) -> impl Fn((u8, f64)) -> ConditionClass {
    move |(is_canopy, vari_val)| match is_canopy {
        0 => ConditionClass::NonVegetation,
        _ if vari_val >= thresholds.vigorous => ConditionClass::Vigorous,
        _ if vari_val >= thresholds.moderate => ConditionClass::ModerateStress,
        _ => ConditionClass::SevereStress,
    }
}

/// Memetakan grid VARI dan masker kanopi menjadi larik kode kelas kondisi diskrit (`0..=3`).
///
/// # Arguments
/// * `view` - Konteks gabungan irisan VARI dan masker kanopi ([`VariCanopyView`]).
/// * `thresholds` - Ambang batas klasifikasi kondisi ([`ConditionThresholds`]).
///
/// # Returns
/// Vektor `Vec<u8>` berisi kode kelas (`0` = non-vegetasi, `1` = stres berat, `2` = stres moderat, `3` = prima).
///
/// # Examples
/// ```
/// use vegetation_condition::condition::classify_condition_grid;
/// use vegetation_condition::types::{BinaryMask, ConditionThresholds, VariCanopyView};
///
/// let grid = [0.30, 0.10, 0.01, 0.50];
/// let canopy = BinaryMask { width: 4, height: 1, data: vec![1, 1, 1, 0] };
/// let view = VariCanopyView { vari_grid: &grid, canopy: &canopy };
/// let classes = classify_condition_grid(&view, ConditionThresholds::canonical());
/// assert_eq!(classes, vec![3, 2, 1, 0]);
/// ```
pub fn classify_condition_grid(
    view: &VariCanopyView<'_>,
    thresholds: ConditionThresholds,
) -> Vec<u8> {
    let classifier = make_condition_classifier(thresholds);
    view.canopy
        .data
        .iter()
        .copied()
        .zip(view.vari_grid.iter().copied())
        .map(classifier)
        .map(ConditionClass::code)
        .collect()
}

/// Menghitung jumlah piksel dan persentase setiap kelas kondisi secara fungsional melalui *fold*.
///
/// # Arguments
/// * `classes` - Irisan kode kelas kondisi diskrit (`0..=3`).
/// * `canopy` - Referensi masker kanopi biner (`0` / `1`).
///
/// # Returns
/// Ringkasan statistik [`ConditionStats`].
///
/// # Examples
/// ```
/// use vegetation_condition::condition::summarize_condition_stats;
/// use vegetation_condition::types::BinaryMask;
///
/// let canopy = BinaryMask { width: 4, height: 1, data: vec![1, 1, 1, 0] };
/// let stats = summarize_condition_stats(&[3, 2, 1, 0], &canopy);
/// assert_eq!(stats.total_vegetation_pixels, 3);
/// assert_eq!(stats.vigorous_pixels, 1);
/// ```
pub fn summarize_condition_stats(classes: &[u8], canopy: &BinaryMask) -> ConditionStats {
    let acc = canopy
        .data
        .iter()
        .copied()
        .zip(classes.iter().copied())
        .fold(ConditionAccumulator::default(), ConditionAccumulator::next);

    if acc.canopy == 0 {
        return ConditionStats::empty();
    }

    ConditionStats {
        total_vegetation_pixels: acc.canopy,
        vigorous_pixels: acc.vigorous,
        moderate_pixels: acc.moderate,
        severe_pixels: acc.severe,
        vigorous_pct: class_share_pct(acc.vigorous, acc.canopy),
        moderate_pct: class_share_pct(acc.moderate, acc.canopy),
        severe_pct: class_share_pct(acc.severe, acc.canopy),
    }
}

/// Mengklasifikasikan kondisi vegetasi sekaligus mengembalikan statistik agregasi kelas.
///
/// # Arguments
/// * `view` - Konteks gabungan grid VARI dan masker kanopi ([`VariCanopyView`]).
/// * `thresholds` - Ambang batas kondisi ([`ConditionThresholds`]).
///
/// # Returns
/// Pasangan `(classified_grid, condition_stats)`.
///
/// # Examples
/// ```
/// use vegetation_condition::condition::classify_vegetation_condition;
/// use vegetation_condition::types::{BinaryMask, ConditionThresholds, VariCanopyView};
///
/// let grid = [0.30, 0.25, 0.10, 0.05, 0.0];
/// let canopy = BinaryMask { width: 5, height: 1, data: vec![1, 1, 1, 1, 1] };
/// let view = VariCanopyView { vari_grid: &grid, canopy: &canopy };
/// let (classes, stats) = classify_vegetation_condition(&view, ConditionThresholds::canonical());
/// assert_eq!(classes, vec![3, 3, 2, 2, 1]);
/// assert!((stats.vigorous_pct - 40.0).abs() < 1e-9);
/// ```
pub fn classify_vegetation_condition(
    view: &VariCanopyView<'_>,
    thresholds: ConditionThresholds,
) -> (Vec<u8>, ConditionStats) {
    let classes = classify_condition_grid(view, thresholds);
    let stats = summarize_condition_stats(&classes, view.canopy);
    (classes, stats)
}

/// Menentukan nama kelas kondisi yang memiliki proporsi piksel terbesar pada kanopi aktif.
///
/// # Arguments
/// * `stats` - Referensi ringkasan [`ConditionStats`].
///
/// # Returns
/// Salah satu label `"vigorous"`, `"moderate_stress"`, `"severe_stress"`, atau `"none"`.
///
/// # Examples
/// ```
/// use vegetation_condition::condition::dominant_condition;
/// use vegetation_condition::types::ConditionStats;
///
/// let stats = ConditionStats {
///     total_vegetation_pixels: 10,
///     vigorous_pixels: 2,
///     moderate_pixels: 5,
///     severe_pixels: 3,
///     vigorous_pct: 20.0,
///     moderate_pct: 50.0,
///     severe_pct: 30.0,
/// };
/// assert_eq!(dominant_condition(&stats), "moderate_stress");
/// ```
pub fn dominant_condition(stats: &ConditionStats) -> &'static str {
    if stats.total_vegetation_pixels == 0 {
        return ConditionClass::NonVegetation.as_str();
    }
    if stats.vigorous_pixels >= stats.moderate_pixels
        && stats.vigorous_pixels >= stats.severe_pixels
    {
        ConditionClass::Vigorous.as_str()
    } else if stats.moderate_pixels >= stats.severe_pixels {
        ConditionClass::ModerateStress.as_str()
    } else {
        ConditionClass::SevereStress.as_str()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn condition_split_respects_boundary_equality() {
        let grid = [0.25, 0.05, 0.049, 0.50];
        let canopy = BinaryMask {
            width: 4,
            height: 1,
            data: vec![1, 1, 1, 0],
        };
        let view = VariCanopyView {
            vari_grid: &grid,
            canopy: &canopy,
        };
        let (classes, stats) =
            classify_vegetation_condition(&view, ConditionThresholds::canonical());
        assert_eq!(classes, vec![3, 2, 1, 0]);
        assert_eq!(stats.total_vegetation_pixels, 3);
    }
}
