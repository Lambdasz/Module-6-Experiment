//! Submodul M6.6 & M6.7: Zonasi Grid Spasial dan Evaluasi Kondisi Per-Plot Poligon.
//!
//! Membagi citra menjadi sel grid berdimensi `grid_size x grid_size` menggunakan produk
//! Kartesius murni serta akumulator *fold* *immutable*, sekaligus mengevaluasi dan memeringkat
//! kondisi kesehatan tiap plot poligon secara fungsional tanpa pengurutan *in-place*.

use std::cmp::Reverse;
use std::collections::BTreeMap;

use serde_json::Value;

use crate::condition::dominant_condition;
use crate::constants::MAX_GRID_SIZE;
use crate::error::{PluginError, Result};
use crate::types::{
    CanopyContext, ConditionAccumulator, ConditionStats, GridCell, GridCoord, GridSpec,
    PlotAccumulator, PlotQuery, PlotRequest, PlotResult,
};

/// Menghitung rentang indeks piksel `[awal, akhir)` pada suatu partisi grid satu dimensi.
///
/// # Arguments
/// * `total` - Panjang total dimensi citra (lebar atau tinggi dalam piksel).
/// * `parts` - Pasangan `(grid_size, index)` indeks partisi sel.
///
/// # Returns
/// Pasangan batas inklusif-eksklusif `(start, end)`.
///
/// # Examples
/// ```
/// use vegetation_condition::zonation::generate_zonation;
/// use vegetation_condition::types::{BinaryMask, CanopyContext};
///
/// let canopy = BinaryMask { width: 4, height: 4, data: vec![1; 16] };
/// let grid = vec![0.3; 16];
/// let classes = vec![3; 16];
/// let ctx = CanopyContext { canopy: &canopy, vari_grid: &grid, classes: &classes };
/// assert_eq!(generate_zonation(&ctx, 2).map(|c| c.len()), Ok(4));
/// ```
fn axis_bounds(total: usize, parts: (usize, usize)) -> (usize, usize) {
    let (grid_size, index) = parts;
    (index * total / grid_size, (index + 1) * total / grid_size)
}

/// Mengagregasikan satu sel zonasi grid menggunakan produk Kartesius piksel dan *fold*.
///
/// # Arguments
/// * `ctx` - Konteks kanopi dan grid kondisi ([`CanopyContext`]).
/// * `loc` - Pasangan spesifikasi grid dan koordinat sel `(GridSpec, GridCoord)`.
///
/// # Returns
/// Instans [`GridCell`] yang terisi lengkap tanpa mutasi.
///
/// # Examples
/// ```
/// use vegetation_condition::zonation::cell_dominant;
/// use vegetation_condition::types::GridCell;
///
/// let cell = GridCell {
///     row: 0, col: 0, x0: 0, y0: 0, x1: 2, y1: 2,
///     canopy_pixels: 4, total_pixels: 4, vigorous: 3, moderate: 1, severe: 0,
/// };
/// assert_eq!(cell_dominant(&cell).0, "vigorous");
/// ```
fn summarize_grid_cell(ctx: &CanopyContext<'_>, loc: (GridSpec, GridCoord)) -> GridCell {
    let (spec, coord) = loc;
    let (y0, y1) = axis_bounds(spec.height, (spec.grid_size, coord.row));
    let (x0, x1) = axis_bounds(spec.width, (spec.grid_size, coord.col));
    let total_pixels = (y1.saturating_sub(y0)) * (x1.saturating_sub(x0));

    let acc = (y0..y1)
        .flat_map(|y| (x0..x1).map(move |x| y * spec.width + x))
        .map(|idx| {
            (
                ctx.canopy.data.get(idx).copied().unwrap_or(0),
                ctx.classes.get(idx).copied().unwrap_or(0),
            )
        })
        .fold(ConditionAccumulator::default(), ConditionAccumulator::next);

    GridCell {
        row: coord.row,
        col: coord.col,
        x0,
        y0,
        x1,
        y1,
        canopy_pixels: acc.canopy,
        total_pixels,
        vigorous: acc.vigorous,
        moderate: acc.moderate,
        severe: acc.severe,
    }
}

/// Membagi citra menjadi `grid_size x grid_size` sel zonasi dan merangkum distribusi kelas tiap sel.
///
/// # Arguments
/// * `ctx` - Konteks kanopi, grid VARI, dan kelas kondisi ([`CanopyContext`]).
/// * `grid_size` - Jumlah partisi per sumbu dalam rentang `1..=64`.
///
/// # Returns
/// Daftar [`GridCell`] berjumlah `grid_size * grid_size`.
///
/// # Errors
/// Mengembalikan [`PluginError::Value`] jika `grid_size` berada di luar `1..=64` atau citra berdimensi nol.
///
/// # Examples
/// ```
/// use vegetation_condition::types::{BinaryMask, CanopyContext};
/// use vegetation_condition::zonation::generate_zonation;
///
/// let canopy = BinaryMask { width: 7, height: 5, data: vec![1; 35] };
/// let vari = vec![0.4; 35];
/// let classes = vec![3; 35];
/// let ctx = CanopyContext { canopy: &canopy, vari_grid: &vari, classes: &classes };
/// let cells = generate_zonation(&ctx, 3)?;
/// assert_eq!(cells.len(), 9);
/// assert_eq!(cells.iter().map(|c| c.total_pixels).sum::<usize>(), 35);
/// # Ok::<(), vegetation_condition::error::PluginError>(())
/// ```
pub fn generate_zonation(ctx: &CanopyContext<'_>, grid_size: usize) -> Result<Vec<GridCell>> {
    if grid_size == 0 || grid_size > MAX_GRID_SIZE {
        return Err(PluginError::Value(format!(
            "grid_size must be between 1 and {MAX_GRID_SIZE}, got {grid_size}"
        )));
    }
    if ctx.canopy.width == 0 || ctx.canopy.height == 0 {
        return Err(PluginError::Value("image has no pixels".into()));
    }
    let spec = GridSpec {
        width: ctx.canopy.width,
        height: ctx.canopy.height,
        grid_size,
    };
    Ok((0..grid_size)
        .flat_map(|row| (0..grid_size).map(move |col| GridCoord { row, col }))
        .map(|coord| summarize_grid_cell(ctx, (spec, coord)))
        .collect())
}

/// Menentukan kelas kondisi dominan dan persentase porsinya pada satu sel zonasi.
///
/// # Arguments
/// * `cell` - Referensi [`GridCell`].
///
/// # Returns
/// Pasangan `(nama_kelas_dominan, persentase_porsi)`.
///
/// # Examples
/// ```
/// use vegetation_condition::types::GridCell;
/// use vegetation_condition::zonation::cell_dominant;
///
/// let cell = GridCell {
///     row: 0, col: 0, x0: 0, y0: 0, x1: 4, y1: 4,
///     canopy_pixels: 10, total_pixels: 16, vigorous: 2, moderate: 6, severe: 2,
/// };
/// let (label, share) = cell_dominant(&cell);
/// assert_eq!(label, "moderate_stress");
/// assert!((share - 60.0).abs() < 1e-9);
/// ```
pub fn cell_dominant(cell: &GridCell) -> (&'static str, f64) {
    if cell.canopy_pixels == 0 {
        return ("none", 0.0);
    }
    let pick = [
        ("vigorous", cell.vigorous),
        ("moderate_stress", cell.moderate),
        ("severe_stress", cell.severe),
    ]
    .into_iter()
    .max_by_key(|&(_, count)| count)
    .unwrap_or(("none", 0));
    (pick.0, (pick.1 as f64 / cell.canopy_pixels as f64) * 100.0)
}

/// Mengevaluasi ringkasan kondisi kanopi di dalam satu plot poligon secara fungsional murni.
///
/// # Arguments
/// * `ctx` - Konteks kanopi, grid VARI, dan kelas kondisi ([`CanopyContext`]).
/// * `query` - Pengenal plot serta mask selektor boolean poligon ([`PlotQuery`]).
///
/// # Returns
/// Struktur [`PlotResult`] berisi rata-rata VARI, sebaran kelas, serta kelas dominan plot.
///
/// # Examples
/// ```
/// use vegetation_condition::types::{BinaryMask, CanopyContext, PlotQuery};
/// use vegetation_condition::zonation::evaluate_plot;
///
/// let canopy = BinaryMask { width: 4, height: 1, data: vec![1, 1, 0, 1] };
/// let vari = [0.4, 0.1, 0.0, 0.3];
/// let classes = [3, 2, 0, 3];
/// let ctx = CanopyContext { canopy: &canopy, vari_grid: &vari, classes: &classes };
/// let query = PlotQuery { plot_id: "A", keep: &[true, true, true, false] };
/// let res = evaluate_plot(&ctx, &query);
/// assert_eq!(res.canopy_pixels, 2);
/// assert!((res.mean_vari - 0.25).abs() < 1e-9);
/// ```
pub fn evaluate_plot(ctx: &CanopyContext<'_>, query: &PlotQuery<'_>) -> PlotResult {
    let acc = query
        .keep
        .iter()
        .copied()
        .zip(ctx.canopy.data.iter().copied().enumerate().map(|(i, m)| {
            (
                m,
                ctx.classes.get(i).copied().unwrap_or(0),
                ctx.vari_grid.get(i).copied().unwrap_or(0.0),
            )
        }))
        .fold(PlotAccumulator::default(), PlotAccumulator::next);

    let pct = |count: usize| {
        if acc.canopy_pixels == 0 {
            0.0
        } else {
            (count as f64 / acc.canopy_pixels as f64) * 100.0
        }
    };

    let stats = ConditionStats {
        total_vegetation_pixels: acc.canopy_pixels,
        vigorous_pixels: acc.vigorous,
        moderate_pixels: acc.moderate,
        severe_pixels: acc.severe,
        vigorous_pct: pct(acc.vigorous),
        moderate_pct: pct(acc.moderate),
        severe_pct: pct(acc.severe),
    };

    PlotResult {
        plot_id: query.plot_id.to_string(),
        canopy_pixels: acc.canopy_pixels,
        total_pixels: acc.total_pixels,
        mean_vari: if acc.canopy_pixels == 0 {
            0.0
        } else {
            acc.vari_sum / acc.canopy_pixels as f64
        },
        vigorous_pct: stats.vigorous_pct,
        moderate_pct: stats.moderate_pct,
        severe_pct: stats.severe_pct,
        dominant_condition: dominant_condition(&stats).to_string(),
    }
}

/// Mengonversi nilai `f64` menjadi kunci `i64` terurut total sesuai semantik `f64::total_cmp` IEEE-754.
///
/// # Arguments
/// * `value` - Nilai titik kambang `f64`.
///
/// # Returns
/// Kunci bilangan bulat `i64` yang melestarikan urutan total `f64` tanpa pengurutan *in-place*.
///
/// # Examples
/// ```
/// use vegetation_condition::zonation::rank_plots_descending;
/// use vegetation_condition::types::PlotResult;
///
/// let plots: Vec<PlotResult> = vec![];
/// assert!(rank_plots_descending(&plots).is_empty());
/// ```
fn sortable_f64_key(value: f64) -> i64 {
    let bits = value.to_bits() as i64;
    let mask = (((bits >> 63) as u64) >> 1) as i64;
    bits ^ mask
}

/// Mengurutkan daftar hasil evaluasi plot dari rata-rata VARI tertinggi ke terendah secara murni.
///
/// Memanfaatkan [`BTreeMap`] atas kunci order total IEEE-754 sehingga bebas mutasi vektor.
///
/// # Arguments
/// * `plots` - Irisan daftar [`PlotResult`].
///
/// # Returns
/// Vektor [`PlotResult`] terurut menurun berdasarkan `mean_vari`.
///
/// # Examples
/// ```
/// use vegetation_condition::types::PlotResult;
/// use vegetation_condition::zonation::rank_plots_descending;
///
/// let mk = |id: &str, v: f64| PlotResult {
///     plot_id: id.into(), canopy_pixels: 5, total_pixels: 5, mean_vari: v,
///     vigorous_pct: 0.0, moderate_pct: 0.0, severe_pct: 0.0, dominant_condition: "vigorous".into(),
/// };
/// let ranked = rank_plots_descending(&[mk("A", 0.1), mk("B", 0.4), mk("C", 0.2)]);
/// assert_eq!(ranked.iter().map(|p| p.plot_id.as_str()).collect::<Vec<_>>(), vec!["B", "C", "A"]);
/// ```
pub fn rank_plots_descending(plots: &[PlotResult]) -> Vec<PlotResult> {
    plots
        .iter()
        .enumerate()
        .map(|(idx, plot)| {
            (
                (Reverse(sortable_f64_key(plot.mean_vari)), idx),
                plot.clone(),
            )
        })
        .collect::<BTreeMap<_, _>>()
        .into_values()
        .collect()
}

/// Mengidentifikasi pengenal plot paling sehat dan paling stres berdasarkan rata-rata VARI.
///
/// # Arguments
/// * `plots` - Irisan daftar hasil evaluasi plot [`PlotResult`].
///
/// # Returns
/// Pasangan `(highest_plot_id, lowest_plot_id)`, atau `(None, None)` apabila daftar plot kosong.
///
/// # Examples
/// ```
/// use vegetation_condition::types::PlotResult;
/// use vegetation_condition::zonation::compare_plots;
///
/// let mk = |id: &str, v: f64| PlotResult {
///     plot_id: id.into(), canopy_pixels: 5, total_pixels: 5, mean_vari: v,
///     vigorous_pct: 0.0, moderate_pct: 0.0, severe_pct: 0.0, dominant_condition: "vigorous".into(),
/// };
/// let (high, low) = compare_plots(&[mk("A", 0.1), mk("B", 0.5), mk("C", 0.3)]);
/// assert_eq!(high.as_deref(), Some("B"));
/// assert_eq!(low.as_deref(), Some("A"));
/// ```
pub fn compare_plots(plots: &[PlotResult]) -> (Option<String>, Option<String>) {
    let ranked = rank_plots_descending(plots);
    (
        ranked.first().map(|p| p.plot_id.clone()),
        ranked.last().map(|p| p.plot_id.clone()),
    )
}

/// Mem-parsing parameter JSON `plots` menjadi daftar [`PlotRequest`] yang tervalidasi secara murni.
///
/// # Arguments
/// * `parameters` - Referensi objek JSON `parameters` pada payload.
///
/// # Returns
/// Vektor [`PlotRequest`] tervalidasi, atau vektor kosong bila parameter `plots` tidak disuplai.
///
/// # Errors
/// Mengembalikan pesan galat string apabila JSON `plots` korup atau terdapat poligon kurang dari 3 titik.
///
/// # Examples
/// ```
/// use serde_json::json;
/// use vegetation_condition::zonation::parse_plot_requests;
///
/// let params = json!({ "plots": "[{\"plot_id\":\"A\",\"polygon\":[[0,0],[1,0],[1,1]]}]" });
/// let plots = parse_plot_requests(&params).expect("valid plots");
/// assert_eq!(plots.len(), 1);
/// assert_eq!(plots[0].plot_id, "A");
/// ```
pub fn parse_plot_requests(parameters: &Value) -> std::result::Result<Vec<PlotRequest>, String> {
    let raw = &parameters["plots"];
    let parsed = match raw {
        Value::Array(items) => Value::Array(items.clone()),
        Value::String(text) if !text.trim().is_empty() => serde_json::from_str::<Value>(text)
            .map_err(|e| format!("plots is not valid JSON: {e}"))?,
        _ => return Ok(Vec::new()),
    };
    let items = parsed
        .as_array()
        .ok_or_else(|| "plots parameter must be a JSON array".to_string())?;

    items
        .iter()
        .enumerate()
        .map(|(index, item)| {
            let plot_id = item["plot_id"]
                .as_str()
                .map(str::to_string)
                .unwrap_or_else(|| format!("plot_{}", index + 1));
            let polygon = item["polygon"]
                .as_array()
                .ok_or_else(|| format!("plot '{plot_id}' is missing a polygon array"))?;
            let ring: Vec<(f64, f64)> = polygon
                .iter()
                .filter_map(|pt| {
                    let pair = pt.as_array()?;
                    Some((pair.first()?.as_f64()?, pair.get(1)?.as_f64()?))
                })
                .collect();
            if ring.len() < 3 {
                Err(format!(
                    "plot '{plot_id}' polygon needs at least 3 lon/lat pairs"
                ))
            } else {
                Ok(PlotRequest { plot_id, ring })
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn parse_plots_rejects_degenerate_polygon() {
        let broken = json!({ "plots": "[{\"plot_id\":\"P1\",\"polygon\":[[0,0]]}]" });
        assert!(parse_plot_requests(&broken).is_err());
    }
}
