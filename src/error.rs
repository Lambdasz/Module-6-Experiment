//! Definisi tipe galat terstruktur (*typed error*) berbasis `thiserror` serta pemetaan murni dari galat Modul 4.
//!
//! Mengikuti pola *Railway-Oriented Programming* dan *Functional Core, Imperative Shell*,
//! seluruh fungsi yang dapat gagal mengembalikan [`Result<T>`] tanpa `panic!` atau `.unwrap()`.

use thiserror::Error;

/// Alias tipe hasil standar pada seluruh pustaka `vegetation_condition`.
pub type Result<T> = std::result::Result<T, PluginError>;

/// Alias kompatibilitas nama tipe galat analisis pada ekosistem Modul 4 & Modul 6.
pub type AnalysisError = PluginError;

/// Representasi galat domain dan I/O pada analisis kondisi vegetasi Modul 6.
///
/// # Examples
/// ```
/// use vegetation_condition::error::PluginError;
///
/// let err = PluginError::Value("threshold out of bounds".into());
/// assert_eq!(err.to_string(), "Invalid value: threshold out of bounds");
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum PluginError {
    /// Galat baca/tulis berkas, dekode citra, atau serialisasi JSON/CSV pada batas I/O.
    #[error("IO error: {0}")]
    Io(String),

    /// Galat validasi nilai parameter, dimensi citra/mask, atau kontrak payload JSON.
    #[error("Invalid value: {0}")]
    Value(String),

    /// Berkas masukan citra, mask eksternal, atau payload JSON tidak ditemukan pada disk.
    #[error("File not found: {0}")]
    FileNotFound(String),
}

impl PluginError {
    /// Mengonversi galat [`rgb_vegetation::AnalysisError`] dari Modul 4 menjadi [`PluginError`] secara murni.
    ///
    /// # Arguments
    /// * `err` - Instans galat asli yang dikembalikan oleh fungsi Modul 4 (`rgb_vegetation`).
    ///
    /// # Returns
    /// Instans [`PluginError`] dengan kategori varian yang sepadan.
    ///
    /// # Examples
    /// ```
    /// use rgb_vegetation::AnalysisError as M4Error;
    /// use vegetation_condition::error::PluginError;
    ///
    /// let converted = PluginError::from_module4(M4Error::Value("Unknown method: XYZ".into()));
    /// assert_eq!(converted, PluginError::Value("Unknown method: XYZ".into()));
    /// ```
    pub fn from_module4(err: rgb_vegetation::AnalysisError) -> Self {
        match err {
            rgb_vegetation::AnalysisError::FileNotFound(msg) => Self::FileNotFound(msg),
            rgb_vegetation::AnalysisError::UnsupportedFormat(msg)
            | rgb_vegetation::AnalysisError::Value(msg) => Self::Value(msg),
            rgb_vegetation::AnalysisError::Io(msg) => Self::Io(msg),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn from_module4_maps_file_not_found() {
        let m4 = rgb_vegetation::AnalysisError::FileNotFound("missing.jpg".into());
        assert_eq!(
            PluginError::from_module4(m4),
            PluginError::FileNotFound("missing.jpg".into())
        );
    }

    #[test]
    fn from_module4_maps_unsupported_format_to_value() {
        let m4 = rgb_vegetation::AnalysisError::UnsupportedFormat("bad format".into());
        assert_eq!(
            PluginError::from_module4(m4),
            PluginError::Value("bad format".into())
        );
    }
}
