//! Orkestrator pipeline analitik murni dari masukan citra + konfigurasi hingga luaran terstruktur.
//!
//! Modul ini bebas dari segala efek samping I/O, jam sistem, maupun variabel lingkungan.
//! Seluruh tahap validasi, penyaringan AOI, kalkulasi M6.1 s/d M6.7, dan perakitan JSON
//! disusun secara komposisional berbasis fungsi murni dan alur *Railway-Oriented Programming*.

use std::path::PathBuf;

use serde_json::{json, Map, Value};

use crate::adapter::{apply_aoi_selector, normalize_rgb, summarize_module4_metrics};
use crate::browning::detect_browning;
use crate::condition::{classify_vegetation_condition, dominant_condition};
use crate::constants::{
    DEFAULT_BROWNING_MIN_RBVI, DEFAULT_BROWNING_R_G_RATIO, DEFAULT_EXG_THRESHOLD,
    DEFAULT_GRID_SIZE, DEFAULT_MAX_BRIGHTNESS, DEFAULT_MIN_BRIGHTNESS, DEFAULT_MODULE4_METHOD,
    DEFAULT_MODULE4_THRESHOLD, DEFAULT_VARI_MODERATE, DEFAULT_VARI_VIGOROUS,
    DEFAULT_YELLOWING_HUE_MAX, DEFAULT_YELLOWING_HUE_MIN, DEFAULT_YELLOWING_SAT_MIN,
};
use crate::error::{PluginError, Result};
use crate::geojson::round6;
use crate::georef::polygon_pixel_mask;
use crate::greenness::{calculate_mean_canopy_vari, calculate_vari_grid};
use crate::spectral::analyze_color_characteristics;
use crate::types::{
    AnalysisInput, ArtifactRecord, BrowningFilter, CanopyContext, CanopyFilterConfig,
    CanopyMaskSource, CanopyView, ConditionThresholds, PipelineConfig, PlotQuery, PlotResult,
    PlotRingEntry, RasterExtent, VariCanopyView, VegetationAnalysisOutput, YellowingFilter,
};
use crate::yellowing::detect_yellowing;
use crate::zonation::{compare_plots, evaluate_plot, generate_zonation};

/// Hasil agregasi evaluasi seluruh plot pada sebuah citra beserta peringatan plot di luar batas.
#[derive(Debug, Clone)]
struct EvaluatedPlots {
    plots: Vec<PlotResult>,
    rings: Vec<PlotRingEntry>,
    warnings: Vec<String>,
}

/// Hasil evaluasi satu poligon plot terhadap batas raster citra.
#[derive(Debug, Clone)]
enum PlotEvalOutcome {
    Matched {
        result: PlotResult,
        ring: PlotRingEntry,
    },
    OutOfBounds(String),
}

/// Spesifikasi pembangun JSON hasil eksekusi plugin Modul 2 yang bebas efek samping.
#[derive(Debug, Clone)]
pub struct ResultBuildSpec<'a> {
    /// Pengenal eksekusi dari payload masukan.
    pub execution_id: &'a str,
    /// Lama eksekusi terukur dalam milidetik.
    pub execution_time_ms: u64,
    /// Referensi hasil analisis lengkap Modul 6.
    pub output: &'a VegetationAnalysisOutput,
    /// Daftar catatan artefak tergenerasi ([`ArtifactRecord`]).
    pub artifacts: Vec<ArtifactRecord>,
}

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

/// Mengevaluasi daftar plot poligon terhadap citra yang bergeoreferensi secara murni tanpa mutasi.
///
/// # Arguments
/// * `ctx` - Konteks kanopi dan grid kondisi ([`CanopyContext`]).
/// * `input_and_extent` - Pasangan `(AnalysisInput, Option<RasterExtent>)`.
///
/// # Returns
/// Tuple `(plots, plot_rings, warnings)` hasil penyaringan dan evaluasi plot.
///
/// # Examples
/// ```
/// use vegetation_condition::types::{BinaryMask, CanopyContext};
/// use vegetation_condition::zonation::compare_plots;
///
/// assert_eq!(compare_plots(&[]), (None, None));
/// ```
fn evaluate_all_plots(
    ctx: &CanopyContext<'_>,
    input_and_extent: (&AnalysisInput<'_>, Option<RasterExtent>),
) -> EvaluatedPlots {
    let (input, extent_opt) = input_and_extent;
    let Some(extent) = extent_opt else {
        let warnings = if input.plot_requests.is_empty() {
            Vec::new()
        } else {
            vec!["plots ignored because the image has no georeference".to_string()]
        };
        return EvaluatedPlots {
            plots: Vec::new(),
            rings: Vec::new(),
            warnings,
        };
    };

    let evaluated: Vec<PlotEvalOutcome> = input
        .plot_requests
        .iter()
        .map(|req| {
            let selector = polygon_pixel_mask(&extent, &req.ring);
            if selector.iter().any(|&k| k) {
                let query = PlotQuery {
                    plot_id: &req.plot_id,
                    keep: &selector,
                };
                PlotEvalOutcome::Matched {
                    result: evaluate_plot(ctx, &query),
                    ring: (req.plot_id.clone(), req.ring.clone()),
                }
            } else {
                PlotEvalOutcome::OutOfBounds(format!(
                    "plot '{}' does not overlap the image extent",
                    req.plot_id
                ))
            }
        })
        .collect();

    let plots = evaluated
        .iter()
        .filter_map(|item| match item {
            PlotEvalOutcome::Matched { result, .. } => Some(result.clone()),
            PlotEvalOutcome::OutOfBounds(_) => None,
        })
        .collect();
    let rings = evaluated
        .iter()
        .filter_map(|item| match item {
            PlotEvalOutcome::Matched { ring, .. } => Some(ring.clone()),
            PlotEvalOutcome::OutOfBounds(_) => None,
        })
        .collect();
    let warnings = evaluated
        .iter()
        .filter_map(|item| match item {
            PlotEvalOutcome::OutOfBounds(warn) => Some(warn.clone()),
            PlotEvalOutcome::Matched { .. } => None,
        })
        .collect();

    EvaluatedPlots {
        plots,
        rings,
        warnings,
    }
}

/// Menjalankan seluruh pipeline analitik murni Modul 6 (M6.1 s/d M6.7) atas satu citra masukan.
///
/// Seluruh perhitungan berjalan deterministik tanpa efek samping disk, menggunakan integrasi
/// metrik hijau Modul 4 serta menyaring area AOI apabila tersedia georeferensi valid.
///
/// # Arguments
/// * `input` - Konteks masukan lengkap ([`AnalysisInput`]).
///
/// # Returns
/// Hasil analisis komprehensif [`VegetationAnalysisOutput`].
///
/// # Errors
/// Mengembalikan [`PluginError::Value`] jika citra berdimensi nol atau konfigurasi grid zonasi tidak valid.
///
/// # Examples
/// ```
/// use rgb_vegetation::RgbArray;
/// use vegetation_condition::adapter::normalize_rgb;
/// use vegetation_condition::pipeline::analyze_vegetation_scene;
/// use vegetation_condition::types::{AnalysisInput, BinaryMask, PipelineConfig};
///
/// let raw = RgbArray {
///     width: 2,
///     height: 2,
///     pixels: vec![[30.0, 180.0, 30.0], [30.0, 180.0, 30.0], [100.0, 100.0, 100.0], [100.0, 100.0, 100.0]],
/// };
/// let canopy = BinaryMask { width: 2, height: 2, data: vec![1, 1, 0, 0] };
/// let cfg = PipelineConfig::canonical();
/// let input = AnalysisInput {
///     image_name: "sample.png",
///     raw_rgb: &raw,
///     canopy: &canopy,
///     config: &cfg,
///     bounds: None,
///     aoi_ring: None,
///     plot_requests: &[],
/// };
/// let out = analyze_vegetation_scene(&input)?;
/// assert_eq!(out.vegetation_pixels, 2);
/// assert!((out.vegetation_coverage_pct - 50.0).abs() < 1e-6);
/// # Ok::<(), vegetation_condition::error::PluginError>(())
/// ```
pub fn analyze_vegetation_scene(input: &AnalysisInput<'_>) -> Result<VegetationAnalysisOutput> {
    let width = input.raw_rgb.width;
    let height = input.raw_rgb.height;
    if width == 0 || height == 0 {
        return Err(PluginError::Value("image has no pixels".into()));
    }

    let extent_opt = input.bounds.map(|bounds| RasterExtent {
        bounds,
        width,
        height,
    });

    let aoi_selector = input
        .aoi_ring
        .and_then(|ring| extent_opt.map(|extent| polygon_pixel_mask(&extent, ring)));

    let effective_canopy = match &aoi_selector {
        Some(selector) => apply_aoi_selector(input.canopy, selector),
        None => input.canopy.clone(),
    };

    let no_georef_warning = input
        .bounds
        .is_none()
        .then(|| "no georeference available; vector artifacts omitted".to_string());
    let aoi_ignored_warning = (input.aoi_ring.is_some() && aoi_selector.is_none())
        .then(|| "AOI ignored because the image has no georeference".to_string());

    let normalized_rgb = normalize_rgb(input.raw_rgb);
    let vari_grid = calculate_vari_grid(&normalized_rgb, &effective_canopy);
    let mean_vari = calculate_mean_canopy_vari(&vari_grid, &effective_canopy);
    let color_stats = analyze_color_characteristics(&normalized_rgb, &effective_canopy);

    let vari_view = VariCanopyView {
        vari_grid: &vari_grid,
        canopy: &effective_canopy,
    };
    let (classes, condition_stats) =
        classify_vegetation_condition(&vari_view, input.config.thresholds);
    let dominant = dominant_condition(&condition_stats);

    let canopy_view = CanopyView {
        rgb: &normalized_rgb,
        canopy: &effective_canopy,
    };
    let (yellowing_mask, yellowing_pct) = detect_yellowing(&canopy_view, &input.config.yellowing);
    let (browning_mask, browning_pct) = detect_browning(&canopy_view, &input.config.browning);
    let module4_metrics = summarize_module4_metrics(input.raw_rgb, &effective_canopy);

    let canopy_ctx = CanopyContext {
        canopy: &effective_canopy,
        vari_grid: &vari_grid,
        classes: &classes,
    };
    let cells = generate_zonation(&canopy_ctx, input.config.grid_size)?;
    let evaluated_plots = evaluate_all_plots(&canopy_ctx, (input, extent_opt));
    let (highest_plot_id, lowest_plot_id) = compare_plots(&evaluated_plots.plots);

    let total_pixels = match &aoi_selector {
        Some(sel) => sel.iter().filter(|&&k| k).count(),
        None => width * height,
    };
    let vegetation_pixels = condition_stats.total_vegetation_pixels;
    let vegetation_coverage_pct = if total_pixels == 0 {
        0.0
    } else {
        (vegetation_pixels as f64 / total_pixels as f64) * 100.0
    };

    let warnings: Vec<String> = [no_georef_warning, aoi_ignored_warning]
        .into_iter()
        .flatten()
        .chain(evaluated_plots.warnings)
        .collect();

    Ok(VegetationAnalysisOutput {
        image_name: input.image_name.to_string(),
        total_pixels,
        vegetation_pixels,
        vegetation_coverage_pct,
        normalized_rgb,
        canopy: effective_canopy,
        vari_grid,
        mean_vari,
        color_stats,
        classes,
        condition_stats,
        dominant_condition: dominant,
        yellowing_mask,
        yellowing_pct,
        browning_mask,
        browning_pct,
        module4_metrics,
        cells,
        plots: evaluated_plots.plots,
        plot_rings: evaluated_plots.rings,
        highest_plot_id,
        lowest_plot_id,
        warnings,
    })
}

/// Merakit representasi JSON sebuah entri artefak sesuai skema `execution_result.schema.json`.
///
/// # Arguments
/// * `record` - Referensi [`ArtifactRecord`] keluaran plugin.
///
/// # Returns
/// Objek JSON [`Value`] tanpa mutasi `Map`.
///
/// # Examples
/// ```
/// use vegetation_condition::pipeline::build_execution_result_json;
/// use vegetation_condition::types::GeoBounds;
///
/// let b = GeoBounds([0.0, 0.0, 1.0, 1.0]);
/// assert_eq!(b.as_array()[2], 1.0);
/// ```
fn artifact_entry_json(record: &ArtifactRecord) -> Value {
    let map: Map<String, Value> = [
        ("file_path".to_string(), json!(record.file_path)),
        ("format".to_string(), json!(record.format)),
    ]
    .into_iter()
    .chain(
        record
            .bounds
            .map(|b| ("bounds".to_string(), json!(b.as_array()))),
    )
    .collect();
    Value::Object(map)
}

/// Merakit payload JSON hasil eksekusi lengkap sesuai kontrak `execution_result.schema.json`.
///
/// # Arguments
/// * `spec` - Spesifikasi pembangun hasil ([`ResultBuildSpec`]).
///
/// # Returns
/// Objek JSON [`Value`] siap tulis oleh lapisan I/O.
///
/// # Examples
/// ```
/// use rgb_vegetation::RgbArray;
/// use vegetation_condition::pipeline::{
///     analyze_vegetation_scene, build_execution_result_json, ResultBuildSpec,
/// };
/// use vegetation_condition::types::{AnalysisInput, BinaryMask, PipelineConfig};
///
/// let raw = RgbArray { width: 1, height: 1, pixels: vec![[30.0, 180.0, 30.0]] };
/// let canopy = BinaryMask { width: 1, height: 1, data: vec![1] };
/// let cfg = PipelineConfig::canonical();
/// let output = analyze_vegetation_scene(&AnalysisInput {
///     image_name: "a.png",
///     raw_rgb: &raw,
///     canopy: &canopy,
///     config: &cfg,
///     bounds: None,
///     aoi_ring: None,
///     plot_requests: &[],
/// })?;
/// let json_res = build_execution_result_json(&ResultBuildSpec {
///     execution_id: "exec_1",
///     execution_time_ms: 12,
///     output: &output,
///     artifacts: vec![],
/// });
/// assert_eq!(json_res["execution_id"], "exec_1");
/// # Ok::<(), vegetation_condition::error::PluginError>(())
/// ```
pub fn build_execution_result_json(spec: &ResultBuildSpec<'_>) -> Value {
    let out = spec.output;
    let artifacts_map: Map<String, Value> = spec
        .artifacts
        .iter()
        .map(|record| (record.key.clone(), artifact_entry_json(record)))
        .collect();

    let status = if out.warnings.is_empty() {
        "success"
    } else {
        "warning"
    };
    let error_field = if out.warnings.is_empty() {
        Value::Null
    } else {
        json!(out.warnings.join("; "))
    };

    json!({
        "execution_id": spec.execution_id,
        "status": status,
        "execution_time_ms": spec.execution_time_ms,
        "metrics": {
            "total_pixels": out.total_pixels,
            "vegetation_pixels": out.vegetation_pixels,
            "vegetation_coverage_pct": round6(out.vegetation_coverage_pct),
            "mean_vari": round6(out.mean_vari),
            "mean_r": round6(out.color_stats.mean_r),
            "mean_g": round6(out.color_stats.mean_g),
            "mean_b": round6(out.color_stats.mean_b),
            "std_r": round6(out.color_stats.std_r),
            "std_g": round6(out.color_stats.std_g),
            "std_b": round6(out.color_stats.std_b),
            "mean_hue_deg": round6(out.color_stats.mean_hue_deg),
            "mean_saturation": round6(out.color_stats.mean_saturation),
            "vigorous_pct": round6(out.condition_stats.vigorous_pct),
            "moderate_stress_pct": round6(out.condition_stats.moderate_pct),
            "severe_stress_pct": round6(out.condition_stats.severe_pct),
            "dominant_condition": out.dominant_condition,
            "yellowing_pct": round6(out.yellowing_pct),
            "browning_pct": round6(out.browning_pct),
            "grid_cells": out.cells.len(),
            "plots_analyzed": out.plots.len(),
            "highest_plot_id": out.highest_plot_id,
            "lowest_plot_id": out.lowest_plot_id,
        },
        "artifacts": Value::Object(artifacts_map),
        "error": error_field,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{BinaryMask, GeoBounds, PlotRequest};

    #[test]
    fn pipeline_computes_aoi_and_plot_ranking() {
        let raw = rgb_vegetation::RgbArray {
            width: 4,
            height: 4,
            pixels: (0..16)
                .map(|i| {
                    if i < 8 {
                        [20.0, 200.0, 20.0]
                    } else {
                        [120.0, 140.0, 80.0]
                    }
                })
                .collect(),
        };
        let canopy = BinaryMask {
            width: 4,
            height: 4,
            data: vec![1; 16],
        };
        let cfg = PipelineConfig::canonical();
        let plots = vec![
            PlotRequest {
                plot_id: "top".into(),
                ring: vec![(0.0, 2.0), (4.0, 2.0), (4.0, 4.0), (0.0, 4.0)],
            },
            PlotRequest {
                plot_id: "bottom".into(),
                ring: vec![(0.0, 0.0), (4.0, 0.0), (4.0, 2.0), (0.0, 2.0)],
            },
        ];
        let out = analyze_vegetation_scene(&AnalysisInput {
            image_name: "grid.png",
            raw_rgb: &raw,
            canopy: &canopy,
            config: &cfg,
            bounds: Some(GeoBounds([0.0, 0.0, 4.0, 4.0])),
            aoi_ring: None,
            plot_requests: &plots,
        })
        .unwrap();

        assert_eq!(out.plots.len(), 2);
        assert_eq!(out.highest_plot_id.as_deref(), Some("top"));
        assert_eq!(out.lowest_plot_id.as_deref(), Some("bottom"));
        assert!(out.warnings.is_empty());
    }
}
