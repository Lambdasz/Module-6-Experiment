//! Resolusi georeferensi spasial (terintegrasi langsung dengan Modul 4) dan uji *point-in-polygon* fungsional.
//!
//! Modul ini mendelegasikan kalkulasi *Ground Sample Distance* (GSD) dan batas kotak WGS84
//! kepada fungsi-fungsi publik Modul 4 (`rgb_vegetation::calculate_gsd`,
//! `rgb_vegetation::calculate_gsd_from_hfov`, `rgb_vegetation::calculate_bounds_from_gps`,
//! serta `rgb_vegetation::calculate_bounds_from_geometry`), sekaligus menyediakan algoritma
//! *ray-casting* fungsional murni tanpa mutasi maupun iterasi imperatif.

use serde_json::Value;

use crate::constants::ASSUMED_HFOV_DEG;
use crate::error::{PluginError, Result};
use crate::types::{GeoBounds, GeoPoint, RasterExtent};

/// Mem-parsing override eksplisit `[min_lon, min_lat, max_lon, max_lat]` dari `parameters["image_bounds"]`.
///
/// # Arguments
/// * `parameters` - Nilai JSON objek `parameters` pada payload eksekusi.
///
/// # Returns
/// `Some(GeoBounds)` apabila `image_bounds` valid dan memenuhi `max_lon > min_lon` serta `max_lat > min_lat`.
///
/// # Examples
/// ```
/// use serde_json::json;
/// use vegetation_condition::georef::parse_bounds_override;
/// use vegetation_condition::types::GeoBounds;
///
/// let params = json!({ "image_bounds": "[115.0, 29.0, 116.0, 30.0]" });
/// assert_eq!(parse_bounds_override(&params), Some(GeoBounds([115.0, 29.0, 116.0, 30.0])));
/// ```
pub fn parse_bounds_override(parameters: &Value) -> Option<GeoBounds> {
    let raw = &parameters["image_bounds"];
    let parsed = match raw {
        Value::Array(_) => raw.clone(),
        Value::String(text) if !text.trim().is_empty() => {
            serde_json::from_str::<Value>(text).ok()?
        }
        _ => return None,
    };
    let values: Vec<f64> = parsed
        .as_array()?
        .iter()
        .filter_map(Value::as_f64)
        .collect();
    if values.len() == 4
        && values.iter().all(|v| v.is_finite())
        && values[2] > values[0]
        && values[3] > values[1]
    {
        Some(GeoBounds([values[0], values[1], values[2], values[3]]))
    } else {
        None
    }
}

/// Mengekstrak cincin poligon luar AOI dalam pasangan koordinat `(lon, lat)` dari payload.
///
/// # Arguments
/// * `payload` - Referensi objek JSON payload eksekusi.
///
/// # Returns
/// `Some(Vec<(f64, f64)>)` apabila terdapat minimal 3 simpul koordinat valid pada `aoi.geometry`.
///
/// # Examples
/// ```
/// use serde_json::json;
/// use vegetation_condition::georef::aoi_ring;
///
/// let payload = json!({
///     "aoi": { "type": "geojson_polygon", "geometry": { "type": "Polygon", "coordinates": [[[0.0, 0.0], [1.0, 0.0], [1.0, 1.0]]] } }
/// });
/// assert_eq!(aoi_ring(&payload).map(|r| r.len()), Some(3));
/// ```
pub fn aoi_ring(payload: &Value) -> Option<Vec<(f64, f64)>> {
    let ring = payload["aoi"]["geometry"]["coordinates"]
        .as_array()?
        .first()?
        .as_array()?;
    let points: Vec<(f64, f64)> = ring
        .iter()
        .filter_map(|pt| {
            let pair = pt.as_array()?;
            Some((pair.first()?.as_f64()?, pair.get(1)?.as_f64()?))
        })
        .collect();
    (points.len() >= 3).then_some(points)
}

/// Menghitung [`GeoBounds`] dari geometri GeoJSON Polygon melalui fungsi Modul 4 `rgb_vegetation::calculate_bounds_from_geometry`.
///
/// # Arguments
/// * `geometry` - Nilai JSON objek geometri GeoJSON.
///
/// # Returns
/// [`GeoBounds`] `[min_lon, min_lat, max_lon, max_lat]`.
///
/// # Errors
/// Mengembalikan [`PluginError::Value`] jika struktur koordinat poligon tidak valid.
///
/// # Examples
/// ```
/// use serde_json::json;
/// use vegetation_condition::georef::bounds_from_geometry;
/// use vegetation_condition::types::GeoBounds;
///
/// let geom = json!({ "type": "Polygon", "coordinates": [[[1.0, 2.0], [3.0, 0.5], [2.0, 4.0]]] });
/// let bounds = bounds_from_geometry(&geom)?;
/// assert_eq!(bounds, GeoBounds([1.0, 0.5, 3.0, 4.0]));
/// # Ok::<(), vegetation_condition::error::PluginError>(())
/// ```
pub fn bounds_from_geometry(geometry: &Value) -> Result<GeoBounds> {
    rgb_vegetation::calculate_bounds_from_geometry(geometry)
        .map_err(PluginError::from_module4)
        .and_then(|vals| {
            if vals.len() == 4 {
                Ok(GeoBounds([vals[0], vals[1], vals[2], vals[3]]))
            } else {
                Err(PluginError::Value("Invalid bounds vector length".into()))
            }
        })
}

/// Menghitung *Ground Sample Distance* (meter/piksel) melalui `rgb_vegetation::calculate_gsd` atau `calculate_gsd_from_hfov`.
///
/// Menggunakan [`rgb_vegetation::calculate_gsd`] apabila metadata `focal_length_35mm > 0`,
/// serta melakukan fallback ke [`rgb_vegetation::calculate_gsd_from_hfov`] (HFOV $60^\circ$) bila absen.
///
/// # Arguments
/// * `metadata` - Objek JSON `target.metadata` yang memuat ketinggian terbang drone.
/// * `image_dims` - Pasangan dimensi citra `(width_px, height_px)`.
///
/// # Returns
/// `Some(gsd_m_per_px)` apabila ketinggian dan dimensi citra bernilai positif.
///
/// # Examples
/// ```
/// use serde_json::json;
/// use vegetation_condition::georef::resolve_gsd;
///
/// let meta = json!({ "relative_altitude": 100.0, "focal_length_35mm": 24.0 });
/// assert!(resolve_gsd(&meta, (4000, 3000)).is_some());
/// ```
pub fn resolve_gsd(metadata: &Value, image_dims: (usize, usize)) -> Option<f64> {
    let (width_px, height_px) = image_dims;
    let altitude = metadata["relative_altitude"]
        .as_f64()
        .or_else(|| metadata["altitude"].as_f64())?;
    if !altitude.is_finite() || altitude <= 0.0 || width_px == 0 || height_px == 0 {
        return None;
    }

    let gsd = match metadata["focal_length_35mm"].as_f64() {
        Some(focal) if focal.is_finite() && focal > 0.0 => {
            rgb_vegetation::calculate_gsd(altitude, focal, width_px, height_px)
        }
        _ => rgb_vegetation::calculate_gsd_from_hfov(altitude, ASSUMED_HFOV_DEG, width_px),
    };
    (gsd.is_finite() && gsd > 0.0).then_some(gsd)
}

/// Menghitung kotak batas WGS84 citra dari titik pusat GPS dan GSD melalui `rgb_vegetation::calculate_bounds_from_gps`.
///
/// # Arguments
/// * `metadata` - Objek JSON `target.metadata` berisi `gps.lat`, `gps.lon`, dan ketinggian.
/// * `image_dims` - Pasangan dimensi citra `(width_px, height_px)`.
///
/// # Returns
/// `Some(GeoBounds)` apabila koordinat GPS dan ketinggian tersedia serta valid.
///
/// # Examples
/// ```
/// use serde_json::json;
/// use vegetation_condition::georef::bounds_from_gps_metadata;
///
/// let meta = json!({ "gps": { "lat": 0.0, "lon": 100.0 }, "relative_altitude": 100.0 });
/// let b = bounds_from_gps_metadata(&meta, (4000, 3000));
/// assert!(b.is_some());
/// ```
pub fn bounds_from_gps_metadata(metadata: &Value, image_dims: (usize, usize)) -> Option<GeoBounds> {
    let gsd = resolve_gsd(metadata, image_dims)?;
    let lat = metadata["gps"]["lat"].as_f64()?;
    let lon = metadata["gps"]["lon"].as_f64()?;
    if !lat.is_finite() || !lon.is_finite() {
        return None;
    }
    let bounds =
        rgb_vegetation::calculate_bounds_from_gps(lat, lon, gsd, image_dims.0, image_dims.1);
    if bounds.len() == 4 && bounds.iter().all(|v| v.is_finite()) {
        Some(GeoBounds([bounds[0], bounds[1], bounds[2], bounds[3]]))
    } else {
        None
    }
}

/// Mengekstrak batas georeferensi dari objek AOI (poligon GeoJSON maupun larik bbox 4 angka).
///
/// # Arguments
/// * `payload` - Referensi payload eksekusi JSON.
///
/// # Returns
/// `Some(GeoBounds)` apabila AOI valid tersedia pada payload.
///
/// # Examples
/// ```
/// use serde_json::json;
/// use vegetation_condition::georef::bounds_from_aoi;
///
/// let payload = json!({ "aoi": { "geometry": { "coordinates": [1.0, 2.0, 3.0, 4.0] } } });
/// assert!(bounds_from_aoi(&payload).is_some());
/// ```
pub fn bounds_from_aoi(payload: &Value) -> Option<GeoBounds> {
    let geometry = &payload["aoi"]["geometry"];
    if let Ok(bounds) = bounds_from_geometry(geometry) {
        return Some(bounds);
    }
    let bbox = geometry["coordinates"].as_array()?;
    let values: Vec<f64> = bbox.iter().filter_map(Value::as_f64).collect();
    if values.len() == 4 && values.iter().all(|v| v.is_finite()) {
        Some(GeoBounds([values[0], values[1], values[2], values[3]]))
    } else {
        None
    }
}

/// Menentukan batas georeferensi citra berdasarkan prioritas: `image_bounds` override, AOI, lalu GPS + GSD Modul 4.
///
/// # Arguments
/// * `payload` - Referensi payload eksekusi JSON lengkap.
/// * `image_dims` - Pasangan dimensi citra `(width_px, height_px)`.
///
/// # Returns
/// `Some(GeoBounds)` jika sumber georeferensi valid ditemukan, atau `None` bila citra tidak bergeoreferensi.
///
/// # Examples
/// ```
/// use serde_json::json;
/// use vegetation_condition::georef::resolve_bounds;
/// use vegetation_condition::types::GeoBounds;
///
/// let payload = json!({
///     "parameters": { "image_bounds": [10.0, 20.0, 11.0, 21.0] },
///     "target": { "metadata": {} }
/// });
/// assert_eq!(resolve_bounds(&payload, (100, 100)), Some(GeoBounds([10.0, 20.0, 11.0, 21.0])));
/// ```
pub fn resolve_bounds(payload: &Value, image_dims: (usize, usize)) -> Option<GeoBounds> {
    parse_bounds_override(&payload["parameters"])
        .or_else(|| bounds_from_aoi(payload))
        .or_else(|| bounds_from_gps_metadata(&payload["target"]["metadata"], image_dims))
}

/// Menguji apakah satu titik koordinat berada di dalam poligon melalui algoritma *ray-casting* fungsional murni.
///
/// Menggunakan pasangan iterator simpul berturutan (`zip` dengan `cycle().skip(n - 1)`)
/// serta operasi `.fold()` secara deklaratif murni tanpa perubahan keadaan internal.
///
/// # Arguments
/// * `point` - Titik uji geografis [`GeoPoint`].
/// * `ring` - Irisan daftar titik simpul poligon `(lon, lat)`.
///
/// # Returns
/// `true` apabila titik terletak di dalam interior poligon.
///
/// # Examples
/// ```
/// use vegetation_condition::georef::point_in_polygon;
/// use vegetation_condition::types::GeoPoint;
///
/// let square = [(0.0, 0.0), (2.0, 0.0), (2.0, 2.0), (0.0, 2.0)];
/// assert!(point_in_polygon(GeoPoint { lon: 1.0, lat: 1.0 }, &square));
/// assert!(!point_in_polygon(GeoPoint { lon: 3.0, lat: 1.0 }, &square));
/// ```
pub fn point_in_polygon(point: GeoPoint, ring: &[(f64, f64)]) -> bool {
    if ring.len() < 3 {
        return false;
    }
    ring.iter()
        .zip(ring.iter().cycle().skip(ring.len().saturating_sub(1)))
        .fold(false, |inside, (&(xi, yi), &(xj, yj))| {
            let intersects = ((yi > point.lat) != (yj > point.lat))
                && (point.lon < (xj - xi) * (point.lat - yi) / (yj - yi) + xi);
            if intersects {
                !inside
            } else {
                inside
            }
        })
}

/// Memetakan satu indeks piksel 2D `(x, y)` menjadi titik tengah geografis [`GeoPoint`].
///
/// # Arguments
/// * `extent` - Konteks batas spasial dan dimensi raster ([`RasterExtent`]).
/// * `coord` - Koordinat piksel `(x, y)`.
///
/// # Returns
/// Titik koordinat geografis [`GeoPoint`] pada pusat piksel tersebut.
///
/// # Examples
/// ```
/// use vegetation_condition::georef::point_in_polygon;
/// use vegetation_condition::types::GeoPoint;
///
/// let tri = [(0.0, 0.0), (4.0, 0.0), (0.0, 4.0)];
/// assert!(point_in_polygon(GeoPoint { lon: 1.0, lat: 1.0 }, &tri));
/// ```
fn pixel_center_geo(extent: &RasterExtent, coord: (usize, usize)) -> GeoPoint {
    let [min_lon, min_lat, max_lon, max_lat] = extent.bounds.as_array();
    let (x, y) = coord;
    GeoPoint {
        lon: min_lon + (max_lon - min_lon) * ((x as f64 + 0.5) / extent.width as f64),
        lat: max_lat - (max_lat - min_lat) * ((y as f64 + 0.5) / extent.height as f64),
    }
}

/// Membangun mask boolean selektor piksel berurutan *row-major* yang jatuh di dalam suatu poligon geografis.
///
/// Memanfaatkan produk Kartesius murni `(0..height).flat_map(|y| (0..width).map(...))`
/// tanpa iterasi imperatif atau mutasi vektor.
///
/// # Arguments
/// * `extent` - Batas geografis dan dimensi citra raster ([`RasterExtent`]).
/// * `ring` - Simpul poligon `(lon, lat)` pada sistem koordinat WGS84.
///
/// # Returns
/// Vektor `Vec<bool>` sepanjang `width * height`.
///
/// # Examples
/// ```
/// use vegetation_condition::georef::polygon_pixel_mask;
/// use vegetation_condition::types::{GeoBounds, RasterExtent};
///
/// let extent = RasterExtent { bounds: GeoBounds([0.0, 0.0, 4.0, 4.0]), width: 4, height: 4 };
/// let ring = [(0.0, 0.0), (2.0, 0.0), (2.0, 2.0), (0.0, 2.0)];
/// let keep = polygon_pixel_mask(&extent, &ring);
/// assert_eq!(keep.iter().filter(|&&k| k).count(), 4);
/// ```
pub fn polygon_pixel_mask(extent: &RasterExtent, ring: &[(f64, f64)]) -> Vec<bool> {
    if extent.width == 0 || extent.height == 0 {
        return Vec::new();
    }
    (0..extent.height)
        .flat_map(|y| {
            (0..extent.width).map(move |x| point_in_polygon(pixel_center_geo(extent, (x, y)), ring))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn gsd_falls_back_to_hfov_when_focal_absent() {
        let meta = json!({ "relative_altitude": 100.0 });
        let gsd = resolve_gsd(&meta, (4000, 3000));
        let expected = rgb_vegetation::calculate_gsd_from_hfov(100.0, ASSUMED_HFOV_DEG, 4000);
        assert!((gsd.unwrap_or_default() - expected).abs() < 1e-12);
    }

    #[test]
    fn gsd_uses_focal_length_when_present() {
        let meta = json!({ "relative_altitude": 100.0, "focal_length_35mm": 24.0 });
        let gsd = resolve_gsd(&meta, (4000, 3000));
        let expected = rgb_vegetation::calculate_gsd(100.0, 24.0, 4000, 3000);
        assert!((gsd.unwrap_or_default() - expected).abs() < 1e-12);
    }
}
