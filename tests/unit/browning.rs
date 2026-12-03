use vegetation_condition::{detect_browning, BrowningFilter};

use crate::common::{mask, rgb, view};

#[test]
fn background_pixels_never_register_as_browning() {
    let img = rgb((2, 1), vec![[0.8, 0.2, 0.1], [0.8, 0.2, 0.1]]);
    let canopy = mask((2, 1), vec![0, 0]);
    let (out, pct) = detect_browning(&view(&img, &canopy), &BrowningFilter::canonical());
    assert_eq!(out.data, vec![0, 0]);
    assert_eq!(pct, 0.0);
}
