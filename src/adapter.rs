//! Jembatan integrasi murni dengan Modul 4 (`rgb_vegetation`) dan isolasi kanopi multi-mode.
//!
//! Modul ini menghubungkan tipe data [`rgb_vegetation::RgbArray`] (skala `[0.0, 255.0]`)
//! dengan tipe [`NormalizedRgb`] (skala `[0.0, 1.0]`), mengintegrasikan mesin indeks vegetasi
//! dan statistik hijau Modul 4 secara langsung, serta menyediakan isolasi kanopi kromatik
//! mandiri tanpa melakukan I/O disk secara langsung.

use crate::color::{pixel_brightness, pixel_chromatic_exg};
use crate::constants::RGB_BYTE_SCALE;
use crate::error::{PluginError, Result};
use crate::types::{BinaryMask, CanopyFilterConfig, Module4Metrics, NormalizedRgb};

/// Spesifikasi parameter pemanggilan langsung mesin deteksi Modul 4 (`rgb_vegetation`).
#[derive(Debug, Clone, PartialEq)]
pub struct Module4MaskSpec {
    /// Nama metode indeks vegetasi Modul 4 (`"ExG"`, `"ExR"`, atau `"VARI"`).
    pub method: String,
    /// Nilai ambang batas biner dalam rentang `[0.0, 1.0]`.
    pub threshold: f64,
}

/// Mengonversi [`rgb_vegetation::RgbArray`] (`[0.0, 255.0]`) menjadi [`NormalizedRgb`] (`[0.0, 1.0]`).
///
/// # Arguments
/// * `raw` - Referensi citra RGB mentah milik Modul 4.
///
/// # Returns
/// Instans [`NormalizedRgb`] baru dengan kanal terjepit di rentang `[0.0, 1.0]`.
///
/// # Examples
/// ```
/// use rgb_vegetation::RgbArray;
/// use vegetation_condition::adapter::normalize_rgb;
///
/// let raw = RgbArray { width: 1, height: 1, pixels: vec![[255.0, 127.5, 0.0]] };
/// let norm = normalize_rgb(&raw);
/// assert!((norm.pixels[0][0] - 1.0).abs() < 1e-6);
/// assert!((norm.pixels[0][1] - 0.5).abs() < 1e-6);
/// ```
pub fn normalize_rgb(raw: &rgb_vegetation::RgbArray) -> NormalizedRgb {
    let pixels = raw
        .pixels
        .iter()
        .map(|&[r, g, b]| {
            [
                (r / RGB_BYTE_SCALE).clamp(0.0, 1.0),
                (g / RGB_BYTE_SCALE).clamp(0.0, 1.0),
                (b / RGB_BYTE_SCALE).clamp(0.0, 1.0),
            ]
        })
        .collect();
    NormalizedRgb {
        width: raw.width,
        height: raw.height,
        pixels,
    }
}

/// Mengonversi [`NormalizedRgb`] (`[0.0, 1.0]`) kembali ke [`rgb_vegetation::RgbArray`] (`[0.0, 255.0]`).
///
/// # Arguments
/// * `norm` - Referensi citra RGB ternormalisasi.
///
/// # Returns
/// Instans [`rgb_vegetation::RgbArray`] baru yang kompatibel dengan seluruh API Modul 4.
///
/// # Examples
/// ```
/// use vegetation_condition::adapter::denormalize_rgb;
/// use vegetation_condition::types::NormalizedRgb;
///
/// let norm = NormalizedRgb { width: 1, height: 1, pixels: vec![[1.0, 0.0, 0.5]] };
/// let raw = denormalize_rgb(&norm);
/// assert!((raw.pixels[0][0] - 255.0).abs() < 1e-6);
/// assert!((raw.pixels[0][2] - 127.5).abs() < 1e-6);
/// ```
pub fn denormalize_rgb(norm: &NormalizedRgb) -> rgb_vegetation::RgbArray {
    let pixels = norm
        .pixels
        .iter()
        .map(|&[r, g, b]| {
            [
                (r * RGB_BYTE_SCALE).clamp(0.0, RGB_BYTE_SCALE),
                (g * RGB_BYTE_SCALE).clamp(0.0, RGB_BYTE_SCALE),
                (b * RGB_BYTE_SCALE).clamp(0.0, RGB_BYTE_SCALE),
            ]
        })
        .collect();
    rgb_vegetation::RgbArray {
        width: norm.width,
        height: norm.height,
        pixels,
    }
}

/// Menghitung metrik pengayaan kanal hijau langsung menggunakan fungsi publik Modul 4 (`rgb_vegetation`).
///
/// Memanggil [`rgb_vegetation::analyze_green_pixels`] dan [`rgb_vegetation::count_green_pixels`]
/// guna memperkaya laporan kondisi kanopi secara konsisten lintas modul.
///
/// # Arguments
/// * `raw` - Referensi citra RGB mentah Modul 4 (`[0.0, 255.0]`).
/// * `mask` - Referensi masker kanopi biner hasil isolasi.
///
/// # Returns
/// Struktur [`Module4Metrics`] berisi jumlah piksel aktif serta `mean_green`, `std_green`, `max_green`.
///
/// # Examples
/// ```
/// use rgb_vegetation::RgbArray;
/// use vegetation_condition::adapter::summarize_module4_metrics;
/// use vegetation_condition::types::BinaryMask;
///
/// let raw = RgbArray { width: 2, height: 1, pixels: vec![[0.0, 100.0, 0.0], [0.0, 200.0, 0.0]] };
/// let mask = BinaryMask { width: 2, height: 1, data: vec![1, 1] };
/// let m4 = summarize_module4_metrics(&raw, &mask);
/// assert_eq!(m4.green_coverage_px, 2);
/// assert!((m4.mean_green - 150.0).abs() < 1e-6);
/// ```
pub fn summarize_module4_metrics(
    raw: &rgb_vegetation::RgbArray,
    mask: &BinaryMask,
) -> Module4Metrics {
    let stats = rgb_vegetation::analyze_green_pixels(raw);
    Module4Metrics {
        green_coverage_px: rgb_vegetation::count_green_pixels(&mask.data),
        mean_green: stats.mean_green,
        std_green: stats.std_green,
        max_green: stats.max_green,
    }
}

/// Menentukan apakah satu piksel RGB memenuhi kriteria kanopi aktif mode `AutoChromatic`.
///
/// # Scientific Grounding
/// Menggabungkan *normalized chromatic Excess Green* ($\text{ExG} > \theta_{\text{ExG}}$),
/// dominansi kanal hijau ($G > R$), dan filter luminansi ($L_{\min} < L < L_{\max}$) guna
/// menyaring tanah terbuka, pasir, aspal, bayangan gelap, serta pantulan awan/atap (Peticilă et al., 2025).
///
/// # Arguments
/// * `pixel` - Referensi piksel RGB ternormalisasi `[r, g, b]`.
/// * `config` - Referensi ambang batas [`CanopyFilterConfig`].
///
/// # Returns
/// `true` apabila piksel tergolong kanopi vegetasi aktif.
///
/// # Examples
/// ```
/// use vegetation_condition::adapter::is_active_canopy_pixel;
/// use vegetation_condition::types::CanopyFilterConfig;
///
/// let cfg = CanopyFilterConfig::canonical();
/// assert!(is_active_canopy_pixel(&[0.2, 0.6, 0.2], &cfg));
/// assert!(!is_active_canopy_pixel(&[0.5, 0.5, 0.5], &cfg));
/// ```
pub fn is_active_canopy_pixel(pixel: &[f64; 3], config: &CanopyFilterConfig) -> bool {
    let [r, g, _] = *pixel;
    let exg = pixel_chromatic_exg(pixel);
    let brightness = pixel_brightness(pixel);
    exg > config.exg_threshold
        && g > r
        && brightness > config.min_brightness
        && brightness < config.max_brightness
}

/// Mengisolasi area kanopi vegetasi secara otomatis berbasis kromatik ExG dan filter luminansi.
///
/// # Arguments
/// * `rgb` - Referensi citra RGB ternormalisasi `[0.0, 1.0]`.
/// * `config` - Referensi konfigurasi filter [`CanopyFilterConfig`].
///
/// # Returns
/// [`BinaryMask`] berdimensi sama dengan citra masukan.
///
/// # Examples
/// ```
/// use vegetation_condition::adapter::detect_canopy_chromatic;
/// use vegetation_condition::types::{CanopyFilterConfig, NormalizedRgb};
///
/// let rgb = NormalizedRgb {
///     width: 2,
///     height: 1,
///     pixels: vec![[0.2, 0.6, 0.2], [0.99, 0.99, 0.99]],
/// };
/// let mask = detect_canopy_chromatic(&rgb, &CanopyFilterConfig::canonical());
/// assert_eq!(mask.data, vec![1, 0]);
/// ```
pub fn detect_canopy_chromatic(rgb: &NormalizedRgb, config: &CanopyFilterConfig) -> BinaryMask {
    let data = rgb
        .pixels
        .iter()
        .map(|px| u8::from(is_active_canopy_pixel(px, config)))
        .collect();
    BinaryMask {
        width: rgb.width,
        height: rgb.height,
        data,
    }
}

/// Menghasilkan [`BinaryMask`] kanopi langsung memakai mesin indeks Modul 4 (`rgb_vegetation`).
///
/// Fungsi ini memanggil `rgb_vegetation::calculate_vegetation_index` diikuti
/// `rgb_vegetation::apply_threshold` secara komposisional (*Railway-Oriented Programming*).
///
/// # Arguments
/// * `raw` - Referensi citra RGB mentah Modul 4 (`[0.0, 255.0]`).
/// * `spec` - Spesifikasi metode (`"ExG"`, `"ExR"`, atau `"VARI"`) beserta nilai ambang batasnya.
///
/// # Returns
/// [`BinaryMask`] biner (`0` / `1`) berdimensi sama dengan `raw`.
///
/// # Errors
/// Mengembalikan [`PluginError::Value`] jika `spec.method` tidak dikenal oleh Modul 4 atau
/// jika `spec.threshold` berada di luar rentang `[0.0, 1.0]`.
///
/// # Examples
/// ```
/// use rgb_vegetation::RgbArray;
/// use vegetation_condition::adapter::{detect_canopy_module4, Module4MaskSpec};
///
/// let raw = RgbArray {
///     width: 2,
///     height: 1,
///     pixels: vec![[10.0, 200.0, 10.0], [100.0, 100.0, 100.0]],
/// };
/// let spec = Module4MaskSpec { method: "ExG".into(), threshold: 0.10 };
/// let mask = detect_canopy_module4(&raw, &spec)?;
/// assert_eq!(mask.data, vec![1, 0]);
/// # Ok::<(), vegetation_condition::error::PluginError>(())
/// ```
pub fn detect_canopy_module4(
    raw: &rgb_vegetation::RgbArray,
    spec: &Module4MaskSpec,
) -> Result<BinaryMask> {
    rgb_vegetation::calculate_vegetation_index(raw, &spec.method)
        .and_then(|index| rgb_vegetation::apply_threshold(&index, spec.threshold))
        .map(|data| BinaryMask {
            width: raw.width,
            height: raw.height,
            data,
        })
        .map_err(PluginError::from_module4)
}

/// Memvalidasi kesesuaian dimensi masker kanopi eksternal terhadap dimensi citra sasaran.
///
/// # Arguments
/// * `mask` - Masker biner yang hendak diperiksa.
/// * `expected` - Pasangan dimensi sasaran `(width, height)`.
///
/// # Returns
/// Masker yang tervalidasi apabila dimensinya cocok tepat dengan citra.
///
/// # Errors
/// Mengembalikan [`PluginError::Value`] jika ukuran lebar atau tinggi masker berbeda dengan citra.
///
/// # Examples
/// ```
/// use vegetation_condition::adapter::validate_mask_dimensions;
/// use vegetation_condition::types::BinaryMask;
///
/// let mask = BinaryMask { width: 2, height: 2, data: vec![1; 4] };
/// assert!(validate_mask_dimensions(mask.clone(), (2, 2)).is_ok());
/// assert!(validate_mask_dimensions(mask, (3, 2)).is_err());
/// ```
pub fn validate_mask_dimensions(mask: BinaryMask, expected: (usize, usize)) -> Result<BinaryMask> {
    let (expected_w, expected_h) = expected;
    if mask.width == expected_w
        && mask.height == expected_h
        && mask.data.len() == expected_w * expected_h
    {
        Ok(mask)
    } else {
        Err(PluginError::Value(format!(
            "mask is {}x{} ({} px) but the image is {}x{}",
            mask.width,
            mask.height,
            mask.data.len(),
            expected_w,
            expected_h
        )))
    }
}

/// Memotong masker kanopi secara murni menggunakan selektor boolean AOI tanpa mutasi larik.
///
/// # Arguments
/// * `canopy` - Referensi masker kanopi penuh.
/// * `selector` - Irisan boolean sepanjang `width * height` yang menandai piksel di dalam AOI.
///
/// # Returns
/// [`BinaryMask`] baru yang hanya mempertahankan piksel kanopi di dalam batas AOI.
///
/// # Examples
/// ```
/// use vegetation_condition::adapter::apply_aoi_selector;
/// use vegetation_condition::types::BinaryMask;
///
/// let canopy = BinaryMask { width: 3, height: 1, data: vec![1, 1, 1] };
/// let clipped = apply_aoi_selector(&canopy, &[true, false, true]);
/// assert_eq!(clipped.data, vec![1, 0, 1]);
/// ```
pub fn apply_aoi_selector(canopy: &BinaryMask, selector: &[bool]) -> BinaryMask {
    let data = canopy
        .data
        .iter()
        .zip(selector.iter())
        .map(|(&c, &keep)| if keep { c } else { 0 })
        .collect();
    BinaryMask {
        width: canopy.width,
        height: canopy.height,
        data,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chromatic_canopy_rejects_glare_and_shadow() {
        let rgb = NormalizedRgb {
            width: 4,
            height: 1,
            pixels: vec![
                [0.2, 0.6, 0.2],
                [0.5, 0.5, 0.5],
                [0.99, 0.99, 0.99],
                [0.02, 0.02, 0.02],
            ],
        };
        let mask = detect_canopy_chromatic(&rgb, &CanopyFilterConfig::canonical());
        assert_eq!(mask.data, vec![1, 0, 0, 0]);
    }

    #[test]
    fn module4_invalid_method_returns_plugin_error() {
        let raw = rgb_vegetation::RgbArray {
            width: 1,
            height: 1,
            pixels: vec![[10.0, 200.0, 10.0]],
        };
        let spec = Module4MaskSpec {
            method: "UNKNOWN".into(),
            threshold: 0.1,
        };
        assert!(detect_canopy_module4(&raw, &spec).is_err());
    }
}
