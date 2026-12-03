//! Kontrak CLI plugin Module 2: healthcheck, eksekusi payload, dan JSON hasil.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

use serde_json::{json, Value};

use super::artifact::{write_condition_png, write_json_file, write_mask_png, MaskPngSpec};
use super::load::{load_raw_image, resolve_canopy_from_source};
use crate::error::{PluginError, Result};
use crate::geojson::{plots_geojson, zonation_geojson};
use crate::georef::{aoi_ring, resolve_bounds};
use crate::pipeline::{
    analyze_vegetation_scene, build_execution_result_json, parse_canopy_source,
    parse_pipeline_config, ResultBuildSpec,
};
use crate::types::{
    AnalysisInput, ArtifactRecord, GeoBounds, PipelineConfig, RasterExtent,
    VegetationAnalysisOutput,
};
use crate::zonation::parse_plot_requests;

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
