#![deny(clippy::too_many_arguments)]
#![deny(clippy::correctness)]
#![deny(missing_docs)]

//! Runner eksperimen batch mandiri (`experiment`) Modul 6 terintegrasi Modul 4.
//!
//! Memindai direktori aset citra drone (baku `./assets`), menjalankan isolasi kanopi
//! terintegrasi Modul 4 serta pipeline analitik lengkap Modul 6 (M6.1 s/d M6.7),
//! merender panel komparatif 2x3 + masker individual di `./experiment_results/`,
//! mengekspor ringkasan CSV, dan mencetak tabel ringkasan ke konsol.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use vegetation_condition::{
    analyze_vegetation_scene, discover_image_assets, generate_multipanel_visualization,
    load_raw_image, resolve_canopy_from_source, write_condition_png, write_mask_png,
    write_summary_csv, AnalysisInput, CanopyFilterConfig, CanopyMaskSource, ExperimentSummaryRow,
    MaskPngSpec, PipelineConfig, PluginError, VegetationAnalysisOutput, DEFAULT_MODULE4_METHOD,
    DEFAULT_MODULE4_THRESHOLD,
};

/// Opsi konfigurasi CLI yang diparsing dari argumen baris perintah eksperimen.
#[derive(Debug, Clone)]
struct ExperimentArgs {
    images_dir: PathBuf,
    output_dir: PathBuf,
    mask_source: CanopyMaskSource,
}

/// Hasil pemrosesan satu citra drone pada pipeline eksperimen.
#[derive(Debug, Clone)]
struct ProcessedAsset {
    row: ExperimentSummaryRow,
    log_block: String,
}

/// Mengambil nilai string tepat setelah flag tertentu pada argumen CLI.
///
/// # Arguments
/// * `args` - Irisan daftar argumen baris perintah.
/// * `flag` - Nama flag sasaran.
///
/// # Returns
/// `Some(&str)` apabila nilai flag tersedia.
fn flag_value<'a>(args: &'a [String], flag: &str) -> Option<&'a str> {
    args.iter()
        .position(|a| a == flag)
        .and_then(|i| args.get(i + 1))
        .map(String::as_str)
}

/// Membangun konfigurasi [`ExperimentArgs`] dari irisan argumen CLI secara murni.
///
/// Mendukung `--images <dir>`, `--out <dir>`, `--mask-source <auto|module4>`,
/// `--method <ExG|ExR|VARI>`, dan `--threshold <f64>`.
///
/// # Arguments
/// * `args` - Irisan daftar argumen baris perintah.
///
/// # Returns
/// Struktur [`ExperimentArgs`] yang tervalidasi.
///
/// # Errors
/// Mengembalikan [`PluginError::Value`] jika nilai `--mask-source` atau `--threshold` tidak valid.
fn parse_experiment_args(args: &[String]) -> Result<ExperimentArgs, PluginError> {
    let images_dir = PathBuf::from(flag_value(args, "--images").unwrap_or("assets"));
    let output_dir = PathBuf::from(flag_value(args, "--out").unwrap_or("experiment_results"));
    let source_mode = flag_value(args, "--mask-source").unwrap_or("auto");

    let mask_source = match source_mode {
        "auto" => CanopyMaskSource::AutoChromatic(CanopyFilterConfig::canonical()),
        "module4" => {
            let method = flag_value(args, "--method")
                .unwrap_or(DEFAULT_MODULE4_METHOD)
                .to_string();
            let threshold = match flag_value(args, "--threshold") {
                Some(raw) => raw.parse::<f64>().map_err(|_| {
                    PluginError::Value(format!("Invalid --threshold value: {raw:?}"))
                })?,
                None => {
                    rgb_vegetation::default_threshold(&method).unwrap_or(DEFAULT_MODULE4_THRESHOLD)
                }
            };
            CanopyMaskSource::Module4Index { method, threshold }
        }
        other => {
            return Err(PluginError::Value(format!(
                "Invalid --mask-source {other:?}; expected 'auto' or 'module4'"
            )));
        }
    };

    Ok(ExperimentArgs {
        images_dir,
        output_dir,
        mask_source,
    })
}

/// Memformat log rincian analitik serta artefak yang tersimpan dari satu citra.
///
/// # Arguments
/// * `output` - Referensi hasil analisis lengkap Modul 6.
/// * `panel_path` - Path berkas PNG multi-panel 2x3 yang telah disimpan.
///
/// # Returns
/// String laporan terformat siap cetak ke konsol.
fn format_asset_log(output: &VegetationAnalysisOutput, panel_path: &Path) -> String {
    format!(
        "  * Total Pixels:        {}\n  * Canopy Pixels (M4):  {} ({:.2}%)\n  * M4 Green Mean/Max:   {:.2} / {:.1}\n  * Mean VARI Index:     {:.4}\n  * Mean Canopy Hue:     {:.2} deg\n  * Condition Classes:   Vigorous: {:.2}% | Mod. Stress: {:.2}% | Sev. Stress: {:.2}%\n  * Foliar Yellowing:    {:.2}%\n  * Foliar Browning:     {:.2}%\n  * Saved Visual Panel:  {}",
        output.total_pixels,
        output.vegetation_pixels,
        output.vegetation_coverage_pct,
        output.module4_metrics.mean_green,
        output.module4_metrics.max_green,
        output.mean_vari,
        output.color_stats.mean_hue_deg,
        output.condition_stats.vigorous_pct,
        output.condition_stats.moderate_pct,
        output.condition_stats.severe_pct,
        output.yellowing_pct,
        output.browning_pct,
        panel_path.display()
    )
}

/// Memproses satu berkas citra drone melewati pipeline Modul 4 + Modul 6 dan menulis PNG keluarannya.
///
/// # Arguments
/// * `img_path` - Path berkas citra masukan.
/// * `args` - Referensi konfigurasi [`ExperimentArgs`].
///
/// # Returns
/// Struktur [`ProcessedAsset`] berisi baris ringkasan CSV dan blok log konsol.
///
/// # Errors
/// Mengembalikan [`PluginError`] apabila pemuatan citra, isolasi kanopi, analisis, atau penyimpanan PNG gagal.
fn process_single_asset(
    img_path: &Path,
    args: &ExperimentArgs,
) -> Result<ProcessedAsset, PluginError> {
    let image_name = img_path
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| img_path.to_string_lossy().into_owned());
    let stem = img_path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "sample".to_string());

    let raw_rgb = load_raw_image(img_path)?;
    let canopy = resolve_canopy_from_source(&raw_rgb, &args.mask_source)?;
    let cfg = PipelineConfig::canonical();
    let output = analyze_vegetation_scene(&AnalysisInput {
        image_name: &image_name,
        raw_rgb: &raw_rgb,
        canopy: &canopy,
        config: &cfg,
        bounds: None,
        aoi_ring: None,
        plot_requests: &[],
    })?;

    let panel_path = generate_multipanel_visualization(&output, &args.output_dir)?;
    write_condition_png(
        &output,
        &args.output_dir.join(format!("{stem}_condition_map.png")),
    )?;
    write_mask_png(
        &output.yellowing_mask,
        &MaskPngSpec {
            path: &args.output_dir.join(format!("{stem}_yellowing_mask.png")),
            tint: [240, 200, 40],
        },
    )?;
    write_mask_png(
        &output.browning_mask,
        &MaskPngSpec {
            path: &args.output_dir.join(format!("{stem}_browning_mask.png")),
            tint: [178, 84, 34],
        },
    )?;

    Ok(ProcessedAsset {
        row: ExperimentSummaryRow::from_output(&output),
        log_block: format_asset_log(&output, &panel_path),
    })
}

/// Memformat satu baris ringkasan tabel konsol eksperimen.
///
/// # Arguments
/// * `row` - Referensi baris [`ExperimentSummaryRow`].
///
/// # Returns
/// Baris teks tabel terformat rata kolom.
fn format_summary_table_row(row: &ExperimentSummaryRow) -> String {
    format!(
        "{:<18} | {:>9.2}% | {:>10.4} | {:>8.1}d | {:>10.1}% | {:>9.1}% | {:>9.1}% | {:>8.1}% | {:>7.1}%",
        row.image_name,
        row.vegetation_coverage_pct,
        row.mean_vari,
        row.mean_hue_deg,
        row.vigorous_pct,
        row.moderate_stress_pct,
        row.severe_stress_pct,
        row.yellowing_pct,
        row.browning_pct
    )
}

/// Menjalankan seluruh tahapan eksperimen batch secara deklaratif dan mencetak ringkasannya.
///
/// # Arguments
/// * `args` - Referensi konfigurasi [`ExperimentArgs`].
///
/// # Returns
/// `Ok(())` bila seluruh citra diproses dan CSV ringkasan berhasil diekspor.
///
/// # Errors
/// Mengembalikan [`PluginError`] jika tidak ada citra ditemukan atau terdapat galat pemrosesan.
fn run_batch(args: &ExperimentArgs) -> Result<(), PluginError> {
    println!("\n================================================================================");
    println!(" LAMBDASZ AERIAL ANALYTICS PLATFORM - MODULE 6 EXPERIMENTAL SUITE (PURE RUST)");
    println!(" Quantitative RGB Vegetation Condition Analysis | Integrated with Module 4");
    println!("================================================================================\n");

    let image_paths = discover_image_assets(&args.images_dir);
    if image_paths.is_empty() {
        return Err(PluginError::FileNotFound(format!(
            "No valid aerial image assets discovered in '{}'",
            args.images_dir.display()
        )));
    }

    println!("Discovered {} aerial image asset(s):", image_paths.len());
    image_paths
        .iter()
        .enumerate()
        .for_each(|(idx, p)| println!("  [{}] {}", idx + 1, p.display()));

    let processed: Vec<ProcessedAsset> = image_paths
        .iter()
        .enumerate()
        .map(|(idx, path)| {
            println!(
                "\nProcessing [{}/{}]: {} ...",
                idx + 1,
                image_paths.len(),
                path.display()
            );
            process_single_asset(path, args).inspect(|item| println!("{}", item.log_block))
        })
        .collect::<Result<Vec<_>, _>>()?;

    let rows: Vec<ExperimentSummaryRow> = processed.iter().map(|p| p.row.clone()).collect();
    let csv_path = args.output_dir.join("module6_experiment_summary.csv");
    write_summary_csv(&rows, &csv_path)?;

    let header = format!(
        "{:<18} | {:<10} | {:<10} | {:<9} | {:<11} | {:<10} | {:<10} | {:<9} | {:<8}",
        "Image Name",
        "Veg Cov %",
        "Mean VARI",
        "Mean Hue",
        "Vigorous %",
        "Mod Str %",
        "Sev Str %",
        "Yellow %",
        "Brown %"
    );
    let separator = "-".repeat(header.len());
    println!("\n{separator}\n{header}\n{separator}");
    rows.iter()
        .for_each(|row| println!("{}", format_summary_table_row(row)));
    println!("{separator}");
    println!("Summary CSV written to: {}", csv_path.display());

    Ok(())
}

/// Titik masuk eksekusi binary `experiment`.
fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match parse_experiment_args(&args).and_then(|cfg| run_batch(&cfg)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("Experiment execution failed: {err}");
            ExitCode::FAILURE
        }
    }
}
