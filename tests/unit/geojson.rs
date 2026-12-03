use vegetation_condition::{
    plots_geojson, zonation_geojson, GeoBounds, GridCell, PlotResult, RasterExtent,
};

#[test]
fn zonation_geojson_emits_expected_cell_properties() {
    let cell = GridCell {
        row: 0,
        col: 1,
        x0: 2,
        y0: 0,
        x1: 4,
        y1: 2,
        canopy_pixels: 4,
        total_pixels: 4,
        vigorous: 3,
        moderate: 1,
        severe: 0,
    };
    let extent = RasterExtent {
        bounds: GeoBounds([10.0, 20.0, 14.0, 24.0]),
        width: 4,
        height: 4,
    };
    let fc = zonation_geojson(&[cell], &extent);
    assert_eq!(fc["features"][0]["properties"]["cell_id"], "r1c2");
    assert_eq!(
        fc["features"][0]["properties"]["dominant_condition"],
        "vigorous"
    );
}

#[test]
fn plots_geojson_closes_open_rings() {
    let plot = PlotResult {
        plot_id: "A".into(),
        canopy_pixels: 10,
        total_pixels: 20,
        mean_vari: 0.25,
        vigorous_pct: 60.0,
        moderate_pct: 30.0,
        severe_pct: 10.0,
        dominant_condition: "vigorous".into(),
    };
    let fc = plots_geojson(
        &[plot],
        &[("A".into(), vec![(0.0, 0.0), (1.0, 0.0), (1.0, 1.0)])],
    );
    let ring = fc["features"][0]["geometry"]["coordinates"][0]
        .as_array()
        .unwrap();
    assert_eq!(ring.len(), 4);
    assert_eq!(ring.first(), ring.last());
}
