#![deny(clippy::too_many_arguments)]
#![deny(clippy::correctness)]
#![deny(missing_docs)]

//! Titik masuk CLI plugin Module 2 (`main`) pada Module 6 RGB Vegetation Condition Analysis.
//!
//! Mendukung pemanggilan `--healthcheck` maupun eksekusi berbasis payload
//! `--input <payload.json> --output <result.json>`.

use std::process::ExitCode;

use vegetation_condition::{healthcheck_info, run_analysis};

const HELP: &str = "\
Module 6 - Pure Functional RGB Vegetation Condition Analysis Plugin

Usage:
    main --healthcheck                          Verify plugin readiness and dependencies
    main --input <payload.json> --output <result.json>
                                                Run vegetation condition analysis";

/// Mengambil nilai argumen CLI tepat setelah nama flag yang dicari.
///
/// # Arguments
/// * `args` - Irisan daftar argumen baris perintah.
/// * `flag` - Nama flag sasaran (misalnya `"--input"` atau `"--output"`).
///
/// # Returns
/// `Some(&str)` apabila flag dan nilai setelahnya tersedia.
fn flag_value<'a>(args: &'a [String], flag: &str) -> Option<&'a str> {
    args.iter()
        .position(|a| a == flag)
        .and_then(|i| args.get(i + 1))
        .map(String::as_str)
}

/// Menjalankan subperintah CLI plugin secara fungsional tanpa mutasi keadaan.
fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();

    if args.iter().any(|a| a == "--healthcheck") {
        println!("{}", healthcheck_info());
        return ExitCode::SUCCESS;
    }

    match (flag_value(&args, "--input"), flag_value(&args, "--output")) {
        (Some(input), Some(output)) => ExitCode::from(run_analysis(input, output) as u8),
        _ => {
            println!("{HELP}");
            ExitCode::FAILURE
        }
    }
}
