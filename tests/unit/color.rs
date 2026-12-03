use vegetation_condition::{pixel_vari, rgb_to_hsl};

#[test]
fn hsl_matches_primary_green_and_achromatic_gray() {
    let green = rgb_to_hsl(&[0.0, 1.0, 0.0]);
    assert!((green.hue_deg - 120.0).abs() < 1e-6);
    let gray = rgb_to_hsl(&[0.5, 0.5, 0.5]);
    assert_eq!((gray.hue_deg, gray.saturation), (0.0, 0.0));
}

#[test]
fn vari_handles_zero_pixel_safely() {
    let score = pixel_vari(&[0.0, 0.0, 0.0]);
    assert!(score.is_finite());
    assert!((-1.0..=1.0).contains(&score));
}
