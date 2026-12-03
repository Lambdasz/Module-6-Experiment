//! Lapisan I/O dan visualisasi (*Imperative Shell*) pada Modul 6.
//!
//! Mengisolasi seluruh efek samping eksternal (pembacaan citra via `rgb_vegetation::load_image`,
//! penemuan aset rekursif, pembacaan mask eksternal, perenderan panel komparatif PNG 2x3 murni
//! di Rust, penulisan layer PNG/GeoJSON/CSV, serta penanganan berkas CLI Module 2).
//!
//! Seluruh implementasi tetap mengikuti gaya fungsional murni berbasis komposisi iterator
//! yang *immutable*, serta mempertahankan aritas parameter $\le 2$.
//!
//! ## Submodul
//! - [`load`] — penemuan aset, baca citra & mask.
//! - [`artifact`] — tulis PNG/JSON/CSV.
//! - [`render`] — panel visualisasi 2x3.
//! - [`cli`] — kontrak plugin Module 2 (`--healthcheck`, `--input/--output`).

mod artifact;
mod cli;
mod load;
mod render;

pub use artifact::{
    write_condition_png, write_json_file, write_mask_png, write_summary_csv, ExperimentSummaryRow,
    MaskPngSpec,
};
pub use cli::{healthcheck_info, load_manifest_metadata, run_analysis, ArtifactWriteContext};
pub use load::{discover_image_assets, load_mask_file, load_raw_image, resolve_canopy_from_source};
pub use render::generate_multipanel_visualization;
