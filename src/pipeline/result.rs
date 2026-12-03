//! Perakitan JSON hasil eksekusi sesuai `execution_result.schema.json`.

use serde_json::{json, Map, Value};

use crate::geojson::round6;
use crate::types::{ArtifactRecord, VegetationAnalysisOutput};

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
