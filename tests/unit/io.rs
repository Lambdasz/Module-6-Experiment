use std::path::Path;

use vegetation_condition::{discover_image_assets, healthcheck_info};

#[test]
fn healthcheck_reports_healthy_rust_runtime() {
    let info = healthcheck_info();
    assert_eq!(info["status"], "healthy");
    assert_eq!(info["runtime"], "rust");
    assert_eq!(info["dependencies"]["rgb_vegetation"], "available");
}

#[test]
fn discover_assets_finds_sample_images_and_skips_results() {
    let assets = discover_image_assets(Path::new("."));
    assert!(assets.iter().any(|p| p.ends_with("IMG_SAMPLE_1.jpeg")));
    assert!(!assets
        .iter()
        .any(|p| p.to_string_lossy().contains("experiment_results")));
}
