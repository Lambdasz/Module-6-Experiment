//! Struktur data *immutable*, objek konteks parameter (*fixed-arity wrapper*), dan akumulator *fold* murni.
//!
//! Seluruh tipe di dalam modul ini bersifat *immutable* secara desain guna mematuhi
//! paradigma pemrograman fungsional murni serta menjaga setiap fungsi tetap memiliki
//! tingkat aritas parameter $\le 2$ tanpa mutasi keadaan internal.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::constants::{
    DEFAULT_BROWNING_MIN_RBVI, DEFAULT_BROWNING_R_G_RATIO, DEFAULT_EXG_THRESHOLD,
    DEFAULT_GRID_SIZE, DEFAULT_MAX_BRIGHTNESS, DEFAULT_MIN_BRIGHTNESS, DEFAULT_MODULE4_METHOD,
    DEFAULT_MODULE4_THRESHOLD, DEFAULT_VARI_MODERATE, DEFAULT_VARI_VIGOROUS,
    DEFAULT_YELLOWING_HUE_MAX, DEFAULT_YELLOWING_HUE_MIN, DEFAULT_YELLOWING_SAT_MIN,
};

/// Representasi citra RGB ternormalisasi dalam rentang `[0.0, 1.0]` berurutan *row-major*.
///
/// # Examples
/// ```
/// use vegetation_condition::types::NormalizedRgb;
///
/// let img = NormalizedRgb {
///     width: 2,
///     height: 1,
///     pixels: vec![[0.2, 0.6, 0.1], [0.5, 0.5, 0.5]],
/// };
/// assert_eq!(img.len(), 2);
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct NormalizedRgb {
    /// Lebar citra dalam piksel.
    pub width: usize,
    /// Tinggi citra dalam piksel.
    pub height: usize,
    /// Daftar piksel `[r, g, b]` ternormalisasi `[0.0, 1.0]`.
    pub pixels: Vec<[f64; 3]>,
}

impl NormalizedRgb {
    /// Mengembalikan jumlah total piksel pada citra (`width * height`).
    ///
    /// # Arguments
    /// * `self` - Referensi objek [`NormalizedRgb`].
    ///
    /// # Returns
    /// Total elemen piksel `usize`.
    ///
    /// # Examples
    /// ```
    /// use vegetation_condition::types::NormalizedRgb;
    ///
    /// let img = NormalizedRgb { width: 2, height: 2, pixels: vec![[0.0; 3]; 4] };
    /// assert_eq!(img.len(), 4);
    /// ```
    pub fn len(&self) -> usize {
        self.pixels.len()
    }

    /// Memeriksa apakah citra tidak memiliki piksel.
    ///
    /// # Arguments
    /// * `self` - Referensi objek [`NormalizedRgb`].
    ///
    /// # Returns
    /// `true` apabila jumlah piksel bernilai nol.
    ///
    /// # Examples
    /// ```
    /// use vegetation_condition::types::NormalizedRgb;
    ///
    /// let empty = NormalizedRgb { width: 0, height: 0, pixels: vec![] };
    /// assert!(empty.is_empty());
    /// ```
    pub fn is_empty(&self) -> bool {
        self.pixels.is_empty()
    }
}

/// Komponen ruang warna HSL (*Hue, Saturation, Lightness*) bagi satu piksel.
///
/// # Examples
/// ```
/// use vegetation_condition::types::HslPixel;
///
/// let hsl = HslPixel { hue_deg: 120.0, saturation: 0.75, lightness: 0.5 };
/// assert_eq!(hsl.hue_deg, 120.0);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct HslPixel {
    /// Sudut rona warna (*Hue*) dalam derajat `[0.0, 360.0)`.
    pub hue_deg: f64,
    /// Saturasi kromatik dalam rentang `[0.0, 1.0]`.
    pub saturation: f64,
    /// Luminansi (*Lightness*) dalam rentang `[0.0, 1.0]`.
    pub lightness: f64,
}

/// Masker biner kanopi vegetasi (`0` = latar belakang non-vegetasi, `1` = kanopi aktif).
///
/// # Examples
/// ```
/// use vegetation_condition::types::BinaryMask;
///
/// let mask = BinaryMask { width: 2, height: 1, data: vec![1, 0] };
/// assert_eq!(mask.count_active(), 1);
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BinaryMask {
    /// Lebar mask dalam piksel.
    pub width: usize,
    /// Tinggi mask dalam piksel.
    pub height: usize,
    /// Larik nilai biner per piksel (`0` atau `1`).
    pub data: Vec<u8>,
}

impl BinaryMask {
    /// Menghitung total piksel kanopi aktif (`data[i] != 0`) secara fungsional murni.
    ///
    /// # Arguments
    /// * `self` - Referensi [`BinaryMask`].
    ///
    /// # Returns
    /// Jumlah piksel bernilai aktif (`usize`).
    ///
    /// # Examples
    /// ```
    /// use vegetation_condition::types::BinaryMask;
    ///
    /// let mask = BinaryMask { width: 3, height: 1, data: vec![1, 0, 1] };
    /// assert_eq!(mask.count_active(), 2);
    /// ```
    pub fn count_active(&self) -> usize {
        self.data.iter().filter(|&&v| v != 0).count()
    }

    /// Mengembalikan jumlah total piksel pada grid mask.
    ///
    /// # Arguments
    /// * `self` - Referensi [`BinaryMask`].
    ///
    /// # Returns
    /// Panjang larik `data`.
    ///
    /// # Examples
    /// ```
    /// use vegetation_condition::types::BinaryMask;
    ///
    /// let mask = BinaryMask { width: 2, height: 2, data: vec![0; 4] };
    /// assert_eq!(mask.len(), 4);
    /// ```
    pub fn len(&self) -> usize {
        self.data.len()
    }

    /// Memeriksa apakah grid mask kosong.
    ///
    /// # Arguments
    /// * `self` - Referensi [`BinaryMask`].
    ///
    /// # Returns
    /// `true` apabila panjang data sama dengan nol.
    ///
    /// # Examples
    /// ```
    /// use vegetation_condition::types::BinaryMask;
    ///
    /// let mask = BinaryMask { width: 0, height: 0, data: vec![] };
    /// assert!(mask.is_empty());
    /// ```
    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }
}

/// Kelas kondisi fisiologis kanopi vegetasi tiga tingkat pada Submodul M6.3.
///
/// # Examples
/// ```
/// use vegetation_condition::types::ConditionClass;
///
/// assert_eq!(ConditionClass::Vigorous.code(), 3);
/// assert_eq!(ConditionClass::ModerateStress.as_str(), "moderate_stress");
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum ConditionClass {
    /// Piksel latar belakang di luar kanopi vegetasi (`0`).
    NonVegetation = 0,
    /// Stres fisiologis berat / dehidrasi / kanopi jarang (`1`, $\text{VARI} < \theta_{\text{moderate}}$).
    SevereStress = 1,
    /// Stres moderat / awal penuaan (*senescence*) (`2`, $\theta_{\text{moderate}} \le \text{VARI} < \theta_{\text{vigorous}}$).
    ModerateStress = 2,
    /// Kanopi sehat dan aktivitas fotosintesis tinggi (`3`, $\text{VARI} \ge \theta_{\text{vigorous}}$).
    Vigorous = 3,
}

impl ConditionClass {
    /// Mengembalikan kode numerik diskrit (`0..=3`) yang sesuai dengan peta klasifikasi.
    ///
    /// # Arguments
    /// * `self` - Nilai [`ConditionClass`].
    ///
    /// # Returns
    /// Kode `u8` (`0` = NonVegetation, `1` = SevereStress, `2` = ModerateStress, `3` = Vigorous).
    ///
    /// # Examples
    /// ```
    /// use vegetation_condition::types::ConditionClass;
    ///
    /// assert_eq!(ConditionClass::SevereStress.code(), 1);
    /// ```
    pub const fn code(self) -> u8 {
        self as u8
    }

    /// Mengembalikan representasi label string standar sesuai kontrak JSON `outputs.json`.
    ///
    /// # Arguments
    /// * `self` - Nilai [`ConditionClass`].
    ///
    /// # Returns
    /// Irisan string statis nama kelas.
    ///
    /// # Examples
    /// ```
    /// use vegetation_condition::types::ConditionClass;
    ///
    /// assert_eq!(ConditionClass::Vigorous.as_str(), "vigorous");
    /// ```
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::NonVegetation => "none",
            Self::SevereStress => "severe_stress",
            Self::ModerateStress => "moderate_stress",
            Self::Vigorous => "vigorous",
        }
    }

    /// Mengonversi kode numerik `u8` menjadi varian [`ConditionClass`].
    ///
    /// # Arguments
    /// * `code` - Nilai kelas diskrit (`0`, `1`, `2`, atau `3`).
    ///
    /// # Returns
    /// Varian [`ConditionClass`] yang sesuai.
    ///
    /// # Examples
    /// ```
    /// use vegetation_condition::types::ConditionClass;
    ///
    /// assert_eq!(ConditionClass::from_code(2), ConditionClass::ModerateStress);
    /// ```
    pub const fn from_code(code: u8) -> Self {
        match code {
            3 => Self::Vigorous,
            2 => Self::ModerateStress,
            1 => Self::SevereStress,
            _ => Self::NonVegetation,
        }
    }
}

/// Konfigurasi filter spektral isolasi kanopi otomatis (`AutoChromatic`).
///
/// # Examples
/// ```
/// use vegetation_condition::types::CanopyFilterConfig;
///
/// let cfg = CanopyFilterConfig::canonical();
/// assert!((cfg.exg_threshold - 0.04).abs() < 1e-12);
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CanopyFilterConfig {
    /// Ambang batas minimum indeks *Excess Green* kromatik (`2g - r - b`).
    pub exg_threshold: f64,
    /// Ambang batas minimum kecerahan rata-rata `(R + G + B) / 3`.
    pub min_brightness: f64,
    /// Ambang batas maksimum kecerahan rata-rata `(R + G + B) / 3`.
    pub max_brightness: f64,
}

impl CanopyFilterConfig {
    /// Mengembalikan konfigurasi ambang batas ilmiah baku Peticilă et al. (2025).
    ///
    /// # Returns
    /// Instans [`CanopyFilterConfig`] dengan nilai baku (`exg=0.04`, `min=0.08`, `max=0.95`).
    ///
    /// # Examples
    /// ```
    /// use vegetation_condition::types::CanopyFilterConfig;
    ///
    /// let cfg = CanopyFilterConfig::canonical();
    /// assert!(cfg.min_brightness < cfg.max_brightness);
    /// ```
    pub const fn canonical() -> Self {
        Self {
            exg_threshold: DEFAULT_EXG_THRESHOLD,
            min_brightness: DEFAULT_MIN_BRIGHTNESS,
            max_brightness: DEFAULT_MAX_BRIGHTNESS,
        }
    }
}

/// Pilihan sumber masker kanopi vegetasi yang terintegrasi dengan Modul 4 (`rgb_vegetation`).
///
/// # Examples
/// ```
/// use vegetation_condition::types::{CanopyFilterConfig, CanopyMaskSource};
///
/// let mode = CanopyMaskSource::AutoChromatic(CanopyFilterConfig::canonical());
/// matches!(mode, CanopyMaskSource::AutoChromatic(_));
/// ```
#[derive(Debug, Clone, PartialEq)]
pub enum CanopyMaskSource {
    /// Memanggil langsung `rgb_vegetation::calculate_vegetation_index` lalu `rgb_vegetation::apply_threshold`.
    Module4Index {
        /// Nama metode indeks spektral Modul 4 (`"ExG"`, `"ExR"`, atau `"VARI"`).
        method: String,
        /// Ambang batas biner dalam rentang `[0.0, 1.0]`.
        threshold: f64,
    },
    /// Isolasi kanopi kromatik otomatis berbasis ExG + dominansi hijau + rentang luminansi.
    AutoChromatic(CanopyFilterConfig),
    /// Membaca berkas PNG masker biner eksternal hasil eksekusi plugin Modul 4.
    MaskFile(PathBuf),
}

impl CanopyMaskSource {
    /// Membuat konfigurasi sumber masker baku berbasis mesin indeks Modul 4 (`ExG > 0.10`).
    ///
    /// # Returns
    /// Varian [`CanopyMaskSource::Module4Index`] baku.
    ///
    /// # Examples
    /// ```
    /// use vegetation_condition::types::CanopyMaskSource;
    ///
    /// let src = CanopyMaskSource::module4_default();
    /// assert!(matches!(src, CanopyMaskSource::Module4Index { .. }));
    /// ```
    pub fn module4_default() -> Self {
        Self::Module4Index {
            method: DEFAULT_MODULE4_METHOD.to_string(),
            threshold: DEFAULT_MODULE4_THRESHOLD,
        }
    }
}

/// Pasangan ambang batas indeks VARI pada klasifikasi kondisi tiga tingkat M6.3.
///
/// # Examples
/// ```
/// use vegetation_condition::types::ConditionThresholds;
///
/// let th = ConditionThresholds::canonical();
/// assert!(th.vigorous > th.moderate);
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ConditionThresholds {
    /// Ambang batas minimum VARI bagi kelas *Vigorous* (baku `0.25`).
    pub vigorous: f64,
    /// Ambang batas minimum VARI bagi kelas *Moderate Stress* (baku `0.05`).
    pub moderate: f64,
}

impl ConditionThresholds {
    /// Mengembalikan pasangan ambang batas ilmiah baku Coswosk et al. (2024).
    ///
    /// # Returns
    /// Instans [`ConditionThresholds`] (`vigorous = 0.25`, `moderate = 0.05`).
    ///
    /// # Examples
    /// ```
    /// use vegetation_condition::types::ConditionThresholds;
    ///
    /// let th = ConditionThresholds::canonical();
    /// assert_eq!(th.vigorous, 0.25);
    /// ```
    pub const fn canonical() -> Self {
        Self {
            vigorous: DEFAULT_VARI_VIGOROUS,
            moderate: DEFAULT_VARI_MODERATE,
        }
    }
}

/// Konfigurasi filter spektral HSL pada deteksi klorosis/penguningan M6.4.
///
/// # Examples
/// ```
/// use vegetation_condition::types::YellowingFilter;
///
/// let filter = YellowingFilter::canonical();
/// assert_eq!(filter.hue_min, 50.0);
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct YellowingFilter {
    /// Batas bawah sudut *Hue* dalam derajat (baku `50.0`).
    pub hue_min: f64,
    /// Batas atas sudut *Hue* dalam derajat (baku `75.0`).
    pub hue_max: f64,
    /// Batas minimum saturasi kromatik HSL (baku `0.20`).
    pub sat_min: f64,
}

impl YellowingFilter {
    /// Mengembalikan konfigurasi deteksi klorosis baku Coswosk et al. (2024).
    ///
    /// # Returns
    /// Instans [`YellowingFilter`] baku.
    ///
    /// # Examples
    /// ```
    /// use vegetation_condition::types::YellowingFilter;
    ///
    /// let f = YellowingFilter::canonical();
    /// assert!(f.hue_min <= f.hue_max);
    /// ```
    pub const fn canonical() -> Self {
        Self {
            hue_min: DEFAULT_YELLOWING_HUE_MIN,
            hue_max: DEFAULT_YELLOWING_HUE_MAX,
            sat_min: DEFAULT_YELLOWING_SAT_MIN,
        }
    }
}

/// Konfigurasi kriteria spektral RBVI dan rasio merah/hijau pada deteksi nekrosis M6.5.
///
/// # Examples
/// ```
/// use vegetation_condition::types::BrowningFilter;
///
/// let filter = BrowningFilter::canonical();
/// assert_eq!(filter.min_rbvi, 0.15);
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BrowningFilter {
    /// Ambang batas minimum indeks RBVI (baku `0.15`).
    pub min_rbvi: f64,
    /// Rasio minimum kanal Merah terhadap Hijau (`R > ratio * G`, baku `0.90`).
    pub r_g_ratio: f64,
}

impl BrowningFilter {
    /// Mengembalikan konfigurasi deteksi nekrosis baku Matyukira & Mhangara (2025).
    ///
    /// # Returns
    /// Instans [`BrowningFilter`] baku.
    ///
    /// # Examples
    /// ```
    /// use vegetation_condition::types::BrowningFilter;
    ///
    /// let f = BrowningFilter::canonical();
    /// assert_eq!(f.r_g_ratio, 0.90);
    /// ```
    pub const fn canonical() -> Self {
        Self {
            min_rbvi: DEFAULT_BROWNING_MIN_RBVI,
            r_g_ratio: DEFAULT_BROWNING_R_G_RATIO,
        }
    }
}

/// Statistik fotometrik RGB dan kromatik HSL pada area kanopi vegetasi aktif (M6.2).
///
/// # Examples
/// ```
/// use vegetation_condition::types::ColorStats;
///
/// let zeros = ColorStats::zeros();
/// assert_eq!(zeros.mean_hue_deg, 0.0);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ColorStats {
    /// Rata-rata kanal Merah ternormalisasi `[0.0, 1.0]`.
    pub mean_r: f64,
    /// Rata-rata kanal Hijau ternormalisasi `[0.0, 1.0]`.
    pub mean_g: f64,
    /// Rata-rata kanal Biru ternormalisasi `[0.0, 1.0]`.
    pub mean_b: f64,
    /// Simpangan baku populasi kanal Merah.
    pub std_r: f64,
    /// Simpangan baku populasi kanal Hijau.
    pub std_g: f64,
    /// Simpangan baku populasi kanal Biru.
    pub std_b: f64,
    /// Rata-rata sudut *Hue* HSL dalam derajat `[0.0, 360.0)`.
    pub mean_hue_deg: f64,
    /// Rata-rata saturasi HSL dalam rentang `[0.0, 1.0]`.
    pub mean_saturation: f64,
}

impl ColorStats {
    /// Mengembalikan instans [`ColorStats`] bernilai nol ketika kanopi kosong.
    ///
    /// # Returns
    /// Seluruh metrik warna bernilai `0.0`.
    ///
    /// # Examples
    /// ```
    /// use vegetation_condition::types::ColorStats;
    ///
    /// assert_eq!(ColorStats::zeros().mean_g, 0.0);
    /// ```
    pub const fn zeros() -> Self {
        Self {
            mean_r: 0.0,
            mean_g: 0.0,
            mean_b: 0.0,
            std_r: 0.0,
            std_g: 0.0,
            std_b: 0.0,
            mean_hue_deg: 0.0,
            mean_saturation: 0.0,
        }
    }
}

/// Ringkasan jumlah piksel dan persentase tiga kelas kondisi kanopi (M6.3).
///
/// # Examples
/// ```
/// use vegetation_condition::types::ConditionStats;
///
/// let empty = ConditionStats::empty();
/// assert_eq!(empty.total_vegetation_pixels, 0);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ConditionStats {
    /// Total piksel kanopi aktif yang dievaluasi.
    pub total_vegetation_pixels: usize,
    /// Jumlah piksel berstatus *Vigorous*.
    pub vigorous_pixels: usize,
    /// Jumlah piksel berstatus *Moderate Stress*.
    pub moderate_pixels: usize,
    /// Jumlah piksel berstatus *Severe Stress*.
    pub severe_pixels: usize,
    /// Persentase piksel *Vigorous* terhadap total kanopi (`0.0..=100.0`).
    pub vigorous_pct: f64,
    /// Persentase piksel *Moderate Stress* terhadap total kanopi (`0.0..=100.0`).
    pub moderate_pct: f64,
    /// Persentase piksel *Severe Stress* terhadap total kanopi (`0.0..=100.0`).
    pub severe_pct: f64,
}

impl ConditionStats {
    /// Mengembalikan ringkasan statistik kosong saat tidak ada piksel kanopi.
    ///
    /// # Returns
    /// Instans [`ConditionStats`] bernilai nol.
    ///
    /// # Examples
    /// ```
    /// use vegetation_condition::types::ConditionStats;
    ///
    /// assert_eq!(ConditionStats::empty().vigorous_pct, 0.0);
    /// ```
    pub const fn empty() -> Self {
        Self {
            total_vegetation_pixels: 0,
            vigorous_pixels: 0,
            moderate_pixels: 0,
            severe_pixels: 0,
            vigorous_pct: 0.0,
            moderate_pct: 0.0,
            severe_pct: 0.0,
        }
    }
}

/// Pembungkus konteks *immutable* pasangan citra RGB ternormalisasi dan masker kanopi (`arity <= 2`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CanopyView<'a> {
    /// Referensi citra RGB ternormalisasi `[0.0, 1.0]`.
    pub rgb: &'a NormalizedRgb,
    /// Referensi masker kanopi biner (`0` / `1`).
    pub canopy: &'a BinaryMask,
}

/// Pembungkus konteks *immutable* grid VARI dan masker kanopi (`arity <= 2`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VariCanopyView<'a> {
    /// Irisan larik nilai VARI kontinu `[-1.0, 1.0]`.
    pub vari_grid: &'a [f64],
    /// Referensi masker kanopi biner (`0` / `1`).
    pub canopy: &'a BinaryMask,
}

/// Pembungkus konteks *immutable* gabungan masker kanopi, grid VARI, dan kelas kondisi diskrit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CanopyContext<'a> {
    /// Referensi masker kanopi biner.
    pub canopy: &'a BinaryMask,
    /// Irisan nilai VARI per piksel.
    pub vari_grid: &'a [f64],
    /// Irisan kode kelas kondisi per piksel (`0..=3`).
    pub classes: &'a [u8],
}

/// Spesifikasi ukuran dimensi grid zonasi spasial (`grid_size x grid_size`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GridSpec {
    /// Lebar citra sumber dalam piksel.
    pub width: usize,
    /// Tinggi citra sumber dalam piksel.
    pub height: usize,
    /// Jumlah pembagian grid pada masing-masing sumbu.
    pub grid_size: usize,
}

/// Koordinat baris dan kolom satu sel zonasi spasial.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GridCoord {
    /// Indeks baris sel (`0..grid_size`).
    pub row: usize,
    /// Indeks kolom sel (`0..grid_size`).
    pub col: usize,
}

/// Hasil agregasi kondisi kanopi dalam satu sel grid zonasi (M6.6).
///
/// # Examples
/// ```
/// use vegetation_condition::types::GridCell;
///
/// let cell = GridCell {
///     row: 0, col: 0, x0: 0, y0: 0, x1: 10, y1: 10,
///     canopy_pixels: 40, total_pixels: 100, vigorous: 25, moderate: 10, severe: 5,
/// };
/// assert_eq!(cell.canopy_pixels, 40);
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GridCell {
    /// Indeks baris sel pada grid.
    pub row: usize,
    /// Indeks kolom sel pada grid.
    pub col: usize,
    /// Batas koordinat piksel horizontal awal (inklusif).
    pub x0: usize,
    /// Batas koordinat piksel vertikal awal (inklusif).
    pub y0: usize,
    /// Batas koordinat piksel horizontal akhir (eksklusif).
    pub x1: usize,
    /// Batas koordinat piksel vertikal akhir (eksklusif).
    pub y1: usize,
    /// Jumlah piksel kanopi aktif di dalam sel.
    pub canopy_pixels: usize,
    /// Total seluruh piksel di dalam sel.
    pub total_pixels: usize,
    /// Jumlah piksel kanopi berkelas *Vigorous*.
    pub vigorous: usize,
    /// Jumlah piksel kanopi berkelas *Moderate Stress*.
    pub moderate: usize,
    /// Jumlah piksel kanopi berkelas *Severe Stress*.
    pub severe: usize,
}

/// Titik koordinat geografis WGS84 (`lon`, `lat`) dalam derajat desimal.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GeoPoint {
    /// Bujur (*longitude*) dalam derajat desimal.
    pub lon: f64,
    /// Lintang (*latitude*) dalam derajat desimal.
    pub lat: f64,
}

/// Kotak batas georeferensi `[min_lon, min_lat, max_lon, max_lat]` pada sistem koordinat WGS84.
///
/// # Examples
/// ```
/// use vegetation_condition::types::GeoBounds;
///
/// let b = GeoBounds([115.0, 29.0, 116.0, 30.0]);
/// assert_eq!(b.as_array()[0], 115.0);
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GeoBounds(pub [f64; 4]);

impl GeoBounds {
    /// Mengembalikan array koordinat batas `[min_lon, min_lat, max_lon, max_lat]`.
    ///
    /// # Arguments
    /// * `self` - Nilai [`GeoBounds`].
    ///
    /// # Returns
    /// Array `[f64; 4]`.
    ///
    /// # Examples
    /// ```
    /// use vegetation_condition::types::GeoBounds;
    ///
    /// let b = GeoBounds([0.0, 1.0, 2.0, 3.0]);
    /// assert_eq!(b.as_array(), [0.0, 1.0, 2.0, 3.0]);
    /// ```
    pub const fn as_array(self) -> [f64; 4] {
        self.0
    }
}

/// Konteks spasial gabungan antara batas geografis dan dimensi raster citra.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RasterExtent {
    /// Batas geografis citra `[min_lon, min_lat, max_lon, max_lat]`.
    pub bounds: GeoBounds,
    /// Lebar citra dalam piksel.
    pub width: usize,
    /// Tinggi citra dalam piksel.
    pub height: usize,
}

/// Permintaan evaluasi satu plot poligon dari parameter `plots`.
#[derive(Debug, Clone, PartialEq)]
pub struct PlotRequest {
    /// Pengenal unik plot (misalnya `"A"` atau `"plot_1"`).
    pub plot_id: String,
    /// Daftar titik simpul poligon `(lon, lat)` dalam WGS84.
    pub ring: Vec<(f64, f64)>,
}

/// Pembungkus konteks kueri evaluasi satu plot terhadap mask selektor pikselnya.
#[derive(Debug, Clone, Copy)]
pub struct PlotQuery<'a> {
    /// Pengenal unik plot.
    pub plot_id: &'a str,
    /// Larik boolean selektor piksel sepanjang `width * height`.
    pub keep: &'a [bool],
}

/// Ringkasan kondisi vegetasi pada satu plot poligon (Submodul M6.7).
#[derive(Debug, Clone, PartialEq)]
pub struct PlotResult {
    /// Pengenal unik plot.
    pub plot_id: String,
    /// Jumlah piksel kanopi aktif di dalam plot.
    pub canopy_pixels: usize,
    /// Total piksel yang tercakup di dalam poligon plot.
    pub total_pixels: usize,
    /// Rata-rata nilai VARI kanopi di dalam plot.
    pub mean_vari: f64,
    /// Persentase kanopi berstatus *Vigorous* di dalam plot.
    pub vigorous_pct: f64,
    /// Persentase kanopi berstatus *Moderate Stress* di dalam plot.
    pub moderate_pct: f64,
    /// Persentase kanopi berstatus *Severe Stress* di dalam plot.
    pub severe_pct: f64,
    /// Label kondisi dominan di dalam plot.
    pub dominant_condition: String,
}

/// Metrik pengayaan kanal hijau yang dihitung langsung oleh mesin Modul 4 (`rgb_vegetation`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Module4Metrics {
    /// Jumlah mentah piksel hijau dari `rgb_vegetation::count_green_pixels`.
    pub green_coverage_px: usize,
    /// Nilai rata-rata kanal hijau mentah `[0.0, 255.0]` dari `rgb_vegetation::analyze_green_pixels`.
    pub mean_green: f64,
    /// Simpangan baku populasi kanal hijau mentah dari `rgb_vegetation::analyze_green_pixels`.
    pub std_green: f64,
    /// Nilai maksimum kanal hijau mentah dari `rgb_vegetation::analyze_green_pixels`.
    pub max_green: f64,
}

/// Bundel seluruh konfigurasi hiperparameter pipeline analitik Modul 6 (`arity <= 2`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PipelineConfig {
    /// Ambang batas klasifikasi kondisi tiga tingkat M6.3.
    pub thresholds: ConditionThresholds,
    /// Ambang batas deteksi klorosis M6.4.
    pub yellowing: YellowingFilter,
    /// Ambang batas deteksi nekrosis M6.5.
    pub browning: BrowningFilter,
    /// Dimensi pembagian sel zonasi grid M6.6 (`grid_size x grid_size`).
    pub grid_size: usize,
}

impl PipelineConfig {
    /// Mengembalikan konfigurasi pipeline dengan seluruh parameter ilmiah baku Modul 6.
    ///
    /// # Returns
    /// Instans [`PipelineConfig`] baku.
    ///
    /// # Examples
    /// ```
    /// use vegetation_condition::types::PipelineConfig;
    ///
    /// let cfg = PipelineConfig::canonical();
    /// assert_eq!(cfg.grid_size, 4);
    /// ```
    pub const fn canonical() -> Self {
        Self {
            thresholds: ConditionThresholds::canonical(),
            yellowing: YellowingFilter::canonical(),
            browning: BrowningFilter::canonical(),
            grid_size: DEFAULT_GRID_SIZE,
        }
    }
}

/// Pembungkus konteks masukan murni menuju orkestrator [`crate::pipeline::analyze_vegetation_scene`].
#[derive(Debug, Clone, Copy)]
pub struct AnalysisInput<'a> {
    /// Nama citra yang dianalisis.
    pub image_name: &'a str,
    /// Referensi citra RGB mentah Modul 4 (`[0.0, 255.0]`).
    pub raw_rgb: &'a rgb_vegetation::RgbArray,
    /// Masker kanopi biner hasil isolasi pra-pipeline.
    pub canopy: &'a BinaryMask,
    /// Konfigurasi hiperparameter analitik M6.1 s/d M6.7.
    pub config: &'a PipelineConfig,
    /// Batas georeferensi citra apabila tersedia.
    pub bounds: Option<GeoBounds>,
    /// Poligon AOI opsional untuk membatasi ruang evaluasi metrik.
    pub aoi_ring: Option<&'a [(f64, f64)]>,
    /// Daftar plot poligon opsional untuk evaluasi perbandingan M6.7.
    pub plot_requests: &'a [PlotRequest],
}

/// Hasil keluaran lengkap, deterministik, dan *immutable* dari pipeline analitik Modul 6.
#[derive(Debug, Clone, PartialEq)]
pub struct VegetationAnalysisOutput {
    /// Nama berkas citra masukan.
    pub image_name: String,
    /// Total piksel pada area evaluasi (keseluruhan citra atau himpunan AOI).
    pub total_pixels: usize,
    /// Total piksel kanopi vegetasi aktif terdeteksi.
    pub vegetation_pixels: usize,
    /// Persentase tutupan kanopi aktif terhadap total piksel evaluasi.
    pub vegetation_coverage_pct: f64,
    /// Citra RGB ternormalisasi `[0.0, 1.0]`.
    pub normalized_rgb: NormalizedRgb,
    /// Masker kanopi akhir (sudah dipotong AOI bila AOI aktif).
    pub canopy: BinaryMask,
    /// Grid nilai VARI kontinu `[-1.0, 1.0]` per piksel (M6.1).
    pub vari_grid: Vec<f64>,
    /// Rata-rata nilai VARI di atas piksel kanopi aktif.
    pub mean_vari: f64,
    /// Metrik statistik spektral RGB dan HSL kanopi (M6.2).
    pub color_stats: ColorStats,
    /// Grid kode kelas kondisi diskrit `0..=3` per piksel (M6.3).
    pub classes: Vec<u8>,
    /// Statistik persentase kelas kondisi kanopi (M6.3).
    pub condition_stats: ConditionStats,
    /// Label kelas kondisi dominan pada kanopi aktif.
    pub dominant_condition: &'static str,
    /// Masker biner piksel klorosis/menguning (M6.4).
    pub yellowing_mask: BinaryMask,
    /// Persentase luasan kanopi yang mengalami klorosis.
    pub yellowing_pct: f64,
    /// Masker biner piksel nekrosis/mengering (M6.5).
    pub browning_mask: BinaryMask,
    /// Persentase luasan kanopi yang mengalami nekrosis.
    pub browning_pct: f64,
    /// Metrik pengayaan langsung dari Modul 4 (`rgb_vegetation`).
    pub module4_metrics: Module4Metrics,
    /// Sel zonasi spasial M6.6.
    pub cells: Vec<GridCell>,
    /// Ringkasan per plot M6.7 yang berhasil dievaluasi.
    pub plots: Vec<PlotResult>,
    /// Daftar pasangan `(plot_id, polygon_ring)` dari plot yang beririsan dengan citra.
    pub plot_rings: Vec<(String, Vec<(f64, f64)>)>,
    /// Pengenal plot dengan nilai rata-rata VARI tertinggi.
    pub highest_plot_id: Option<String>,
    /// Pengenal plot dengan nilai rata-rata VARI terendah.
    pub lowest_plot_id: Option<String>,
    /// Peringatan non-fatal yang terjadi selama resolusi georeferensi/AOI/plot.
    pub warnings: Vec<String>,
}

/// Akumulator *immutable* pada operasi `.fold()` untuk menghitung rata-rata nilai VARI kanopi.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct VariAccumulator {
    /// Akumulasi jumlah nilai VARI.
    pub sum: f64,
    /// Jumlah piksel kanopi yang terakumulasi.
    pub count: usize,
}

impl VariAccumulator {
    /// Mengembalikan akumulator baru dengan tambahan satu nilai piksel VARI apabila piksel termasuk kanopi aktif.
    ///
    /// # Arguments
    /// * `self` - Keadaan akumulator saat ini.
    /// * `item` - Pasangan `(vari_value, mask_flag)`.
    ///
    /// # Returns
    /// Instans [`VariAccumulator`] baru yang *immutable*.
    ///
    /// # Examples
    /// ```
    /// use vegetation_condition::types::VariAccumulator;
    ///
    /// let acc = VariAccumulator::default().next((0.4, 1)).next((0.2, 0));
    /// assert_eq!(acc.count, 1);
    /// assert!((acc.sum - 0.4).abs() < 1e-12);
    /// ```
    pub fn next(self, item: (f64, u8)) -> Self {
        let (value, mask) = item;
        if mask == 0 {
            self
        } else {
            Self {
                sum: self.sum + value,
                count: self.count + 1,
            }
        }
    }
}

/// Akumulator *immutable* lintasan pertama (mean RGB & HSL) pada Submodul M6.2.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct SpectralMeanAccumulator {
    /// Jumlah piksel kanopi aktif.
    pub count: usize,
    /// Jumlah akumulasi kanal Merah.
    pub sum_r: f64,
    /// Jumlah akumulasi kanal Hijau.
    pub sum_g: f64,
    /// Jumlah akumulasi kanal Biru.
    pub sum_b: f64,
    /// Jumlah akumulasi sudut *Hue* (derajat).
    pub sum_hue: f64,
    /// Jumlah akumulasi saturasi HSL.
    pub sum_sat: f64,
}

impl SpectralMeanAccumulator {
    /// Menghasilkan akumulator baru dari satu pasangan piksel RGB dan HSL kanopi.
    ///
    /// # Arguments
    /// * `self` - Akumulator sebelumnya.
    /// * `sample` - Pasangan `(rgb_pixel, hsl_pixel)` piksel kanopi.
    ///
    /// # Returns
    /// Instans [`SpectralMeanAccumulator`] baru.
    ///
    /// # Examples
    /// ```
    /// use vegetation_condition::types::{HslPixel, SpectralMeanAccumulator};
    ///
    /// let acc = SpectralMeanAccumulator::default()
    ///     .next(([0.2, 0.6, 0.2], HslPixel { hue_deg: 120.0, saturation: 0.5, lightness: 0.4 }));
    /// assert_eq!(acc.count, 1);
    /// ```
    pub fn next(self, sample: ([f64; 3], HslPixel)) -> Self {
        let ([r, g, b], hsl) = sample;
        Self {
            count: self.count + 1,
            sum_r: self.sum_r + r,
            sum_g: self.sum_g + g,
            sum_b: self.sum_b + b,
            sum_hue: self.sum_hue + hsl.hue_deg,
            sum_sat: self.sum_sat + hsl.saturation,
        }
    }
}

/// Akumulator *immutable* lintasan kedua (jumlah kuadrat selisih terhadap rata-rata RGB) pada M6.2.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct SpectralVarianceAccumulator {
    /// Akumulasi kuadrat deviasi kanal Merah.
    pub sq_r: f64,
    /// Akumulasi kuadrat deviasi kanal Hijau.
    pub sq_g: f64,
    /// Akumulasi kuadrat deviasi kanal Biru.
    pub sq_b: f64,
}

impl SpectralVarianceAccumulator {
    /// Menghasilkan akumulator variansi baru dari selisih kuadrat satu piksel terhadap nilai rata-rata.
    ///
    /// # Arguments
    /// * `self` - Akumulator sebelumnya.
    /// * `pair` - Pasangan `(pixel_rgb, mean_rgb)`.
    ///
    /// # Returns
    /// Instans [`SpectralVarianceAccumulator`] baru.
    ///
    /// # Examples
    /// ```
    /// use vegetation_condition::types::SpectralVarianceAccumulator;
    ///
    /// let acc = SpectralVarianceAccumulator::default().next(([0.4, 0.6, 0.2], [0.2, 0.6, 0.2]));
    /// assert!((acc.sq_r - 0.04).abs() < 1e-12);
    /// ```
    pub fn next(self, pair: ([f64; 3], [f64; 3])) -> Self {
        let ([r, g, b], [mr, mg, mb]) = pair;
        Self {
            sq_r: self.sq_r + (r - mr).powi(2),
            sq_g: self.sq_g + (g - mg).powi(2),
            sq_b: self.sq_b + (b - mb).powi(2),
        }
    }
}

/// Akumulator *immutable* pencacah distribusi tiga kelas kondisi kanopi pada M6.3 dan M6.6.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ConditionAccumulator {
    /// Jumlah total piksel kanopi aktif.
    pub canopy: usize,
    /// Jumlah piksel *Vigorous*.
    pub vigorous: usize,
    /// Jumlah piksel *Moderate Stress*.
    pub moderate: usize,
    /// Jumlah piksel *Severe Stress*.
    pub severe: usize,
}

impl ConditionAccumulator {
    /// Memperbarui pencacah kelas kondisi secara *immutable* berdasarkan `(mask_flag, class_code)`.
    ///
    /// # Arguments
    /// * `self` - Pencacah saat ini.
    /// * `item` - Pasangan `(mask_flag, class_code)`.
    ///
    /// # Returns
    /// Instans [`ConditionAccumulator`] baru.
    ///
    /// # Examples
    /// ```
    /// use vegetation_condition::types::ConditionAccumulator;
    ///
    /// let acc = ConditionAccumulator::default().next((1, 3)).next((1, 2));
    /// assert_eq!(acc.canopy, 2);
    /// assert_eq!(acc.vigorous, 1);
    /// ```
    pub fn next(self, item: (u8, u8)) -> Self {
        let (mask, class_code) = item;
        if mask == 0 {
            self
        } else {
            Self {
                canopy: self.canopy + 1,
                vigorous: self.vigorous + usize::from(class_code == 3),
                moderate: self.moderate + usize::from(class_code == 2),
                severe: self.severe + usize::from(class_code != 3 && class_code != 2),
            }
        }
    }
}

/// Akumulator *immutable* agregasi per-plot poligon pada Submodul M6.7.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct PlotAccumulator {
    /// Total piksel yang tercakup dalam poligon plot.
    pub total_pixels: usize,
    /// Total piksel kanopi aktif di dalam poligon.
    pub canopy_pixels: usize,
    /// Jumlah akumulasi nilai VARI kanopi di dalam poligon.
    pub vari_sum: f64,
    /// Jumlah piksel *Vigorous* di dalam plot.
    pub vigorous: usize,
    /// Jumlah piksel *Moderate Stress* di dalam plot.
    pub moderate: usize,
    /// Jumlah piksel *Severe Stress* di dalam plot.
    pub severe: usize,
}

impl PlotAccumulator {
    /// Mengakumulasikan status satu piksel ke dalam ringkasan plot secara *immutable*.
    ///
    /// # Arguments
    /// * `self` - Akumulator plot sebelumnya.
    /// * `sample` - Tuple `(selected, (mask, class_code, vari_val))` bagi satu piksel.
    ///
    /// # Returns
    /// Instans [`PlotAccumulator`] baru.
    ///
    /// # Examples
    /// ```
    /// use vegetation_condition::types::PlotAccumulator;
    ///
    /// let acc = PlotAccumulator::default().next((true, (1, 3, 0.35)));
    /// assert_eq!(acc.total_pixels, 1);
    /// assert_eq!(acc.vigorous, 1);
    /// ```
    pub fn next(self, sample: (bool, (u8, u8, f64))) -> Self {
        let (selected, (mask, class_code, vari_val)) = sample;
        if !selected {
            self
        } else if mask == 0 {
            Self {
                total_pixels: self.total_pixels + 1,
                ..self
            }
        } else {
            Self {
                total_pixels: self.total_pixels + 1,
                canopy_pixels: self.canopy_pixels + 1,
                vari_sum: self.vari_sum + vari_val,
                vigorous: self.vigorous + usize::from(class_code == 3),
                moderate: self.moderate + usize::from(class_code == 2),
                severe: self.severe + usize::from(class_code != 3 && class_code != 2),
            }
        }
    }
}

/// Alias pasangan pengenal plot dan daftar titik simpul poligon WGS84.
pub type PlotRingEntry = (String, Vec<(f64, f64)>);

/// Deskripsi satu berkas artefak keluaran plugin Module 2 beserta batas spasial opsionalnya.
#[derive(Debug, Clone, PartialEq)]
pub struct ArtifactRecord {
    /// Kunci artefak pada objek `artifacts` JSON (`condition_map`, `yellowing_mask`, dll.).
    pub key: String,
    /// Path berkas artefak pada disk.
    pub file_path: String,
    /// Tipe MIME format artefak (`image/png` atau `application/geo+json`).
    pub format: &'static str,
    /// Batas georeferensi WGS84 apabila tersedia.
    pub bounds: Option<GeoBounds>,
}
