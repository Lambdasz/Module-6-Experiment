#![deny(clippy::too_many_arguments)]
#![deny(clippy::correctness)]
#![deny(missing_docs)]
#![warn(clippy::perf)]

//! # Module 6 — Pure Functional RGB Vegetation Condition Analysis
//!
//! Pustaka analitik kondisi vegetasi berbasis citra RGB drone yang ditulis dalam gaya
//! **100% Pure Functional Rust** (tanpa variabel `mut`, tanpa perulangan imperatif,
//! dengan aritas parameter tetap $\le 2$, dan pemisahan ketat *Functional Core / Imperative Shell*)
//! serta terintegrasi langsung dengan pustaka Modul 4 (`rgb_vegetation`).
//!
//! ## Arsitektur Submodul
//! - [`constants`] — Konstanta stabilitas numerik (`EPSILON`) dan ambang batas ilmiah baku.
//! - [`error`] — Tipe galat terstruktur ([`PluginError`]) dan pemetaan murni dari galat Modul 4.
//! - [`types`] — Objek nilai *immutable*, konteks parameter, serta akumulator *fold*.
//! - [`color`] — Konversi ruang warna `RGB <-> HSL` dan primitif `VARI`, `RBVI`, `ExG`.
//! - [`adapter`] — Jembatan integrasi langsung `rgb_vegetation` dan isolasi kanopi multi-mode.
//! - [`greenness`] — Submodul M6.1: grid intensitas kehijauan `VARI` kontinu.
//! - [`spectral`] — Submodul M6.2: statistik distribusi warna RGB & HSL pada kanopi aktif.
//! - [`condition`] — Submodul M6.3: klasifikasi kondisi tiga tingkat dan proporsi dominan.
//! - [`yellowing`] — Submodul M6.4: deteksi klorosis/penguningan daun (Hue $50^\circ\text{--}75^\circ$).
//! - [`browning`] — Submodul M6.5: deteksi nekrosis/pencokelatan daun (`RBVI` & rasio Merah/Hijau).
//! - [`georef`] — Integrasi georeferensi Modul 4 (`calculate_gsd`, `calculate_bounds_from_gps`) & *ray-casting* murni.
//! - [`zonation`] — Submodul M6.6 & M6.7: zonasi grid spasial dan pemeringkatan per plot.
//! - [`geojson`] — Pembangun GeoJSON `FeatureCollection` murni.
//! - [`pipeline`] — Orkestrator pipeline analitik murni ujung-ke-ujung.
//! - [`io`] — Batas I/O, perenderan panel PNG 2x3, ekspor CSV/JSON, dan eksekusi kontrak Module 2.
//!
//! # Examples
//! ```
//! use rgb_vegetation::RgbArray;
//! use vegetation_condition::{
//!     analyze_vegetation_scene, detect_canopy_chromatic, normalize_rgb, AnalysisInput,
//!     CanopyFilterConfig, PipelineConfig,
//! };
//!
//! let raw = RgbArray {
//!     width: 2,
//!     height: 1,
//!     pixels: vec![[40.0, 180.0, 40.0], [130.0, 130.0, 130.0]],
//! };
//! let norm = normalize_rgb(&raw);
//! let canopy = detect_canopy_chromatic(&norm, &CanopyFilterConfig::canonical());
//! let cfg = PipelineConfig::canonical();
//! let out = analyze_vegetation_scene(&AnalysisInput {
//!     image_name: "example.jpg",
//!     raw_rgb: &raw,
//!     canopy: &canopy,
//!     config: &cfg,
//!     bounds: None,
//!     aoi_ring: None,
//!     plot_requests: &[],
//! })?;
//! assert_eq!(out.vegetation_pixels, 1);
//! # Ok::<(), vegetation_condition::error::PluginError>(())
//! ```

pub mod adapter;
pub mod browning;
pub mod color;
pub mod condition;
pub mod constants;
pub mod error;
pub mod geojson;
pub mod georef;
pub mod greenness;
pub mod io;
pub mod pipeline;
pub mod spectral;
pub mod types;
pub mod util;
pub mod yellowing;
pub mod zonation;

pub use adapter::{
    apply_aoi_selector, denormalize_rgb, detect_canopy_chromatic, detect_canopy_module4,
    normalize_rgb, summarize_module4_metrics, Module4MaskSpec,
};
pub use browning::detect_browning;
pub use color::{
    hsl_to_rgb, pixel_brightness, pixel_chromatic_exg, pixel_rbvi, pixel_vari, rgb_to_hsl,
};
pub use condition::{
    classify_condition_grid, classify_vegetation_condition, dominant_condition,
    make_condition_classifier, summarize_condition_stats,
};
pub use constants::{
    ASSUMED_HFOV_DEG, DEFAULT_BROWNING_MIN_RBVI, DEFAULT_BROWNING_R_G_RATIO, DEFAULT_EXG_THRESHOLD,
    DEFAULT_GRID_SIZE, DEFAULT_MAX_BRIGHTNESS, DEFAULT_MIN_BRIGHTNESS, DEFAULT_MODULE4_METHOD,
    DEFAULT_MODULE4_THRESHOLD, DEFAULT_VARI_MODERATE, DEFAULT_VARI_VIGOROUS,
    DEFAULT_YELLOWING_HUE_MAX, DEFAULT_YELLOWING_HUE_MIN, DEFAULT_YELLOWING_SAT_MIN, EPSILON,
    MAX_GRID_SIZE, METERS_PER_DEGREE_LAT,
};
pub use error::{AnalysisError, PluginError, Result};
pub use geojson::{plots_geojson, round6, zonation_geojson};
pub use georef::{
    aoi_ring, bounds_from_aoi, bounds_from_geometry, bounds_from_gps_metadata,
    parse_bounds_override, point_in_polygon, polygon_pixel_mask, resolve_bounds, resolve_gsd,
};
pub use greenness::{calculate_green_intensity, calculate_mean_canopy_vari, calculate_vari_grid};
pub use io::{
    discover_image_assets, generate_multipanel_visualization, healthcheck_info,
    load_manifest_metadata, load_mask_file, load_raw_image, resolve_canopy_from_source,
    run_analysis, write_condition_png, write_json_file, write_mask_png, write_summary_csv,
    ArtifactWriteContext, ExperimentSummaryRow, MaskPngSpec,
};
pub use pipeline::{
    analyze_vegetation_scene, build_execution_result_json, parse_canopy_source,
    parse_pipeline_config, ResultBuildSpec,
};
pub use spectral::analyze_color_characteristics;
pub use types::{
    AnalysisInput, ArtifactRecord, BinaryMask, BrowningFilter, CanopyContext, CanopyFilterConfig,
    CanopyMaskSource, CanopyView, ColorStats, ConditionClass, ConditionStats, ConditionThresholds,
    GeoBounds, GeoPoint, GridCell, GridCoord, GridSpec, HslPixel, Module4Metrics, NormalizedRgb,
    PipelineConfig, PlotQuery, PlotRequest, PlotResult, PlotRingEntry, RasterExtent,
    VariCanopyView, VegetationAnalysisOutput, YellowingFilter,
};
pub use yellowing::{canopy_hit_percentage, detect_yellowing};
pub use zonation::{
    cell_dominant, compare_plots, evaluate_plot, generate_zonation, parse_plot_requests,
    rank_plots_descending,
};
