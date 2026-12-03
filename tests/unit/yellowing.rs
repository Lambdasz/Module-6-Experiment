use vegetation_condition::{detect_yellowing, YellowingFilter};

use crate::common::{mask, rgb, view};

#[test]
fn graying_low_saturation_is_not_classified_as_yellowing() {
    let img = rgb((1, 1), vec![[0.5, 0.5, 0.49]]);
    let canopy = mask((1, 1), vec![1]);
    let (out, pct) = detect_yellowing(&view(&img, &canopy), &YellowingFilter::canonical());
    assert_eq!(out.data, vec![0]);
    assert_eq!(pct, 0.0);
}
