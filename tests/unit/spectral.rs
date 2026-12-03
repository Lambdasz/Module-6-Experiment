use vegetation_condition::{analyze_color_characteristics, ColorStats};

use crate::common::{mask, rgb};

#[test]
fn population_std_matches_two_canopy_pixels() {
    let img = rgb((2, 1), vec![[0.0, 0.2, 0.0], [0.0, 0.4, 0.0]]);
    let canopy = mask((2, 1), vec![1, 1]);
    let stats = analyze_color_characteristics(&img, &canopy);
    assert!((stats.mean_g - 0.3).abs() < 1e-9);
    assert!((stats.std_g - 0.1).abs() < 1e-9);
}

#[test]
fn empty_canopy_returns_zero_color_stats() {
    let img = rgb((1, 1), vec![[0.5, 0.5, 0.5]]);
    let canopy = mask((1, 1), vec![0]);
    assert_eq!(
        analyze_color_characteristics(&img, &canopy),
        ColorStats::zeros()
    );
}
