//! Pembangun dokumen GeoJSON `FeatureCollection` murni bagi lapisan zonasi grid dan plot kondisi.
//!
//! Seluruh struktur JSON dirakit secara deklaratif melalui iterator tanpa mutasi `Map` maupun `Vec`.

use serde_json::{json, Value};

use crate::types::{GridCell, PlotResult, RasterExtent};
use crate::zonation::cell_dominant;

/// Membulatkan bilangan titik kambang `f64` hingga 6 angka di belakang koma apabila bernilai berhingga.
///
/// # Arguments
/// * `value` - Nilai `f64` yang akan dibulatkan.
///
/// # Returns
/// Nilai terbulatkan enam desimal, atau nilai asli jika tak berhingga/`NaN`.
///
/// # Examples
/// ```
/// use vegetation_condition::geojson::round6;
///
/// assert_eq!(round6(0.123456789), 0.123457);
/// ```
pub fn round6(value: f64) -> f64 {
    if value.is_finite() {
        (value * 1_000_000.0).round() / 1_000_000.0
    } else {
        value
    }
}

/// Menghitung persentase pembagian aman `numerator / denominator * 100.0`.
///
/// # Arguments
/// * `numerator` - Nilai pembilang `usize`.
/// * `denominator` - Nilai penyebut `usize`.
///
/// # Returns
/// Persentase dibulatkan 6 desimal, atau `0.0` ketika penyebut nol.
///
/// # Examples
/// ```
/// use vegetation_condition::geojson::round6;
///
/// assert_eq!(round6(25.0), 25.0);
/// ```
fn safe_pct_round6(numerator: usize, denominator: usize) -> f64 {
    if denominator == 0 {
        0.0
    } else {
        round6((numerator as f64 / denominator as f64) * 100.0)
    }
}

/// Membangun cincin poligon tertutup GeoJSON dalam koordinat WGS84 dari satu [`GridCell`].
///
/// # Arguments
/// * `cell` - Referensi sel grid zonasi.
/// * `extent` - Konteks batas spasial dan ukuran citra ([`RasterExtent`]).
///
/// # Returns
/// Larik simpul tertutup `[lon, lat]` berjumlah lima titik.
///
/// # Examples
/// ```
/// use vegetation_condition::geojson::zonation_geojson;
/// use vegetation_condition::types::{GeoBounds, GridCell, RasterExtent};
///
/// let extent = RasterExtent { bounds: GeoBounds([0.0, 0.0, 4.0, 4.0]), width: 4, height: 4 };
/// let cell = GridCell {
///     row: 0, col: 0, x0: 0, y0: 0, x1: 2, y1: 2,
///     canopy_pixels: 4, total_pixels: 4, vigorous: 4, moderate: 0, severe: 0,
/// };
/// let fc = zonation_geojson(&[cell], &extent);
/// assert_eq!(fc["features"][0]["geometry"]["coordinates"][0].as_array().map(|a| a.len()), Some(5));
/// ```
fn cell_ring(cell: &GridCell, extent: &RasterExtent) -> Vec<Vec<f64>> {
    let [min_lon, min_lat, max_lon, max_lat] = extent.bounds.as_array();
    let lon_at = |x: usize| min_lon + (max_lon - min_lon) * (x as f64 / extent.width as f64);
    let lat_at = |y: usize| max_lat - (max_lat - min_lat) * (y as f64 / extent.height as f64);
    [
        (lon_at(cell.x0), lat_at(cell.y0)),
        (lon_at(cell.x1), lat_at(cell.y0)),
        (lon_at(cell.x1), lat_at(cell.y1)),
        (lon_at(cell.x0), lat_at(cell.y1)),
        (lon_at(cell.x0), lat_at(cell.y0)),
    ]
    .into_iter()
    .map(|(lon, lat)| vec![lon, lat])
    .collect()
}

/// Membangun GeoJSON `FeatureCollection` dari sel-sel zonasi kondisi kanopi (Submodul M6.6).
///
/// # Arguments
/// * `cells` - Irisan daftar sel zonasi [`GridCell`].
/// * `extent` - Konteks batas geografis dan dimensi citra raster ([`RasterExtent`]).
///
/// # Returns
/// Nilai [`serde_json::Value`] berformat standar GeoJSON `FeatureCollection`.
///
/// # Examples
/// ```
/// use vegetation_condition::geojson::zonation_geojson;
/// use vegetation_condition::types::{GeoBounds, GridCell, RasterExtent};
///
/// let cell = GridCell {
///     row: 0, col: 0, x0: 0, y0: 0, x1: 2, y1: 2,
///     canopy_pixels: 4, total_pixels: 4, vigorous: 1, moderate: 3, severe: 0,
/// };
/// let extent = RasterExtent { bounds: GeoBounds([0.0, 0.0, 2.0, 2.0]), width: 2, height: 2 };
/// let fc = zonation_geojson(&[cell], &extent);
/// assert_eq!(fc["type"], "FeatureCollection");
/// assert_eq!(fc["features"][0]["properties"]["dominant_condition"], "moderate_stress");
/// ```
pub fn zonation_geojson(cells: &[GridCell], extent: &RasterExtent) -> Value {
    let features: Vec<Value> = cells
        .iter()
        .map(|cell| {
            let (dominant, share) = cell_dominant(cell);
            json!({
                "type": "Feature",
                "geometry": { "type": "Polygon", "coordinates": [cell_ring(cell, extent)] },
                "properties": {
                    "cell_id": format!("r{}c{}", cell.row + 1, cell.col + 1),
                    "row": cell.row,
                    "col": cell.col,
                    "total_pixels": cell.total_pixels,
                    "canopy_pixels": cell.canopy_pixels,
                    "canopy_pct": safe_pct_round6(cell.canopy_pixels, cell.total_pixels),
                    "vigorous_pct": safe_pct_round6(cell.vigorous, cell.canopy_pixels),
                    "moderate_stress_pct": safe_pct_round6(cell.moderate, cell.canopy_pixels),
                    "severe_stress_pct": safe_pct_round6(cell.severe, cell.canopy_pixels),
                    "dominant_condition": dominant,
                    "dominant_pct": round6(share),
                }
            })
        })
        .collect();
    json!({ "type": "FeatureCollection", "features": features })
}

/// Menutup cincin poligon GeoJSON secara murni tanpa mutasi vektor apabila simpul awal dan akhir belum identik.
///
/// # Arguments
/// * `ring` - Irisan titik simpul `(lon, lat)`.
///
/// # Returns
/// Vektor koordinat tertutup `[[lon, lat], ...]`.
///
/// # Examples
/// ```
/// use vegetation_condition::geojson::plots_geojson;
/// use vegetation_condition::types::PlotResult;
///
/// let plot = PlotResult {
///     plot_id: "A".into(), canopy_pixels: 4, total_pixels: 4, mean_vari: 0.3,
///     vigorous_pct: 100.0, moderate_pct: 0.0, severe_pct: 0.0, dominant_condition: "vigorous".into(),
/// };
/// let fc = plots_geojson(&[plot], &[("A".into(), vec![(0.0, 0.0), (1.0, 0.0), (1.0, 1.0)])]);
/// assert_eq!(fc["features"][0]["geometry"]["coordinates"][0].as_array().map(|a| a.len()), Some(4));
/// ```
fn closed_geojson_ring(ring: &[(f64, f64)]) -> Vec<Vec<f64>> {
    let base: Vec<Vec<f64>> = ring.iter().map(|&(lon, lat)| vec![lon, lat]).collect();
    let needs_closing = base
        .first()
        .zip(base.last())
        .is_some_and(|(first, last)| first != last);
    if needs_closing {
        base.iter().cloned().chain(base.first().cloned()).collect()
    } else {
        base
    }
}

/// Membangun GeoJSON `FeatureCollection` hasil perbandingan kondisi antar-plot (Submodul M6.7).
///
/// # Arguments
/// * `plots` - Irisan daftar hasil evaluasi [`PlotResult`].
/// * `rings` - Irisan pasangan `(plot_id, polygon_ring)` koordinat WGS84 tiap plot.
///
/// # Returns
/// Nilai [`serde_json::Value`] berformat GeoJSON `FeatureCollection`.
///
/// # Examples
/// ```
/// use vegetation_condition::geojson::plots_geojson;
/// use vegetation_condition::types::PlotResult;
///
/// let plot = PlotResult {
///     plot_id: "P1".into(), canopy_pixels: 10, total_pixels: 12, mean_vari: 0.28,
///     vigorous_pct: 70.0, moderate_pct: 20.0, severe_pct: 10.0, dominant_condition: "vigorous".into(),
/// };
/// let rings = vec![("P1".into(), vec![(0.0, 0.0), (1.0, 0.0), (1.0, 1.0)])];
/// let fc = plots_geojson(&[plot], &rings);
/// assert_eq!(fc["type"], "FeatureCollection");
/// assert_eq!(fc["features"][0]["properties"]["plot_id"], "P1");
/// ```
pub fn plots_geojson(plots: &[PlotResult], rings: &[(String, Vec<(f64, f64)>)]) -> Value {
    let features: Vec<Value> = plots
        .iter()
        .map(|plot| {
            let ring = rings
                .iter()
                .find(|(id, _)| id == &plot.plot_id)
                .map(|(_, r)| r.as_slice())
                .unwrap_or(&[]);
            json!({
                "type": "Feature",
                "geometry": { "type": "Polygon", "coordinates": [closed_geojson_ring(ring)] },
                "properties": {
                    "plot_id": plot.plot_id,
                    "total_pixels": plot.total_pixels,
                    "canopy_pixels": plot.canopy_pixels,
                    "mean_vari": round6(plot.mean_vari),
                    "vigorous_pct": round6(plot.vigorous_pct),
                    "moderate_stress_pct": round6(plot.moderate_pct),
                    "severe_stress_pct": round6(plot.severe_pct),
                    "dominant_condition": plot.dominant_condition,
                }
            })
        })
        .collect();
    json!({ "type": "FeatureCollection", "features": features })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::GeoBounds;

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
}
