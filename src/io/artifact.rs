//! Penulisan artefak ke disk: layer PNG, JSON, dan ringkasan CSV.

use std::fs;
use std::path::Path;

use image::RgbaImage;
use serde_json::Value;

use crate::error::{PluginError, Result};
use crate::types::{BinaryMask, VegetationAnalysisOutput};

/// Spesifikasi penulisan berkas PNG masker biner berwarna transparan.
#[derive(Debug, Clone, Copy)]
pub struct MaskPngSpec<'a> {
    /// Path berkas PNG tujuan.
    pub path: &'a Path,
    /// Warna RGB foreground `[r, g, b]` bagi piksel bernilai aktif.
    pub tint: [u8; 3],
}

/// Satu baris ringkasan statistik eksperimen yang diekspor ke `module6_experiment_summary.csv`.
#[derive(Debug, Clone, PartialEq)]
pub struct ExperimentSummaryRow {
    /// Nama berkas citra drone.
    pub image_name: String,
    /// Jumlah total piksel citra.
    pub total_pixels: usize,
    /// Jumlah piksel kanopi aktif.
    pub vegetation_pixels: usize,
    /// Persentase tutupan kanopi aktif.
    pub vegetation_coverage_pct: f64,
    /// Rata-rata indeks VARI pada kanopi aktif.
    pub mean_vari: f64,
    /// Rata-rata sudut *Hue* HSL (derajat) pada kanopi aktif.
    pub mean_hue_deg: f64,
    /// Persentase kanopi kondisi *Vigorous*.
    pub vigorous_pct: f64,
    /// Persentase kanopi kondisi *Moderate Stress*.
    pub moderate_stress_pct: f64,
    /// Persentase kanopi kondisi *Severe Stress*.
    pub severe_stress_pct: f64,
    /// Persentase kanopi mengalami klorosis/menguning.
    pub yellowing_pct: f64,
    /// Persentase kanopi mengalami nekrosis/mengering.
    pub browning_pct: f64,
}

impl ExperimentSummaryRow {
    /// Membangun baris ringkasan CSV dari keluaran pipeline [`VegetationAnalysisOutput`].
    ///
    /// # Arguments
    /// * `output` - Referensi hasil analisis lengkap Modul 6.
    ///
    /// # Returns
    /// Instans [`ExperimentSummaryRow`] yang siap diserialisasi ke CSV.
    ///
    /// # Examples
    /// ```
    /// use rgb_vegetation::RgbArray;
    /// use vegetation_condition::io::ExperimentSummaryRow;
    /// use vegetation_condition::pipeline::analyze_vegetation_scene;
    /// use vegetation_condition::types::{AnalysisInput, BinaryMask, PipelineConfig};
    ///
    /// let raw = RgbArray { width: 1, height: 1, pixels: vec![[30.0, 180.0, 30.0]] };
    /// let canopy = BinaryMask { width: 1, height: 1, data: vec![1] };
    /// let cfg = PipelineConfig::canonical();
    /// let out = analyze_vegetation_scene(&AnalysisInput {
    ///     image_name: "demo.jpg",
    ///     raw_rgb: &raw,
    ///     canopy: &canopy,
    ///     config: &cfg,
    ///     bounds: None,
    ///     aoi_ring: None,
    ///     plot_requests: &[],
    /// })?;
    /// let row = ExperimentSummaryRow::from_output(&out);
    /// assert_eq!(row.image_name, "demo.jpg");
    /// # Ok::<(), vegetation_condition::error::PluginError>(())
    /// ```
    pub fn from_output(output: &VegetationAnalysisOutput) -> Self {
        Self {
            image_name: output.image_name.clone(),
            total_pixels: output.total_pixels,
            vegetation_pixels: output.vegetation_pixels,
            vegetation_coverage_pct: output.vegetation_coverage_pct,
            mean_vari: output.mean_vari,
            mean_hue_deg: output.color_stats.mean_hue_deg,
            vigorous_pct: output.condition_stats.vigorous_pct,
            moderate_stress_pct: output.condition_stats.moderate_pct,
            severe_stress_pct: output.condition_stats.severe_pct,
            yellowing_pct: output.yellowing_pct,
            browning_pct: output.browning_pct,
        }
    }
}

/// Mengubah kode kelas kondisi (`0..=3`) menjadi warna RGBA overlay.
///
/// # Arguments
/// * `class_code` - Kode diskrit kelas kondisi (`0`..=`3`).
///
/// # Returns
/// Array warna RGBA `[r, g, b, a]`.
///
/// # Examples
/// ```
/// use vegetation_condition::types::ConditionClass;
///
/// assert_eq!(ConditionClass::Vigorous.code(), 3);
/// ```
const fn condition_class_rgba(class_code: u8) -> [u8; 4] {
    match class_code {
        3 => [46, 160, 67, 210],
        2 => [230, 180, 40, 210],
        1 => [200, 60, 40, 210],
        _ => [0, 0, 0, 0],
    }
}

/// Menyimpan peta klasifikasi kondisi tiga tingkat sebagai citra RGBA PNG transparan.
///
/// # Arguments
/// * `output` - Referensi hasil lengkap [`VegetationAnalysisOutput`].
/// * `path` - Path berkas PNG tujuan.
///
/// # Returns
/// `Ok(())` jika berkas berhasil disimpan ke disk.
///
/// # Errors
/// Mengembalikan [`PluginError::Value`] jika ukuran buffer tidak cocok dengan dimensi citra,
/// atau [`PluginError::Io`] saat gagal menyimpan berkas PNG.
///
/// # Examples
/// ```
/// use std::path::Path;
/// use vegetation_condition::io::write_condition_png;
/// use vegetation_condition::types::VegetationAnalysisOutput;
///
/// let _fn_ref: fn(&VegetationAnalysisOutput, &Path) -> vegetation_condition::error::Result<()> = write_condition_png;
/// ```
pub fn write_condition_png(output: &VegetationAnalysisOutput, path: &Path) -> Result<()> {
    let rgba: Vec<u8> = output
        .classes
        .iter()
        .copied()
        .flat_map(condition_class_rgba)
        .collect();
    RgbaImage::from_raw(
        output.canopy.width as u32,
        output.canopy.height as u32,
        rgba,
    )
    .ok_or_else(|| PluginError::Value("class map size does not match image size".into()))?
    .save(path)
    .map_err(|e| PluginError::Io(e.to_string()))
}

/// Menyimpan masker biner (klorosis atau nekrosis) sebagai PNG RGBA berlatar belakang transparan.
///
/// # Arguments
/// * `mask` - Referensi [`BinaryMask`] biner (`0` / `1`).
/// * `spec` - Spesifikasi path keluaran serta warna tint RGB ([`MaskPngSpec`]).
///
/// # Returns
/// `Ok(())` jika berkas berhasil ditulis ke disk.
///
/// # Errors
/// Mengembalikan [`PluginError::Value`] apabila panjang buffer tidak sesuai dimensi masker,
/// atau [`PluginError::Io`] saat penulisan ke disk gagal.
///
/// # Examples
/// ```
/// use std::path::Path;
/// use vegetation_condition::io::{write_mask_png, MaskPngSpec};
/// use vegetation_condition::types::BinaryMask;
///
/// let _fn_ref: fn(&BinaryMask, &MaskPngSpec<'_>) -> vegetation_condition::error::Result<()> = write_mask_png;
/// ```
pub fn write_mask_png(mask: &BinaryMask, spec: &MaskPngSpec<'_>) -> Result<()> {
    let tint = spec.tint;
    let rgba: Vec<u8> = mask
        .data
        .iter()
        .flat_map(|&hit| {
            if hit == 0 {
                [0, 0, 0, 0]
            } else {
                [tint[0], tint[1], tint[2], 220]
            }
        })
        .collect();
    RgbaImage::from_raw(mask.width as u32, mask.height as u32, rgba)
        .ok_or_else(|| PluginError::Value("mask size does not match image size".into()))?
        .save(spec.path)
        .map_err(|e| PluginError::Io(e.to_string()))
}

/// Menyimpan objek [`serde_json::Value`] berformat rapi (*pretty-printed*) ke berkas disk.
///
/// # Arguments
/// * `path` - Path berkas JSON tujuan.
/// * `value` - Referensi nilai JSON yang hendak ditulis.
///
/// # Returns
/// `Ok(())` jika penulisan berhasil.
///
/// # Errors
/// Mengembalikan [`PluginError::Io`] jika serialisasi atau penulisan berkas gagal.
///
/// # Examples
/// ```
/// use std::path::Path;
/// use serde_json::Value;
/// use vegetation_condition::io::write_json_file;
///
/// let _fn_ref: fn(&Path, &Value) -> vegetation_condition::error::Result<()> = write_json_file;
/// ```
pub fn write_json_file(path: &Path, value: &Value) -> Result<()> {
    let text = serde_json::to_string_pretty(value).map_err(|e| PluginError::Io(e.to_string()))?;
    fs::write(path, text).map_err(|e| PluginError::Io(e.to_string()))
}

/// Membulatkan nilai `f64` dengan jumlah angka desimal yang ditentukan.
///
/// # Arguments
/// * `value` - Nilai masukan `f64`.
/// * `decimals` - Jumlah angka desimal (eksponen berbasis 10).
///
/// # Returns
/// Nilai `f64` terbulatkan.
///
/// # Examples
/// ```
/// use vegetation_condition::io::ExperimentSummaryRow;
///
/// assert_eq!(std::mem::size_of::<ExperimentSummaryRow>() > 0, true);
/// ```
fn round_decimals(value: f64, decimals: i32) -> f64 {
    if value.is_finite() {
        let factor = 10.0_f64.powi(decimals);
        (value * factor).round() / factor
    } else {
        value
    }
}

/// Mengekspor daftar [`ExperimentSummaryRow`] ke berkas CSV berstandar Modul 6 secara murni.
///
/// # Arguments
/// * `rows` - Irisan daftar baris ringkasan hasil eksperimen.
/// * `output_path` - Path berkas CSV tujuan (`module6_experiment_summary.csv`).
///
/// # Returns
/// `Ok(())` jika berkas CSV berhasil ditulis ke disk.
///
/// # Errors
/// Mengembalikan [`PluginError::Io`] jika pembuatan direktori induk atau penulisan berkas gagal.
///
/// # Examples
/// ```
/// use std::path::Path;
/// use vegetation_condition::io::{write_summary_csv, ExperimentSummaryRow};
///
/// let _fn_ref: fn(&[ExperimentSummaryRow], &Path) -> vegetation_condition::error::Result<()> = write_summary_csv;
/// ```
pub fn write_summary_csv(rows: &[ExperimentSummaryRow], output_path: &Path) -> Result<()> {
    if let Some(parent) = output_path.parent() {
        fs::create_dir_all(parent).map_err(|e| PluginError::Io(e.to_string()))?;
    }
    let header = "image_name,total_pixels,vegetation_pixels,vegetation_coverage_pct,mean_vari,mean_hue_deg,vigorous_pct,moderate_stress_pct,severe_stress_pct,yellowing_pct,browning_pct";
    let csv_body: String = std::iter::once(header.to_string())
        .chain(rows.iter().map(|row| {
            format!(
                "{},{},{},{},{},{},{},{},{},{},{}",
                row.image_name,
                row.total_pixels,
                row.vegetation_pixels,
                round_decimals(row.vegetation_coverage_pct, 4),
                round_decimals(row.mean_vari, 4),
                round_decimals(row.mean_hue_deg, 2),
                round_decimals(row.vigorous_pct, 2),
                round_decimals(row.moderate_stress_pct, 2),
                round_decimals(row.severe_stress_pct, 2),
                round_decimals(row.yellowing_pct, 2),
                round_decimals(row.browning_pct, 2),
            )
        }))
        .collect::<Vec<_>>()
        .join("\n")
        + "\n";
    fs::write(output_path, csv_body).map_err(|e| PluginError::Io(e.to_string()))
}
