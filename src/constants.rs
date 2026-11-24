//! Konstanta numerik dan parameter ambang batas baku pada Modul 6 (RGB Vegetation Condition Analysis).
//!
//! Modul ini memusatkan konstanta stabilitas numerik (`EPSILON`), konstanta geodetik,
//! serta ambang batas ilmiah baku yang dirujuk dari literatur *remote sensing* UAV:
//! - Coswosk et al. (2024) — *Remote Sensing* 16(16), 3015 (VARI & Hue klorosis)
//! - Peticilă et al. (2025) — *AgriEngineering* 7(12), 431 (pra-isolasi kanopi)
//! - Matyukira & Mhangara (2025) — *Geocarto International* 40(1), 2509873 (RBVI & nekrosis)

/// Konstanta regularisasi numerik pada penyebut pembagian agar terhindar dari `NaN`, `Inf`, atau pembagian nol.
pub const EPSILON: f64 = 1e-6;

/// Konversi perkiraan jarak permukaan bumi dalam meter per satu derajat lintang geografis (WGS84).
pub const METERS_PER_DEGREE_LAT: f64 = 111_320.0;

/// Asumsi sudut pandang horizontal (*Horizontal Field of View*) kamera drone dalam derajat ketika panjang fokus tidak tersedia.
pub const ASSUMED_HFOV_DEG: f64 = 60.0;

/// Nilai baku faktor skala normalisasi kanal warna RGB 8-bit (`[0, 255]` ke `[0.0, 1.0]`).
pub const RGB_BYTE_SCALE: f64 = 255.0;

/// Ambang batas baku *Excess Green* (`ExG`) pada isolasi kanopi kromatik otomatis (`AutoChromatic`).
pub const DEFAULT_EXG_THRESHOLD: f64 = 0.04;

/// Ambang batas minimum kecerahan (*luminance*) agar bayangan gelap tidak terklasifikasi sebagai kanopi.
pub const DEFAULT_MIN_BRIGHTNESS: f64 = 0.08;

/// Ambang batas maksimum kecerahan (*luminance*) agar pantulan silau (*glare*) dan awan tersaring.
pub const DEFAULT_MAX_BRIGHTNESS: f64 = 0.95;

/// Metode indeks vegetasi baku pada integrasi langsung dengan Modul 4 (`rgb_vegetation`).
pub const DEFAULT_MODULE4_METHOD: &str = "ExG";

/// Nilai ambang batas biner baku pada integrasi langsung Modul 4 (`ExG > 0.10`).
pub const DEFAULT_MODULE4_THRESHOLD: f64 = 0.10;

/// Ambang batas bawah indeks VARI bagi kanopi sehat prima (*Class 3: Vigorous*).
pub const DEFAULT_VARI_VIGOROUS: f64 = 0.25;

/// Ambang batas bawah indeks VARI bagi kanopi stres moderat (*Class 2: Moderate Stress*).
pub const DEFAULT_VARI_MODERATE: f64 = 0.05;

/// Batas bawah sudut *Hue* HSL (dalam derajat) bagi deteksi klorosis atau penguningan daun.
pub const DEFAULT_YELLOWING_HUE_MIN: f64 = 50.0;

/// Batas atas sudut *Hue* HSL (dalam derajat) bagi deteksi klorosis atau penguningan daun.
pub const DEFAULT_YELLOWING_HUE_MAX: f64 = 75.0;

/// Ambang batas minimum saturasi HSL agar piksel kuning dihitung sebagai klorosis aktif.
pub const DEFAULT_YELLOWING_SAT_MIN: f64 = 0.20;

/// Ambang batas minimum indeks RBVI (`(R - B) / (R + B + eps)`) bagi deteksi nekrosis daun.
pub const DEFAULT_BROWNING_MIN_RBVI: f64 = 0.15;

/// Rasio dominansi kanal Merah terhadap Hijau (`R > ratio * G`) bagi identifikasi jaringan daun kering/nekrosis.
pub const DEFAULT_BROWNING_R_G_RATIO: f64 = 0.90;

/// Jumlah sel baku per sumbu (`grid_size x grid_size`) pada pemetaan zonasi spasial M6.6.
pub const DEFAULT_GRID_SIZE: usize = 4;

/// Batas atas maksimum dimensi grid zonasi (`64 x 64` sel) agar tetap proporsional dan aman secara memori.
pub const MAX_GRID_SIZE: usize = 64;
