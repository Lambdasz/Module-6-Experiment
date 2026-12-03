use vegetation_condition::{
    detect_canopy_chromatic, detect_canopy_module4, CanopyFilterConfig, Module4MaskSpec,
};

use crate::common::rgb;

#[test]
fn chromatic_canopy_rejects_glare_and_shadow() {
    let img = rgb(
        (4, 1),
        vec![
            [0.2, 0.6, 0.2],
            [0.5, 0.5, 0.5],
            [0.99, 0.99, 0.99],
            [0.02, 0.02, 0.02],
        ],
    );
    let mask = detect_canopy_chromatic(&img, &CanopyFilterConfig::canonical());
    assert_eq!(mask.data, vec![1, 0, 0, 0]);
}

#[test]
fn module4_invalid_method_returns_plugin_error() {
    let raw = rgb_vegetation::RgbArray {
        width: 1,
        height: 1,
        pixels: vec![[10.0, 200.0, 10.0]],
    };
    let spec = Module4MaskSpec {
        method: "UNKNOWN".into(),
        threshold: 0.1,
    };
    assert!(detect_canopy_module4(&raw, &spec).is_err());
}
