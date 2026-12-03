use vegetation_condition::{
    analyze_vegetation_scene, AnalysisInput, GeoBounds, PipelineConfig, PlotRequest,
};

use crate::common::mask;

#[test]
fn pipeline_computes_aoi_and_plot_ranking() {
    let raw = rgb_vegetation::RgbArray {
        width: 4,
        height: 4,
        pixels: (0..16)
            .map(|i| {
                if i < 8 {
                    [20.0, 200.0, 20.0]
                } else {
                    [120.0, 140.0, 80.0]
                }
            })
            .collect(),
    };
    let canopy = mask((4, 4), vec![1; 16]);
    let cfg = PipelineConfig::canonical();
    let plots = vec![
        PlotRequest {
            plot_id: "top".into(),
            ring: vec![(0.0, 2.0), (4.0, 2.0), (4.0, 4.0), (0.0, 4.0)],
        },
        PlotRequest {
            plot_id: "bottom".into(),
            ring: vec![(0.0, 0.0), (4.0, 0.0), (4.0, 2.0), (0.0, 2.0)],
        },
    ];
    let out = analyze_vegetation_scene(&AnalysisInput {
        image_name: "grid.png",
        raw_rgb: &raw,
        canopy: &canopy,
        config: &cfg,
        bounds: Some(GeoBounds([0.0, 0.0, 4.0, 4.0])),
        aoi_ring: None,
        plot_requests: &plots,
    })
    .unwrap();

    assert_eq!(out.plots.len(), 2);
    assert_eq!(out.highest_plot_id.as_deref(), Some("top"));
    assert_eq!(out.lowest_plot_id.as_deref(), Some("bottom"));
    assert!(out.warnings.is_empty());
}
