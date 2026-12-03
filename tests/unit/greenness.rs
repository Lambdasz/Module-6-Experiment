use vegetation_condition::{calculate_green_intensity, calculate_mean_canopy_vari};

use crate::common::{mask, rgb, view};

#[test]
fn mean_vari_returns_zero_when_canopy_empty() {
    let canopy = mask((2, 1), vec![0, 0]);
    assert_eq!(calculate_mean_canopy_vari(&[0.5, 0.8], &canopy), 0.0);
}

#[test]
fn green_intensity_rejects_unsupported_method() {
    let img = rgb((1, 1), vec![[0.2, 0.6, 0.1]]);
    let canopy = mask((1, 1), vec![1]);
    assert!(calculate_green_intensity(&view(&img, &canopy), "NDVI").is_err());
}
