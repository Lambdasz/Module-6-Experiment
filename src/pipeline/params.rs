//! Parsing parameter payload JSON menjadi konfigurasi pipeline.

use std::path::PathBuf;

use serde_json::Value;

use crate::constants::{
    DEFAULT_BROWNING_MIN_RBVI, DEFAULT_BROWNING_R_G_RATIO, DEFAULT_EXG_THRESHOLD,
    DEFAULT_GRID_SIZE, DEFAULT_MAX_BRIGHTNESS, DEFAULT_MIN_BRIGHTNESS, DEFAULT_MODULE4_METHOD,
    DEFAULT_MODULE4_THRESHOLD, DEFAULT_VARI_MODERATE, DEFAULT_VARI_VIGOROUS,
    DEFAULT_YELLOWING_HUE_MAX, DEFAULT_YELLOWING_HUE_MIN, DEFAULT_YELLOWING_SAT_MIN,
};
use crate::error::{PluginError, Result};
use crate::types::{
    BrowningFilter, CanopyFilterConfig, CanopyMaskSource, ConditionThresholds, PipelineConfig,
    YellowingFilter,
};

/// Membaca nilai numerik dari parameter JSON secara aman dengan nilai cadangan.
///
/// # Arguments
/// * `parameters` - Nilai JSON objek parameter.
/// * `key_and_fallback` - Pasangan `(nama_kunci, nilai_baku)`.
///
/// # Returns
/// Nilai `f64` hasil parsing atau nilai cadangan jika kunci tidak valid.
///
/// # Examples
/// ```
/// use serde_json::json;
/// use vegetation_condition::pipeline::parse_pipeline_config;
///
/// let cfg = parse_pipeline_config(&json!({ "threshold_vigorous": "0.30" }));
/// assert!(cfg.is_ok());
/// ```
fn number_param(parameters: &Value, key_and_fallback: (&str, f64)) -> f64 {
    let (key, fallback) = key_and_fallback;
    match &parameters[key] {
        Value::Number(n) => n.as_f64().filter(|v| v.is_finite()).unwrap_or(fallback),
        Value::String(s) => s
            .trim()
            .parse::<f64>()
            .ok()
            .filter(|v| v.is_finite())
            .unwrap_or(fallback),
        _ => fallback,
    }
}

/// Mem-parsing serta memvalidasi konfigurasi [`PipelineConfig`] dari objek parameter JSON.
///
/// # Arguments
/// * `parameters` - Referensi objek JSON `parameters` pada payload.
///
/// # Returns
/// Instans [`PipelineConfig`] yang tervalidasi.
///
/// # Errors
/// Mengembalikan [`PluginError::Value`] jika `threshold_moderate > threshold_vigorous`.
///
/// # Examples
/// ```
/// use serde_json::json;
/// use vegetation_condition::pipeline::parse_pipeline_config;
///
/// let cfg = parse_pipeline_config(&json!({ "grid_size": 6 }))?;
/// assert_eq!(cfg.grid_size, 6);
/// assert!(parse_pipeline_config(&json!({ "threshold_vigorous": 0.1, "threshold_moderate": 0.3 })).is_err());
/// # Ok::<(), vegetation_condition::error::PluginError>(())
/// ```
pub fn parse_pipeline_config(parameters: &Value) -> Result<PipelineConfig> {
    let thresholds = ConditionThresholds {
        vigorous: number_param(parameters, ("threshold_vigorous", DEFAULT_VARI_VIGOROUS)),
        moderate: number_param(parameters, ("threshold_moderate", DEFAULT_VARI_MODERATE)),
    };
    if thresholds.moderate > thresholds.vigorous {
        return Err(PluginError::Value(format!(
            "threshold_moderate ({}) must not exceed threshold_vigorous ({})",
            thresholds.moderate, thresholds.vigorous
        )));
    }
    Ok(PipelineConfig {
        thresholds,
        yellowing: YellowingFilter {
            hue_min: number_param(parameters, ("yellowing_hue_min", DEFAULT_YELLOWING_HUE_MIN)),
            hue_max: number_param(parameters, ("yellowing_hue_max", DEFAULT_YELLOWING_HUE_MAX)),
            sat_min: number_param(parameters, ("yellowing_sat_min", DEFAULT_YELLOWING_SAT_MIN)),
        },
        browning: BrowningFilter {
            min_rbvi: number_param(parameters, ("browning_min_rbvi", DEFAULT_BROWNING_MIN_RBVI)),
            r_g_ratio: number_param(
                parameters,
                ("browning_r_g_ratio", DEFAULT_BROWNING_R_G_RATIO),
            ),
        },
        grid_size: number_param(parameters, ("grid_size", DEFAULT_GRID_SIZE as f64)).max(1.0)
            as usize,
    })
}

/// Mem-parsing sumber masker kanopi ([`CanopyMaskSource`]) dari objek JSON `parameters`.
///
/// Mendukung mode `"auto"` (`AutoChromatic`), `"module4"` (`Module4Index`), serta `"file"` (`MaskFile`).
///
/// # Arguments
/// * `parameters` - Referensi objek JSON `parameters`.
///
/// # Returns
/// Varian [`CanopyMaskSource`] tervalidasi.
///
/// # Errors
/// Mengembalikan [`PluginError::Value`] jika `mask_source` tidak dikenali atau `mask_path` kosong pada mode `"file"`.
///
/// # Examples
/// ```
/// use serde_json::json;
/// use vegetation_condition::pipeline::parse_canopy_source;
/// use vegetation_condition::types::CanopyMaskSource;
///
/// let src = parse_canopy_source(&json!({ "mask_source": "module4", "module4_method": "VARI" }))?;
/// assert!(matches!(src, CanopyMaskSource::Module4Index { .. }));
/// # Ok::<(), vegetation_condition::error::PluginError>(())
/// ```
pub fn parse_canopy_source(parameters: &Value) -> Result<CanopyMaskSource> {
    let source = parameters["mask_source"].as_str().unwrap_or("auto");
    match source {
        "auto" => Ok(CanopyMaskSource::AutoChromatic(CanopyFilterConfig {
            exg_threshold: number_param(parameters, ("exg_threshold", DEFAULT_EXG_THRESHOLD)),
            min_brightness: number_param(parameters, ("min_brightness", DEFAULT_MIN_BRIGHTNESS)),
            max_brightness: number_param(parameters, ("max_brightness", DEFAULT_MAX_BRIGHTNESS)),
        })),
        "module4" => Ok(CanopyMaskSource::Module4Index {
            method: parameters["module4_method"]
                .as_str()
                .unwrap_or(DEFAULT_MODULE4_METHOD)
                .to_string(),
            threshold: number_param(parameters, ("module4_threshold", DEFAULT_MODULE4_THRESHOLD)),
        }),
        "file" => {
            let path = parameters["mask_path"].as_str().unwrap_or("").trim();
            if path.is_empty() {
                Err(PluginError::Value(
                    "mask_source is 'file' but mask_path is empty".into(),
                ))
            } else {
                Ok(CanopyMaskSource::MaskFile(PathBuf::from(path)))
            }
        }
        other => Err(PluginError::Value(format!(
            "mask_source must be 'auto', 'module4', or 'file', got {other:?}"
        ))),
    }
}
