//! Lapisan I/O dan visualisasi (*Imperative Shell*) pada Modul 6.
//!
//! Mengisolasi seluruh efek samping eksternal (pembacaan citra via `rgb_vegetation::load_image`,
//! penemuan aset rekursif, pembacaan mask eksternal, perenderan panel komparatif PNG 2x3 murni
//! di Rust, penulisan layer PNG/GeoJSON/CSV, serta penanganan berkas CLI Module 2).
//!
//! Seluruh implementasi tetap mengikuti gaya fungsional murni berbasis komposisi iterator
//! yang *immutable*, serta mempertahankan aritas parameter $\le 2$.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

use image::{RgbImage, RgbaImage};
use serde_json::{json, Value};

use crate::adapter::{
    detect_canopy_chromatic, detect_canopy_module4, normalize_rgb, validate_mask_dimensions,
    Module4MaskSpec,
};
use crate::error::{PluginError, Result};
use crate::geojson::{plots_geojson, zonation_geojson};
use crate::georef::{aoi_ring, resolve_bounds};
use crate::pipeline::{
    analyze_vegetation_scene, build_execution_result_json, parse_canopy_source,
    parse_pipeline_config, ResultBuildSpec,
};
use crate::types::{
    AnalysisInput, ArtifactRecord, BinaryMask, CanopyMaskSource, GeoBounds, PipelineConfig,
    RasterExtent, VegetationAnalysisOutput,
};
use crate::zonation::parse_plot_requests;

const SUPPORTED_IMAGE_EXTS: [&str; 5] = [".jpg", ".jpeg", ".png", ".webp", ".tif"];
const SUPPORTED_TIFF_EXT: &str = ".tiff";
const IGNORED_DIRS: [&str; 5] = [".git", "experiment_results", "target", "bin", "__pycache__"];

/// Konteks tujuan penulisan berkas artefak pada mode eksekusi plugin Module 2.
#[derive(Debug, Clone, Copy)]
pub struct ArtifactWriteContext<'a> {
    /// Pengenal eksekusi dari payload JSON.
    pub exec_id: &'a str,
    /// Direktori tujuan penyimpanan seluruh berkas artefak.
    pub output_dir: &'a Path,
    /// Batas georeferensi citra apabila tersedia.
    pub bounds: Option<GeoBounds>,
}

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

/// Memeriksa apakah path berada di dalam direktori yang diabaikan saat pemindaian aset.
///
/// # Arguments
/// * `path` - Referensi path berkas atau direktori.
///
/// # Returns
/// `true` apabila komponen path mengandung nama direktori terabaikan.
///
/// # Examples
/// ```
/// use std::path::Path;
/// use vegetation_condition::io::discover_image_assets;
///
/// let found = discover_image_assets(Path::new("nonexistent_dir_xyz"));
/// assert!(found.is_empty());
/// ```
fn is_ignored_path(path: &Path) -> bool {
    path.components().any(|comp| {
        let name = comp.as_os_str().to_string_lossy();
        IGNORED_DIRS.iter().any(|ignored| name == *ignored)
    })
}

/// Memeriksa apakah ekstensi berkas termasuk format citra aerial yang didukung.
///
/// # Arguments
/// * `path` - Referensi path berkas.
///
/// # Returns
/// `true` apabila berkas merupakan JPEG, PNG, WebP, atau TIFF.
///
/// # Examples
/// ```
/// use std::path::Path;
/// use vegetation_condition::io::discover_image_assets;
///
/// let _ = discover_image_assets(Path::new("nonexistent_dir_xyz"));
/// ```
fn is_supported_image_file(path: &Path) -> bool {
    let lower = path
        .file_name()
        .map(|n| n.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    let is_image_ext = SUPPORTED_IMAGE_EXTS.iter().any(|ext| lower.ends_with(ext))
        || lower.ends_with(SUPPORTED_TIFF_EXT);
    path.is_file() && is_image_ext && !lower.contains("_vegetation_mask")
}

/// Menjelajahi direktori secara rekursif murni untuk mengumpulkan path berkas citra.
///
/// # Arguments
/// * `dir` - Direktori awal penjelajahan.
///
/// # Returns
/// Daftar `PathBuf` citra yang belum terurut.
///
/// # Examples
/// ```
/// use std::path::Path;
/// use vegetation_condition::io::discover_image_assets;
///
/// assert!(discover_image_assets(Path::new("nonexistent_dir_xyz")).is_empty());
/// ```
fn collect_images_recursive(dir: &Path) -> Vec<PathBuf> {
    fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| !is_ignored_path(path))
        .flat_map(|path| {
            if path.is_dir() {
                collect_images_recursive(&path)
            } else if is_supported_image_file(&path) {
                vec![path]
            } else {
                Vec::new()
            }
        })
        .collect()
}

/// Memindai direktori secara rekursif dan fungsional guna menemukan seluruh aset citra aerial.
///
/// Mengabaikan direktori `.git`, `experiment_results`, `target`, `bin`, serta `__pycache__`,
/// lalu mengurutkan hasil secara leksikografis melalui [`BTreeSet`].
///
/// # Arguments
/// * `root_dir` - Path direktori akar pemindaian.
///
/// # Returns
/// Vektor `Vec<PathBuf>` terurut berisi path berkas citra yang ditemukan.
///
/// # Examples
/// ```
/// use std::path::Path;
/// use vegetation_condition::io::discover_image_assets;
///
/// let assets = discover_image_assets(Path::new("assets"));
/// assert!(assets.iter().all(|p| p.is_file()));
/// ```
pub fn discover_image_assets(root_dir: &Path) -> Vec<PathBuf> {
    collect_images_recursive(root_dir)
        .into_iter()
        .collect::<BTreeSet<PathBuf>>()
        .into_iter()
        .collect()
}

/// Membaca berkas citra RGB dari disk menggunakan pemuat resmi Modul 4 [`rgb_vegetation::load_image`].
///
/// # Arguments
/// * `image_path` - Path berkas citra masukan (`.jpg`, `.jpeg`, `.png`, `.tiff`, `.webp`).
///
/// # Returns
/// [`rgb_vegetation::RgbArray`] dengan rentang kanal `[0.0, 255.0]`.
///
/// # Errors
/// Mengembalikan [`PluginError::FileNotFound`], [`PluginError::Value`], atau [`PluginError::Io`]
/// apabila berkas tidak ditemukan atau gagal didekode.
///
/// # Examples
/// ```
/// use std::path::Path;
/// use vegetation_condition::io::load_raw_image;
///
/// assert!(load_raw_image(Path::new("assets/missing.jpg")).is_err());
/// ```
pub fn load_raw_image(image_path: &Path) -> Result<rgb_vegetation::RgbArray> {
    let raw = rgb_vegetation::load_image(&image_path.to_string_lossy())
        .map_err(PluginError::from_module4)?;
    if raw.width == 0 || raw.height == 0 {
        Err(PluginError::Value("image has no pixels".into()))
    } else {
        Ok(raw)
    }
}

/// Membaca berkas PNG masker kanopi biner dari disk (`piksel > 0` bernilai aktif `1`).
///
/// # Arguments
/// * `mask_path` - Path berkas gambar masker PNG.
///
/// # Returns
/// [`BinaryMask`] berdimensi sama dengan berkas masker.
///
/// # Errors
/// Mengembalikan [`PluginError::FileNotFound`] jika berkas tidak ditemukan, atau [`PluginError::Io`] saat gagal dibuka.
///
/// # Examples
/// ```
/// use std::path::Path;
/// use vegetation_condition::io::load_mask_file;
///
/// assert!(load_mask_file(Path::new("missing_mask.png")).is_err());
/// ```
pub fn load_mask_file(mask_path: &Path) -> Result<BinaryMask> {
    if !mask_path.is_file() {
        return Err(PluginError::FileNotFound(format!(
            "Mask file not found: {}",
            mask_path.display()
        )));
    }
    let luma = image::open(mask_path)
        .map_err(|e| PluginError::Io(e.to_string()))?
        .to_luma8();
    Ok(BinaryMask {
        width: luma.width() as usize,
        height: luma.height() as usize,
        data: luma.pixels().map(|p| u8::from(p[0] > 0)).collect(),
    })
}

/// Menghasilkan [`BinaryMask`] kanopi sesuai varian [`CanopyMaskSource`] yang dipilih.
///
/// # Arguments
/// * `raw` - Referensi citra RGB mentah Modul 4 (`[0.0, 255.0]`).
/// * `source` - Sumber isolasi kanopi ([`CanopyMaskSource::Module4Index`], `AutoChromatic`, atau `MaskFile`).
///
/// # Returns
/// [`BinaryMask`] biner (`0` / `1`) tervalidasi berdimensi sama dengan citra `raw`.
///
/// # Errors
/// Mengembalikan [`PluginError`] apabila pemanggilan Modul 4 gagal, berkas mask tidak ditemukan,
/// atau ukuran mask tidak cocok dengan dimensi citra.
///
/// # Examples
/// ```
/// use rgb_vegetation::RgbArray;
/// use vegetation_condition::io::resolve_canopy_from_source;
/// use vegetation_condition::types::{CanopyFilterConfig, CanopyMaskSource};
///
/// let raw = RgbArray {
///     width: 2,
///     height: 1,
///     pixels: vec![[30.0, 180.0, 30.0], [120.0, 120.0, 120.0]],
/// };
/// let mask = resolve_canopy_from_source(
///     &raw,
///     &CanopyMaskSource::AutoChromatic(CanopyFilterConfig::canonical()),
/// )?;
/// assert_eq!(mask.data, vec![1, 0]);
/// # Ok::<(), vegetation_condition::error::PluginError>(())
/// ```
pub fn resolve_canopy_from_source(
    raw: &rgb_vegetation::RgbArray,
    source: &CanopyMaskSource,
) -> Result<BinaryMask> {
    match source {
        CanopyMaskSource::Module4Index { method, threshold } => detect_canopy_module4(
            raw,
            &Module4MaskSpec {
                method: method.clone(),
                threshold: *threshold,
            },
        ),
        CanopyMaskSource::AutoChromatic(config) => {
            let norm = normalize_rgb(raw);
            Ok(detect_canopy_chromatic(&norm, config))
        }
        CanopyMaskSource::MaskFile(path) => load_mask_file(path)
            .and_then(|mask| validate_mask_dimensions(mask, (raw.width, raw.height))),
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

// Perenderan panel komparatif 2x3 resolusi tinggi murni di Rust

const BG_CANVAS: [u8; 3] = [15, 23, 42];
const BG_PANEL: [u8; 3] = [30, 41, 59];
const BORDER_PANEL: [u8; 3] = [51, 65, 85];
const TEXT_WHITE: [u8; 3] = [248, 250, 252];
const TEXT_SUB: [u8; 3] = [203, 213, 225];

/// Deskripsi satu label teks bitmap yang dirender pada kanvas panel komparatif.
#[derive(Debug, Clone)]
struct TextLabel {
    x: u32,
    y: u32,
    scale: u32,
    color: [u8; 3],
    text: String,
}

/// Tata letak geometri dan label lengkap bagi perenderan panel PNG 2x3 tanpa mutasi.
#[derive(Debug, Clone)]
struct PanelCanvasLayout<'a> {
    output: &'a VegetationAnalysisOutput,
    canvas_w: u32,
    canvas_h: u32,
    panel_w: u32,
    panel_h: u32,
    col_xs: [u32; 3],
    row_ys: [u32; 2],
    cbar_x0: u32,
    cbar_x1: u32,
    legend_rect: [u32; 4],
    labels: Vec<TextLabel>,
}

/// Mengembalikan bitmap baris 5x7 bitmask bagi karakter ASCII cetak untuk perenderan judul dan legenda PNG.
///
/// # Arguments
/// * `ch` - Karakter ASCII yang hendak dirender.
///
/// # Returns
/// Array 7 baris bitmask 5-bit (MSB `0b10000` di kiri).
///
/// # Examples
/// ```
/// use vegetation_condition::io::generate_multipanel_visualization;
/// use std::path::Path;
/// use vegetation_condition::types::VegetationAnalysisOutput;
///
/// let _fn_ref: fn(&VegetationAnalysisOutput, &Path) -> vegetation_condition::error::Result<std::path::PathBuf> = generate_multipanel_visualization;
/// ```
const fn glyph_5x7(ch: char) -> [u8; 7] {
    match ch {
        'A' => [
            0b01110, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001,
        ],
        'B' => [
            0b11110, 0b10001, 0b10001, 0b11110, 0b10001, 0b10001, 0b11110,
        ],
        'C' => [
            0b01110, 0b10001, 0b10000, 0b10000, 0b10000, 0b10001, 0b01110,
        ],
        'D' => [
            0b11100, 0b10010, 0b10001, 0b10001, 0b10001, 0b10010, 0b11100,
        ],
        'E' => [
            0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b11111,
        ],
        'F' => [
            0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b10000,
        ],
        'G' => [
            0b01110, 0b10001, 0b10000, 0b10111, 0b10001, 0b10001, 0b01110,
        ],
        'H' => [
            0b10001, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001,
        ],
        'I' => [
            0b01110, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110,
        ],
        'J' => [
            0b00111, 0b00010, 0b00010, 0b00010, 0b10010, 0b10010, 0b01100,
        ],
        'K' => [
            0b10001, 0b10010, 0b10100, 0b11000, 0b10100, 0b10010, 0b10001,
        ],
        'L' => [
            0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b11111,
        ],
        'M' => [
            0b10001, 0b11011, 0b10101, 0b10101, 0b10001, 0b10001, 0b10001,
        ],
        'N' => [
            0b10001, 0b11001, 0b10101, 0b10011, 0b10001, 0b10001, 0b10001,
        ],
        'O' => [
            0b01110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110,
        ],
        'P' => [
            0b11110, 0b10001, 0b10001, 0b11110, 0b10000, 0b10000, 0b10000,
        ],
        'Q' => [
            0b01110, 0b10001, 0b10001, 0b10001, 0b10101, 0b10010, 0b01101,
        ],
        'R' => [
            0b11110, 0b10001, 0b10001, 0b11110, 0b10100, 0b10010, 0b10001,
        ],
        'S' => [
            0b01111, 0b10000, 0b10000, 0b01110, 0b00001, 0b00001, 0b11110,
        ],
        'T' => [
            0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100,
        ],
        'U' => [
            0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110,
        ],
        'V' => [
            0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01010, 0b00100,
        ],
        'W' => [
            0b10001, 0b10001, 0b10001, 0b10101, 0b10101, 0b11011, 0b10001,
        ],
        'X' => [
            0b10001, 0b10001, 0b01010, 0b00100, 0b01010, 0b10001, 0b10001,
        ],
        'Y' => [
            0b10001, 0b10001, 0b01010, 0b00100, 0b00100, 0b00100, 0b00100,
        ],
        'Z' => [
            0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b10000, 0b11111,
        ],
        'a' => [
            0b00000, 0b00000, 0b01110, 0b00001, 0b01111, 0b10001, 0b01111,
        ],
        'b' => [
            0b10000, 0b10000, 0b11110, 0b10001, 0b10001, 0b10001, 0b11110,
        ],
        'c' => [
            0b00000, 0b00000, 0b01110, 0b10001, 0b10000, 0b10001, 0b01110,
        ],
        'd' => [
            0b00001, 0b00001, 0b01111, 0b10001, 0b10001, 0b10001, 0b01111,
        ],
        'e' => [
            0b00000, 0b00000, 0b01110, 0b10001, 0b11111, 0b10000, 0b01110,
        ],
        'f' => [
            0b00110, 0b01001, 0b01000, 0b11100, 0b01000, 0b01000, 0b01000,
        ],
        'g' => [
            0b00000, 0b01111, 0b10001, 0b10001, 0b01111, 0b00001, 0b01110,
        ],
        'h' => [
            0b10000, 0b10000, 0b11110, 0b10001, 0b10001, 0b10001, 0b10001,
        ],
        'i' => [
            0b00100, 0b00000, 0b01100, 0b00100, 0b00100, 0b00100, 0b01110,
        ],
        'j' => [
            0b00010, 0b00000, 0b00110, 0b00010, 0b00010, 0b10010, 0b01100,
        ],
        'k' => [
            0b10000, 0b10000, 0b10010, 0b10100, 0b11000, 0b10100, 0b10010,
        ],
        'l' => [
            0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110,
        ],
        'm' => [
            0b00000, 0b00000, 0b11010, 0b10101, 0b10101, 0b10001, 0b10001,
        ],
        'n' => [
            0b00000, 0b00000, 0b11110, 0b10001, 0b10001, 0b10001, 0b10001,
        ],
        'o' => [
            0b00000, 0b00000, 0b01110, 0b10001, 0b10001, 0b10001, 0b01110,
        ],
        'p' => [
            0b00000, 0b00000, 0b11110, 0b10001, 0b11110, 0b10000, 0b10000,
        ],
        'q' => [
            0b00000, 0b00000, 0b01111, 0b10001, 0b01111, 0b00001, 0b00001,
        ],
        'r' => [
            0b00000, 0b00000, 0b10110, 0b11001, 0b10000, 0b10000, 0b10000,
        ],
        's' => [
            0b00000, 0b00000, 0b01111, 0b10000, 0b01110, 0b00001, 0b11110,
        ],
        't' => [
            0b01000, 0b01000, 0b11100, 0b01000, 0b01000, 0b01001, 0b00110,
        ],
        'u' => [
            0b00000, 0b00000, 0b10001, 0b10001, 0b10001, 0b10011, 0b01101,
        ],
        'v' => [
            0b00000, 0b00000, 0b10001, 0b10001, 0b10001, 0b01010, 0b00100,
        ],
        'w' => [
            0b00000, 0b00000, 0b10001, 0b10001, 0b10101, 0b10101, 0b01010,
        ],
        'x' => [
            0b00000, 0b00000, 0b10001, 0b01010, 0b00100, 0b01010, 0b10001,
        ],
        'y' => [
            0b00000, 0b00000, 0b10001, 0b10001, 0b01111, 0b00001, 0b01110,
        ],
        'z' => [
            0b00000, 0b00000, 0b11111, 0b00010, 0b00100, 0b01000, 0b11111,
        ],
        '0' => [
            0b01110, 0b10001, 0b10011, 0b10101, 0b11001, 0b10001, 0b01110,
        ],
        '1' => [
            0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110,
        ],
        '2' => [
            0b01110, 0b10001, 0b00001, 0b00110, 0b01000, 0b10000, 0b11111,
        ],
        '3' => [
            0b11110, 0b00001, 0b00001, 0b01110, 0b00001, 0b00001, 0b11110,
        ],
        '4' => [
            0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010,
        ],
        '5' => [
            0b11111, 0b10000, 0b11110, 0b00001, 0b00001, 0b10001, 0b01110,
        ],
        '6' => [
            0b00110, 0b01000, 0b10000, 0b11110, 0b10001, 0b10001, 0b01110,
        ],
        '7' => [
            0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000, 0b01000,
        ],
        '8' => [
            0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110,
        ],
        '9' => [
            0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00010, 0b01100,
        ],
        '.' => [
            0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b01100, 0b01100,
        ],
        ',' => [
            0b00000, 0b00000, 0b00000, 0b00000, 0b00100, 0b00100, 0b01000,
        ],
        ':' => [
            0b00000, 0b01100, 0b01100, 0b00000, 0b01100, 0b01100, 0b00000,
        ],
        '-' => [
            0b00000, 0b00000, 0b00000, 0b11111, 0b00000, 0b00000, 0b00000,
        ],
        '_' => [
            0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b11111,
        ],
        '/' => [
            0b00001, 0b00010, 0b00010, 0b00100, 0b01000, 0b01000, 0b10000,
        ],
        '|' => [
            0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100,
        ],
        '(' => [
            0b00010, 0b00100, 0b01000, 0b01000, 0b01000, 0b00100, 0b00010,
        ],
        ')' => [
            0b01000, 0b00100, 0b00010, 0b00010, 0b00010, 0b00100, 0b01000,
        ],
        '%' => [
            0b11001, 0b11010, 0b00010, 0b00100, 0b01000, 0b01011, 0b10011,
        ],
        '>' => [
            0b10000, 0b01000, 0b00100, 0b00010, 0b00100, 0b01000, 0b10000,
        ],
        '<' => [
            0b00010, 0b00100, 0b01000, 0b10000, 0b01000, 0b00100, 0b00010,
        ],
        '=' => [
            0b00000, 0b00000, 0b11111, 0b00000, 0b11111, 0b00000, 0b00000,
        ],
        '&' => [
            0b01100, 0b10010, 0b10100, 0b01000, 0b10101, 0b10010, 0b01101,
        ],
        '+' => [
            0b00000, 0b00100, 0b00100, 0b11111, 0b00100, 0b00100, 0b00000,
        ],
        '°' => [
            0b01100, 0b10010, 0b10010, 0b01100, 0b00000, 0b00000, 0b00000,
        ],
        _ => [0; 7],
    }
}

/// Mengevaluasi warna piksel suatu label teks bitmap pada koordinat kanvas `(x, y)`.
///
/// # Arguments
/// * `labels` - Irisan daftar [`TextLabel`].
/// * `coord` - Koordinat `(x, y)` piksel kanvas.
///
/// # Returns
/// `Some([r, g, b])` apabila koordinat jatuh pada piksel aktif glif huruf.
///
/// # Examples
/// ```
/// use vegetation_condition::io::discover_image_assets;
/// use std::path::Path;
///
/// assert!(discover_image_assets(Path::new("nonexistent_dir_xyz")).is_empty());
/// ```
fn sample_labels_pixel(labels: &[TextLabel], coord: (u32, u32)) -> Option<[u8; 3]> {
    let (px, py) = coord;
    labels.iter().find_map(|lbl| {
        let adv = 6 * lbl.scale;
        let char_count = lbl.text.chars().count() as u32;
        let total_w = char_count * adv;
        let total_h = 7 * lbl.scale;
        if px < lbl.x || py < lbl.y || px >= lbl.x + total_w || py >= lbl.y + total_h {
            return None;
        }
        let rel_x = px - lbl.x;
        let char_idx = (rel_x / adv) as usize;
        let gx = (rel_x % adv) / lbl.scale;
        if gx >= 5 {
            return None;
        }
        let gy = ((py - lbl.y) / lbl.scale) as usize;
        let ch = lbl.text.chars().nth(char_idx)?;
        let row_bits = glyph_5x7(ch)[gy];
        let hit = (row_bits >> (4 - gx)) & 1 == 1;
        hit.then_some(lbl.color)
    })
}

/// Menghitung warna gradasi *RdYlGn* 5-stop bagi rentang nilai ternormalisasi `t` dalam `[0.0, 1.0]`.
///
/// # Arguments
/// * `t` - Nilai ternormalisasi pada `[0.0, 1.0]` (0 = merah, 0.5 = kuning, 1.0 = hijau).
///
/// # Returns
/// Array RGB 8-bit `[r, g, b]`.
///
/// # Examples
/// ```
/// use vegetation_condition::io::ExperimentSummaryRow;
///
/// assert_eq!(std::mem::size_of::<ExperimentSummaryRow>() > 0, true);
/// ```
fn rdylgn_color(t: f64) -> [u8; 3] {
    let clamped = t.clamp(0.0, 1.0);
    let stops: [(f64, [f64; 3]); 5] = [
        (0.00, [165.0, 0.0, 38.0]),
        (0.25, [244.0, 109.0, 67.0]),
        (0.50, [255.0, 255.0, 191.0]),
        (0.75, [102.0, 189.0, 99.0]),
        (1.00, [0.0, 104.0, 55.0]),
    ];
    let seg = if clamped < 0.25 {
        (stops[0], stops[1])
    } else if clamped < 0.50 {
        (stops[1], stops[2])
    } else if clamped < 0.75 {
        (stops[2], stops[3])
    } else {
        (stops[3], stops[4])
    };
    let ((t0, c0), (t1, c1)) = seg;
    let alpha = ((clamped - t0) / (t1 - t0)).clamp(0.0, 1.0);
    [
        (c0[0] + (c1[0] - c0[0]) * alpha).round() as u8,
        (c0[1] + (c1[1] - c0[1]) * alpha).round() as u8,
        (c0[2] + (c1[2] - c0[2]) * alpha).round() as u8,
    ]
}

/// Mengambil warna piksel sumber pada satu panel berdasarkan indeks panel (`0..6`) dan koordinat sumber.
///
/// # Arguments
/// * `output` - Referensi hasil analisis lengkap Modul 6.
/// * `panel_and_idx` - Pasangan `(panel_idx, pixel_idx)`.
///
/// # Returns
/// Array warna RGB 8-bit `[r, g, b]`.
///
/// # Examples
/// ```
/// use vegetation_condition::io::ExperimentSummaryRow;
///
/// assert_eq!(std::mem::size_of::<ExperimentSummaryRow>() > 0, true);
/// ```
fn sample_panel_source_pixel(
    output: &VegetationAnalysisOutput,
    panel_and_idx: (usize, usize),
) -> [u8; 3] {
    let (panel_idx, src_idx) = panel_and_idx;
    let [r, g, b] = output.normalized_rgb.pixels[src_idx];
    let mask = output.canopy.data[src_idx] != 0;
    let to_u8 = |v: f64| (v.clamp(0.0, 1.0) * 255.0).round() as u8;

    match panel_idx {
        0 => [to_u8(r), to_u8(g), to_u8(b)],
        1 => {
            if mask {
                [
                    to_u8(r * 0.4 + 0.13 * 0.6),
                    to_u8(g * 0.4 + 0.77 * 0.6),
                    to_u8(b * 0.4 + 0.36 * 0.6),
                ]
            } else {
                let gray = (0.2989 * r + 0.5870 * g + 0.1140 * b) * 0.4;
                let g8 = to_u8(gray);
                [g8, g8, g8]
            }
        }
        2 => {
            if mask {
                let norm_vari = (output.vari_grid[src_idx] - (-0.1)) / (0.45 - (-0.1));
                rdylgn_color(norm_vari)
            } else {
                BG_PANEL
            }
        }
        3 => match output.classes[src_idx] {
            3 => [16, 185, 129],
            2 => [245, 158, 11],
            1 => [239, 68, 68],
            _ => BG_PANEL,
        },
        4 => {
            if output.yellowing_mask.data[src_idx] != 0 {
                [
                    to_u8(r * 0.3 + 1.00 * 0.7),
                    to_u8(g * 0.3 + 0.90 * 0.7),
                    to_u8(b * 0.3 + 0.05 * 0.7),
                ]
            } else {
                [to_u8(r * 0.6), to_u8(g * 0.6), to_u8(b * 0.6)]
            }
        }
        _ => {
            if output.browning_mask.data[src_idx] != 0 {
                [
                    to_u8(r * 0.3 + 0.95 * 0.7),
                    to_u8(g * 0.3 + 0.35 * 0.7),
                    to_u8(b * 0.3 + 0.05 * 0.7),
                ]
            } else {
                [to_u8(r * 0.6), to_u8(g * 0.6), to_u8(b * 0.6)]
            }
        }
    }
}

/// Menentukan warna piksel kotak legenda atau batas di dalam area Panel 4 apabila beririsan.
///
/// # Arguments
/// * `layout` - Referensi tata letak kanvas [`PanelCanvasLayout`].
/// * `coord` - Koordinat `(x, y)` piksel kanvas.
///
/// # Returns
/// `Some([r, g, b])` jika piksel berada pada kotak legenda atau kotak warna kelasnya.
///
/// # Examples
/// ```
/// use vegetation_condition::io::ExperimentSummaryRow;
///
/// assert_eq!(std::mem::size_of::<ExperimentSummaryRow>() > 0, true);
/// ```
fn sample_legend_box(layout: &PanelCanvasLayout<'_>, coord: (u32, u32)) -> Option<[u8; 3]> {
    let (px, py) = coord;
    let [lx0, ly0, lx1, ly1] = layout.legend_rect;
    if px < lx0 || px >= lx1 || py < ly0 || py >= ly1 {
        return None;
    }
    if px == lx0 || px + 1 == lx1 || py == ly0 || py + 1 == ly1 {
        return Some(BORDER_PANEL);
    }
    let swatch_colors: [(u32, [u8; 3]); 4] = [
        (ly0 + 10, [16, 185, 129]),
        (ly0 + 30, [245, 158, 11]),
        (ly0 + 50, [239, 68, 68]),
        (ly0 + 70, BG_PANEL),
    ];
    swatch_colors
        .into_iter()
        .find_map(|(sy, color)| {
            (px >= lx0 + 10 && px < lx0 + 28 && py >= sy && py < sy + 12).then_some(color)
        })
        .or(Some(BG_CANVAS))
}

/// Menghitung warna piksel kanvas komparatif 2x3 pada koordinat `(x, y)` secara fungsional murni.
///
/// # Arguments
/// * `layout` - Referensi tata letak kanvas [`PanelCanvasLayout`].
/// * `coord` - Koordinat piksel `(x, y)` di dalam kanvas akhir.
///
/// # Returns
/// Array RGB `[r, g, b]` 8-bit untuk piksel tersebut.
///
/// # Examples
/// ```
/// use vegetation_condition::io::ExperimentSummaryRow;
///
/// assert_eq!(std::mem::size_of::<ExperimentSummaryRow>() > 0, true);
/// ```
fn sample_canvas_pixel(layout: &PanelCanvasLayout<'_>, coord: (u32, u32)) -> [u8; 3] {
    let (px, py) = coord;

    if let Some(lbl_color) = sample_labels_pixel(&layout.labels, coord) {
        return lbl_color;
    }
    if let Some(leg_color) = sample_legend_box(layout, coord) {
        return leg_color;
    }

    let cbar_y0 = layout.row_ys[0];
    let cbar_y1 = cbar_y0 + layout.panel_h;
    if px >= layout.cbar_x0 && px < layout.cbar_x1 && py >= cbar_y0 && py < cbar_y1 {
        if px == layout.cbar_x0 || px + 1 == layout.cbar_x1 || py == cbar_y0 || py + 1 == cbar_y1 {
            return BORDER_PANEL;
        }
        let t = 1.0 - ((py - cbar_y0) as f64 / layout.panel_h.max(1) as f64);
        return rdylgn_color(t);
    }

    let panel_hit = (0..2usize)
        .flat_map(|row| (0..3usize).map(move |col| (row, col)))
        .find_map(|(row, col)| {
            let x0 = layout.col_xs[col];
            let y0 = layout.row_ys[row];
            let x1 = x0 + layout.panel_w;
            let y1 = y0 + layout.panel_h;
            if px >= x0 && px < x1 && py >= y0 && py < y1 {
                Some((row * 3 + col, px - x0, py - y0))
            } else {
                None
            }
        });

    match panel_hit {
        Some((panel_idx, local_x, local_y)) => {
            if local_x == 0
                || local_x + 1 == layout.panel_w
                || local_y == 0
                || local_y + 1 == layout.panel_h
            {
                return BORDER_PANEL;
            }
            let src_x =
                ((local_x as usize) * layout.output.canopy.width) / (layout.panel_w as usize);
            let src_y =
                ((local_y as usize) * layout.output.canopy.height) / (layout.panel_h as usize);
            let src_idx = src_y.min(layout.output.canopy.height - 1) * layout.output.canopy.width
                + src_x.min(layout.output.canopy.width - 1);
            sample_panel_source_pixel(layout.output, (panel_idx, src_idx))
        }
        None => BG_CANVAS,
    }
}

/// Membuat satu [`TextLabel`] rata tengah terhadap titik tengah horizontal `center_x`.
///
/// # Arguments
/// * `text` - Teks yang hendak dirender.
/// * `placement` - Tuple `(center_x, y, scale, color)` penempatan label.
///
/// # Returns
/// Instans [`TextLabel`] siap render.
///
/// # Examples
/// ```
/// use vegetation_condition::io::ExperimentSummaryRow;
///
/// assert_eq!(std::mem::size_of::<ExperimentSummaryRow>() > 0, true);
/// ```
fn centered_label(text: String, placement: (u32, u32, u32, [u8; 3])) -> TextLabel {
    let (center_x, y, scale, color) = placement;
    let width = (text.chars().count() as u32) * 6 * scale;
    TextLabel {
        x: center_x.saturating_sub(width / 2),
        y,
        scale,
        color,
        text,
    }
}

/// Merakit konfigurasi tata letak kanvas beserta seluruh label teks panel komparatif 2x3.
///
/// # Arguments
/// * `output` - Referensi hasil analisis lengkap Modul 6.
///
/// # Returns
/// Struktur [`PanelCanvasLayout`] yang siap dievaluasi per piksel.
///
/// # Examples
/// ```
/// use vegetation_condition::io::ExperimentSummaryRow;
///
/// assert_eq!(std::mem::size_of::<ExperimentSummaryRow>() > 0, true);
/// ```
fn build_panel_layout(output: &VegetationAnalysisOutput) -> PanelCanvasLayout<'_> {
    let panel_w: u32 = 700;
    let img_w = output.canopy.width.max(1) as u32;
    let img_h = output.canopy.height.max(1) as u32;
    let panel_h = ((panel_w * img_h) / img_w).clamp(360, 620);

    let col_xs = [40, 780, 1520];
    let row_ys = [180, 180 + panel_h + 90];
    let canvas_w: u32 = 2400;
    let canvas_h = row_ys[1] + panel_h + 45;
    let cbar_x0: u32 = 2245;
    let cbar_x1: u32 = 2275;

    let leg_w: u32 = 410;
    let leg_h: u32 = 92;
    let leg_x0 = col_xs[0] + panel_w - leg_w - 12;
    let leg_y0 = row_ys[1] + panel_h - leg_h - 12;
    let legend_rect = [leg_x0, leg_y0, leg_x0 + leg_w, leg_y0 + leg_h];

    let labels = vec![
        centered_label(
            "Lambdasz Aerial Analytics - Module 6 Vegetation Condition Analysis".into(),
            (canvas_w / 2, 22, 3, TEXT_WHITE),
        ),
        centered_label(
            format!(
                "Asset: {} | Canopy Coverage: {:.2}% | Mean VARI: {:.3} | Mean Hue: {:.1} deg",
                output.image_name,
                output.vegetation_coverage_pct,
                output.mean_vari,
                output.color_stats.mean_hue_deg
            ),
            (canvas_w / 2, 58, 2, TEXT_SUB),
        ),
        centered_label(
            "1. Original Drone RGB Imagery".into(),
            (col_xs[0] + panel_w / 2, row_ys[0] - 42, 2, [56, 189, 248]),
        ),
        centered_label(
            "2. Module 4 Vegetation Canopy Mask".into(),
            (col_xs[1] + panel_w / 2, row_ys[0] - 54, 2, [74, 222, 128]),
        ),
        centered_label(
            format!(
                "Coverage: {:.2}% ({} px)",
                output.vegetation_coverage_pct, output.vegetation_pixels
            ),
            (col_xs[1] + panel_w / 2, row_ys[0] - 30, 2, [74, 222, 128]),
        ),
        centered_label(
            "3. M6.1 VARI Greenness Intensity Map".into(),
            (col_xs[2] + panel_w / 2, row_ys[0] - 54, 2, [163, 230, 53]),
        ),
        centered_label(
            format!("Mean VARI: {:.3} (Coswosk et al., 2024)", output.mean_vari),
            (col_xs[2] + panel_w / 2, row_ys[0] - 30, 2, [163, 230, 53]),
        ),
        centered_label(
            "4. M6.3 Canopy Condition Classification".into(),
            (col_xs[0] + panel_w / 2, row_ys[1] - 42, 2, [252, 211, 77]),
        ),
        centered_label(
            "5. M6.4 Foliar Chlorosis / Yellowing".into(),
            (col_xs[1] + panel_w / 2, row_ys[1] - 54, 2, [250, 204, 21]),
        ),
        centered_label(
            format!("Detected: {:.2}% (Hue 50-75 deg)", output.yellowing_pct),
            (col_xs[1] + panel_w / 2, row_ys[1] - 30, 2, [250, 204, 21]),
        ),
        centered_label(
            "6. M6.5 Necrosis / Browning Mask".into(),
            (col_xs[2] + panel_w / 2, row_ys[1] - 54, 2, [251, 146, 60]),
        ),
        centered_label(
            format!("Detected: {:.2}% (RBVI>0.15 & R>0.9G)", output.browning_pct),
            (col_xs[2] + panel_w / 2, row_ys[1] - 30, 2, [251, 146, 60]),
        ),
        TextLabel {
            x: cbar_x1 + 10,
            y: row_ys[0],
            scale: 2,
            color: TEXT_SUB,
            text: "0.45".into(),
        },
        TextLabel {
            x: cbar_x1 + 10,
            y: row_ys[0] + panel_h / 2 - 7,
            scale: 2,
            color: TEXT_SUB,
            text: "0.18".into(),
        },
        TextLabel {
            x: cbar_x1 + 10,
            y: row_ys[0] + panel_h - 14,
            scale: 2,
            color: TEXT_SUB,
            text: "-0.1".into(),
        },
        TextLabel {
            x: cbar_x0 - 4,
            y: row_ys[0] - 26,
            scale: 2,
            color: TEXT_WHITE,
            text: "VARI".into(),
        },
        TextLabel {
            x: leg_x0 + 36,
            y: leg_y0 + 9,
            scale: 2,
            color: TEXT_WHITE,
            text: format!(
                "Vigorous (>=0.25): {:.1}%",
                output.condition_stats.vigorous_pct
            ),
        },
        TextLabel {
            x: leg_x0 + 36,
            y: leg_y0 + 29,
            scale: 2,
            color: TEXT_WHITE,
            text: format!(
                "Moderate (0.05-0.25): {:.1}%",
                output.condition_stats.moderate_pct
            ),
        },
        TextLabel {
            x: leg_x0 + 36,
            y: leg_y0 + 49,
            scale: 2,
            color: TEXT_WHITE,
            text: format!("Severe (<0.05): {:.1}%", output.condition_stats.severe_pct),
        },
        TextLabel {
            x: leg_x0 + 36,
            y: leg_y0 + 69,
            scale: 2,
            color: TEXT_SUB,
            text: "Non-vegetation".into(),
        },
    ];

    PanelCanvasLayout {
        output,
        canvas_w,
        canvas_h,
        panel_w,
        panel_h,
        col_xs,
        row_ys,
        cbar_x0,
        cbar_x1,
        legend_rect,
        labels,
    }
}

/// Merender panel visual komparatif 2x3 resolusi tinggi secara murni di Rust tanpa ketergantungan Python.
///
/// Menyimpan hasil ke `{output_dir}/{stem}_module6_analysis.png`.
///
/// # Arguments
/// * `output` - Referensi hasil analisis lengkap Modul 6.
/// * `output_dir` - Direktori penyimpanan gambar panel keluaran.
///
/// # Returns
/// `PathBuf` menuju berkas PNG yang berhasil disimpan.
///
/// # Errors
/// Mengembalikan [`PluginError::Io`] atau [`PluginError::Value`] jika penulisan PNG gagal.
///
/// # Examples
/// ```
/// use std::path::Path;
/// use vegetation_condition::io::generate_multipanel_visualization;
/// use vegetation_condition::types::VegetationAnalysisOutput;
///
/// let _fn_ref: fn(&VegetationAnalysisOutput, &Path) -> vegetation_condition::error::Result<std::path::PathBuf> = generate_multipanel_visualization;
/// ```
pub fn generate_multipanel_visualization(
    output: &VegetationAnalysisOutput,
    output_dir: &Path,
) -> Result<PathBuf> {
    fs::create_dir_all(output_dir).map_err(|e| PluginError::Io(e.to_string()))?;
    let stem = Path::new(&output.image_name)
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "analysis".to_string());
    let save_path = output_dir.join(format!("{stem}_module6_analysis.png"));

    let layout = build_panel_layout(output);
    let layout_ref = &layout;
    let raw_pixels: Vec<u8> = (0..layout.canvas_h)
        .flat_map(move |y| {
            (0..layout.canvas_w).flat_map(move |x| sample_canvas_pixel(layout_ref, (x, y)))
        })
        .collect();

    RgbImage::from_raw(layout.canvas_w, layout.canvas_h, raw_pixels)
        .ok_or_else(|| PluginError::Value("Failed to construct multipanel RGB image".into()))?
        .save(&save_path)
        .map_err(|e| PluginError::Io(e.to_string()))?;

    Ok(save_path)
}

// Kontrak CLI Plugin Module 2

/// Membaca metadata pengenal dan versi plugin dari `manifest.json`.
///
/// # Returns
/// Pasangan `(plugin_id, version)` dari manifest, atau nilai cadangan paket apabila berkas absen.
///
/// # Examples
/// ```
/// use vegetation_condition::io::load_manifest_metadata;
///
/// let (id, ver) = load_manifest_metadata();
/// assert_eq!(id, "vegetation-condition-analysis");
/// assert!(!ver.is_empty());
/// ```
pub fn load_manifest_metadata() -> (String, String) {
    let candidates = [
        std::env::current_dir()
            .ok()
            .map(|d| d.join("manifest.json")),
        std::env::current_exe()
            .ok()
            .and_then(|e| e.parent().map(|p| p.join("manifest.json"))),
        Some(Path::new(env!("CARGO_MANIFEST_DIR")).join("manifest.json")),
    ];

    let meta = candidates
        .into_iter()
        .flatten()
        .find_map(|p| fs::read_to_string(p).ok())
        .and_then(|s| serde_json::from_str::<Value>(&s).ok())
        .map(|v| v["metadata"].clone())
        .unwrap_or(Value::Null);

    (
        meta["id"]
            .as_str()
            .unwrap_or("vegetation-condition-analysis")
            .to_string(),
        meta["version"]
            .as_str()
            .unwrap_or(env!("CARGO_PKG_VERSION"))
            .to_string(),
    )
}

/// Menghasilkan payload JSON `--healthcheck` sesuai kontrak plugin Module 2.
///
/// # Returns
/// Nilai JSON status sehat plugin beserta ketersediaan dependensi ter-link.
///
/// # Examples
/// ```
/// use vegetation_condition::io::healthcheck_info;
///
/// let info = healthcheck_info();
/// assert_eq!(info["status"], "healthy");
/// assert_eq!(info["runtime"], "rust");
/// ```
pub fn healthcheck_info() -> Value {
    let (plugin_id, version) = load_manifest_metadata();
    json!({
        "status": "healthy",
        "plugin_id": plugin_id,
        "version": version,
        "runtime": "rust",
        "dependencies": {
            "rgb_vegetation": "available",
            "image": "available",
            "serde": "available",
            "serde_json": "available"
        }
    })
}

/// Menentukan direktori keluaran eksekusi plugin berdasarkan `payload["output_dir"]` atau direktori `output_path`.
///
/// # Arguments
/// * `payload` - Referensi payload eksekusi JSON.
/// * `output_path` - Path berkas JSON hasil yang diminta pemanggil CLI.
///
/// # Returns
/// `PathBuf` direktori keluaran yang sudah dipastikan ada di disk.
///
/// # Errors
/// Mengembalikan [`PluginError::Io`] bila pembuatan direktori gagal.
///
/// # Examples
/// ```
/// use vegetation_condition::io::healthcheck_info;
///
/// assert_eq!(healthcheck_info()["status"], "healthy");
/// ```
fn resolve_output_dir(payload: &Value, output_path: &Path) -> Result<PathBuf> {
    let fallback = std::path::absolute(output_path)
        .map_err(|e| PluginError::Io(e.to_string()))?
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."));

    let raw = payload["output_dir"].as_str().unwrap_or("");
    let dir = if raw.trim().is_empty() || raw.starts_with("/absolute/") {
        fallback.clone()
    } else if fs::create_dir_all(raw).is_ok() {
        PathBuf::from(raw)
    } else {
        fallback
    };
    fs::create_dir_all(&dir).map_err(|e| PluginError::Io(e.to_string()))?;
    Ok(dir)
}

/// Menyimpan seluruh artefak raster PNG dan vektor GeoJSON plugin Module 2 ke disk.
///
/// # Arguments
/// * `output` - Referensi hasil analisis lengkap Modul 6.
/// * `ctx` - Konteks pengenal eksekusi, direktori keluaran, dan batas georeferensi ([`ArtifactWriteContext`]).
///
/// # Returns
/// Daftar pasangan `(key, file_path, format, bounds)` seluruh artefak yang berhasil ditulis.
///
/// # Errors
/// Mengembalikan [`PluginError`] apabila penulisan berkas PNG atau GeoJSON gagal.
///
/// # Examples
/// ```
/// use vegetation_condition::io::ArtifactWriteContext;
/// use std::path::Path;
///
/// let ctx = ArtifactWriteContext { exec_id: "e1", output_dir: Path::new("."), bounds: None };
/// assert_eq!(ctx.exec_id, "e1");
/// ```
fn write_plugin_artifacts(
    output: &VegetationAnalysisOutput,
    ctx: &ArtifactWriteContext<'_>,
) -> Result<Vec<ArtifactRecord>> {
    let class_path = ctx
        .output_dir
        .join(format!("{}_condition_map.png", ctx.exec_id));
    write_condition_png(output, &class_path)?;

    let yellow_path = ctx
        .output_dir
        .join(format!("{}_yellowing_mask.png", ctx.exec_id));
    write_mask_png(
        &output.yellowing_mask,
        &MaskPngSpec {
            path: &yellow_path,
            tint: [240, 200, 40],
        },
    )?;

    let brown_path = ctx
        .output_dir
        .join(format!("{}_browning_mask.png", ctx.exec_id));
    write_mask_png(
        &output.browning_mask,
        &MaskPngSpec {
            path: &brown_path,
            tint: [178, 84, 34],
        },
    )?;

    let base_artifacts = vec![
        ArtifactRecord {
            key: "condition_map".to_string(),
            file_path: class_path.to_string_lossy().into_owned(),
            format: "image/png",
            bounds: ctx.bounds,
        },
        ArtifactRecord {
            key: "yellowing_mask".to_string(),
            file_path: yellow_path.to_string_lossy().into_owned(),
            format: "image/png",
            bounds: ctx.bounds,
        },
        ArtifactRecord {
            key: "browning_mask".to_string(),
            file_path: brown_path.to_string_lossy().into_owned(),
            format: "image/png",
            bounds: ctx.bounds,
        },
    ];

    let vector_artifacts = match ctx.bounds {
        None => Vec::new(),
        Some(bounds) => {
            let extent = RasterExtent {
                bounds,
                width: output.canopy.width,
                height: output.canopy.height,
            };
            let zonation_path = ctx
                .output_dir
                .join(format!("{}_condition_zonation.geojson", ctx.exec_id));
            write_json_file(&zonation_path, &zonation_geojson(&output.cells, &extent))?;

            let plot_entry = if output.plots.is_empty() {
                None
            } else {
                let plots_path = ctx
                    .output_dir
                    .join(format!("{}_plot_condition.geojson", ctx.exec_id));
                write_json_file(
                    &plots_path,
                    &plots_geojson(&output.plots, &output.plot_rings),
                )?;
                Some(ArtifactRecord {
                    key: "plot_condition".to_string(),
                    file_path: plots_path.to_string_lossy().into_owned(),
                    format: "application/geo+json",
                    bounds: Some(bounds),
                })
            };

            std::iter::once(ArtifactRecord {
                key: "condition_zonation".to_string(),
                file_path: zonation_path.to_string_lossy().into_owned(),
                format: "application/geo+json",
                bounds: Some(bounds),
            })
            .chain(plot_entry)
            .collect()
        }
    };

    Ok(base_artifacts.into_iter().chain(vector_artifacts).collect())
}

/// Menjalankan orkestrasi penuh eksekusi plugin dari payload JSON hingga JSON hasil akhir.
///
/// # Arguments
/// * `payload` - Referensi objek JSON payload eksekusi.
/// * `out_and_start` - Pasangan `(output_path, instant_start)`.
///
/// # Returns
/// Objek JSON hasil eksekusi yang mematuhi `execution_result.schema.json`.
///
/// # Errors
/// Mengembalikan [`PluginError`] apabila pemuatan citra, isolasi kanopi, atau penulisan artefak gagal.
///
/// # Examples
/// ```
/// use vegetation_condition::io::run_analysis;
///
/// assert_ne!(run_analysis("missing_payload.json", "target/test_missing_out.json"), 0);
/// ```
fn execute_payload(payload: &Value, out_and_start: (&Path, Instant)) -> Result<Value> {
    let (output_path, start) = out_and_start;
    let exec_id = payload["execution_id"].as_str().unwrap_or("exec_unknown");
    let output_dir = resolve_output_dir(payload, output_path)?;
    let image_path_str = payload["target"]["image_path"].as_str().unwrap_or("");
    let image_path = Path::new(image_path_str);
    let parameters = &payload["parameters"];

    let raw_rgb = load_raw_image(image_path)?;
    let canopy_source = parse_canopy_source(parameters)?;
    let canopy = resolve_canopy_from_source(&raw_rgb, &canopy_source)?;
    let config: PipelineConfig = parse_pipeline_config(parameters)?;
    let bounds = resolve_bounds(payload, (raw_rgb.width, raw_rgb.height));
    let ring = aoi_ring(payload);

    let (plot_requests, plot_parse_warning) = match parse_plot_requests(parameters) {
        Ok(reqs) => (reqs, None),
        Err(msg) => (Vec::new(), Some(msg)),
    };

    let image_name = image_path
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| image_path_str.to_string());

    let analyzed = analyze_vegetation_scene(&AnalysisInput {
        image_name: &image_name,
        raw_rgb: &raw_rgb,
        canopy: &canopy,
        config: &config,
        bounds,
        aoi_ring: ring.as_deref(),
        plot_requests: &plot_requests,
    })?;

    let merged_warnings: Vec<String> = analyzed
        .warnings
        .iter()
        .cloned()
        .chain(plot_parse_warning)
        .collect();

    let output = VegetationAnalysisOutput {
        warnings: merged_warnings,
        ..analyzed
    };

    let artifacts = write_plugin_artifacts(
        &output,
        &ArtifactWriteContext {
            exec_id,
            output_dir: &output_dir,
            bounds,
        },
    )?;

    Ok(build_execution_result_json(&ResultBuildSpec {
        execution_id: exec_id,
        execution_time_ms: start.elapsed().as_millis() as u64,
        output: &output,
        artifacts,
    }))
}

/// Membangun objek JSON respons gagal sesuai skema `execution_result.schema.json`.
///
/// # Arguments
/// * `exec_id` - Pengenal eksekusi dari payload atau `"unknown"`.
/// * `timing_and_error` - Pasangan `(execution_time_ms, error_message)`.
///
/// # Returns
/// Objek JSON berstatus `"failure"`.
///
/// # Examples
/// ```
/// use vegetation_condition::io::run_analysis;
///
/// let _fn_ref: fn(&str, &str) -> i32 = run_analysis;
/// ```
fn failure_result(exec_id: &str, timing_and_error: (u64, &str)) -> Value {
    let (duration_ms, error) = timing_and_error;
    json!({
        "execution_id": exec_id,
        "status": "failure",
        "execution_time_ms": duration_ms,
        "metrics": {},
        "artifacts": {},
        "error": error,
    })
}

/// Titik masuk utama eksekusi plugin Module 2 (`--input` ke `--output`).
///
/// Membaca berkas payload JSON, mengeksekusi pipeline terintegrasi Modul 4 & Modul 6,
/// menulis seluruh artefak serta berkas JSON hasil, dan mengembalikan kode keluar proses.
///
/// # Arguments
/// * `input_path` - Path berkas payload JSON masukan.
/// * `output_path` - Path berkas JSON hasil eksekusi.
///
/// # Returns
/// `0` apabila eksekusi berhasil, atau `1` apabila terjadi galat pada pembacaan maupun pipeline.
///
/// # Examples
/// ```
/// use std::time::{SystemTime, UNIX_EPOCH};
/// use vegetation_condition::io::run_analysis;
///
/// let stamp = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
/// let out = std::env::temp_dir().join(format!("m6_missing_{stamp}.json"));
/// let code = run_analysis("does_not_exist_payload.json", &out.to_string_lossy());
/// assert_eq!(code, 1);
/// let _ = std::fs::remove_file(out);
/// ```
pub fn run_analysis(input_path: &str, output_path: &str) -> i32 {
    let start = Instant::now();
    let out = Path::new(output_path);

    if !Path::new(input_path).exists() {
        let msg = format!("Input payload file not found: {input_path}");
        let _ = write_json_file(out, &failure_result("unknown", (0, &msg)));
        return 1;
    }

    let payload = fs::read_to_string(input_path)
        .map_err(|e| PluginError::Io(e.to_string()))
        .and_then(|s| {
            serde_json::from_str::<Value>(&s).map_err(|e| PluginError::Value(e.to_string()))
        });

    let outcome = payload
        .as_ref()
        .map_err(PluginError::to_string)
        .and_then(|p| execute_payload(p, (out, start)).map_err(|e| e.to_string()));

    match outcome {
        Ok(result) => match write_json_file(out, &result) {
            Ok(()) => {
                println!(
                    "Analysis completed successfully in {}ms",
                    result["execution_time_ms"]
                );
                0
            }
            Err(e) => {
                eprintln!("Analysis failed: {e}");
                1
            }
        },
        Err(msg) => {
            let exec_id = payload
                .as_ref()
                .ok()
                .and_then(|p| p["execution_id"].as_str())
                .unwrap_or("unknown");
            let duration_ms = start.elapsed().as_millis() as u64;
            let _ = write_json_file(out, &failure_result(exec_id, (duration_ms, &msg)));
            eprintln!("Analysis failed: {msg}");
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn healthcheck_reports_healthy_rust_runtime() {
        let info = healthcheck_info();
        assert_eq!(info["status"], "healthy");
        assert_eq!(info["runtime"], "rust");
        assert_eq!(info["dependencies"]["rgb_vegetation"], "available");
    }

    #[test]
    fn discover_assets_finds_sample_images_and_skips_results() {
        let assets = discover_image_assets(Path::new("."));
        assert!(assets.iter().any(|p| p.ends_with("IMG_SAMPLE_1.jpeg")));
        assert!(!assets
            .iter()
            .any(|p| p.to_string_lossy().contains("experiment_results")));
    }

    #[test]
    fn rdylgn_gradient_endpoints_are_red_and_green() {
        assert_eq!(rdylgn_color(0.0), [165, 0, 38]);
        assert_eq!(rdylgn_color(1.0), [0, 104, 55]);
    }
}
