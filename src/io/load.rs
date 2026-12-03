//! Pemuatan aset: penemuan citra rekursif, baca citra via Modul 4, baca mask eksternal.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use crate::adapter::{
    detect_canopy_chromatic, detect_canopy_module4, normalize_rgb, validate_mask_dimensions,
    Module4MaskSpec,
};
use crate::error::{PluginError, Result};
use crate::types::{BinaryMask, CanopyMaskSource};

const SUPPORTED_IMAGE_EXTS: [&str; 5] = [".jpg", ".jpeg", ".png", ".webp", ".tif"];
const SUPPORTED_TIFF_EXT: &str = ".tiff";
const IGNORED_DIRS: [&str; 5] = [".git", "experiment_results", "target", "bin", "__pycache__"];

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
