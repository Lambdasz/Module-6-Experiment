use serde_json::json;
use vegetation_condition::parse_plot_requests;

#[test]
fn parse_plots_rejects_degenerate_polygon() {
    let broken = json!({ "plots": "[{\"plot_id\":\"P1\",\"polygon\":[[0,0]]}]" });
    assert!(parse_plot_requests(&broken).is_err());
}
