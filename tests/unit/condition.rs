use vegetation_condition::{classify_vegetation_condition, ConditionThresholds, VariCanopyView};

use crate::common::mask;

#[test]
fn condition_split_respects_boundary_equality() {
    let grid = [0.25, 0.05, 0.049, 0.50];
    let canopy = mask((4, 1), vec![1, 1, 1, 0]);
    let view = VariCanopyView {
        vari_grid: &grid,
        canopy: &canopy,
    };
    let (classes, stats) = classify_vegetation_condition(&view, ConditionThresholds::canonical());
    assert_eq!(classes, vec![3, 2, 1, 0]);
    assert_eq!(stats.total_vegetation_pixels, 3);
}
