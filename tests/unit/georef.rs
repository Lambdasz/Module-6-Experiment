use serde_json::json;
use vegetation_condition::{resolve_gsd, ASSUMED_HFOV_DEG};

#[test]
fn gsd_falls_back_to_hfov_when_focal_absent() {
    let meta = json!({ "relative_altitude": 100.0 });
    let gsd = resolve_gsd(&meta, (4000, 3000));
    let expected = rgb_vegetation::calculate_gsd_from_hfov(100.0, ASSUMED_HFOV_DEG, 4000);
    assert!((gsd.unwrap_or_default() - expected).abs() < 1e-12);
}

#[test]
fn gsd_uses_focal_length_when_present() {
    let meta = json!({ "relative_altitude": 100.0, "focal_length_35mm": 24.0 });
    let gsd = resolve_gsd(&meta, (4000, 3000));
    let expected = rgb_vegetation::calculate_gsd(100.0, 24.0, 4000, 3000);
    assert!((gsd.unwrap_or_default() - expected).abs() < 1e-12);
}
