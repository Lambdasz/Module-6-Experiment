//! Konversi ruang warna murni (`RGB <-> HSL`) dan primitif indeks spektral piksel tunggal.
//!
//! Seluruh fungsi bersifat deterministik, *referentially transparent*, bebas efek samping,
//! dan dijamin stabil secara numerik melalui regularisasi [`crate::constants::EPSILON`].

use crate::constants::EPSILON;
use crate::types::HslPixel;

/// Mengonversi satu piksel RGB ternormalisasi `[r, g, b]` ke komponen HSL (`Hue`, `Saturation`, `Lightness`).
///
/// # Scientific Grounding
/// Berdasarkan Coswosk et al. (2024), sudut *Hue* HSL ($r = 0.97\text{--}0.99$) merupakan pemisah
/// spektral yang paling tahan terhadap variasi pencahayaan dan sudut matahari UAV:
/// $$L = \frac{C_{\max} + C_{\min}}{2}, \quad \Delta = C_{\max} - C_{\min}$$
///
/// # Arguments
/// * `pixel` - Referensi piksel RGB ternormalisasi `[r, g, b]` dalam rentang `[0.0, 1.0]`.
///
/// # Returns
/// Struktur [`HslPixel`] dengan `hue_deg` dalam `[0.0, 360.0)`, `saturation` dalam `[0.0, 1.0]`,
/// serta `lightness` dalam `[0.0, 1.0]`.
///
/// # Examples
/// ```
/// use vegetation_condition::color::rgb_to_hsl;
///
/// let hsl = rgb_to_hsl(&[1.0, 1.0, 0.0]);
/// assert!((hsl.hue_deg - 60.0).abs() < 1e-6);
/// assert!((hsl.saturation - 1.0).abs() < 1e-6);
/// assert!((hsl.lightness - 0.5).abs() < 1e-6);
/// ```
pub fn rgb_to_hsl(pixel: &[f64; 3]) -> HslPixel {
    let [r, g, b] = *pixel;
    let cmax = r.max(g).max(b);
    let cmin = r.min(g).min(b);
    let delta = cmax - cmin;
    let lightness = (cmax + cmin) * 0.5;

    let denom_s = if lightness <= 0.5 {
        cmax + cmin + EPSILON
    } else {
        2.0 - cmax - cmin + EPSILON
    };
    let saturation = if delta < EPSILON {
        0.0
    } else {
        (delta / denom_s).clamp(0.0, 1.0)
    };

    let delta_safe = if delta < EPSILON { EPSILON } else { delta };
    let hue_raw = if delta < EPSILON {
        0.0
    } else if r >= g && r >= b {
        60.0 * (((g - b) / delta_safe) % 6.0)
    } else if g >= b {
        60.0 * (((b - r) / delta_safe) + 2.0)
    } else {
        60.0 * (((r - g) / delta_safe) + 4.0)
    };

    HslPixel {
        hue_deg: hue_raw.rem_euclid(360.0),
        saturation,
        lightness,
    }
}

/// Mengonversi satu komponen [`HslPixel`] kembali menjadi piksel RGB ternormalisasi `[r, g, b]`.
///
/// # Mathematical Formulation
/// $$C = (1 - |2L - 1|) \cdot S, \quad X = C \cdot \left(1 - \left|\left(\frac{H}{60^\circ} \bmod 2\right) - 1\right|\right), \quad m = L - \frac{C}{2}$$
///
/// # Arguments
/// * `hsl` - Referensi nilai [`HslPixel`] dengan sudut *Hue* dalam derajat serta `saturation`/`lightness` dalam `[0.0, 1.0]`.
///
/// # Returns
/// Array `[r, g, b]` ternormalisasi yang dijepit (*clamped*) pada rentang `[0.0, 1.0]`.
///
/// # Examples
/// ```
/// use vegetation_condition::color::{hsl_to_rgb, rgb_to_hsl};
///
/// let rgb = [0.2, 0.7, 0.3];
/// let roundtrip = hsl_to_rgb(&rgb_to_hsl(&rgb));
/// assert!((roundtrip[0] - rgb[0]).abs() < 1e-5);
/// assert!((roundtrip[1] - rgb[1]).abs() < 1e-5);
/// assert!((roundtrip[2] - rgb[2]).abs() < 1e-5);
/// ```
pub fn hsl_to_rgb(hsl: &HslPixel) -> [f64; 3] {
    let hue = hsl.hue_deg.rem_euclid(360.0);
    let sat = hsl.saturation.clamp(0.0, 1.0);
    let light = hsl.lightness.clamp(0.0, 1.0);

    let chroma = (1.0 - (2.0 * light - 1.0).abs()) * sat;
    let sector = hue / 60.0;
    let secondary = chroma * (1.0 - ((sector % 2.0) - 1.0).abs());
    let match_light = light - chroma * 0.5;

    let (r1, g1, b1) = if sector < 1.0 {
        (chroma, secondary, 0.0)
    } else if sector < 2.0 {
        (secondary, chroma, 0.0)
    } else if sector < 3.0 {
        (0.0, chroma, secondary)
    } else if sector < 4.0 {
        (0.0, secondary, chroma)
    } else if sector < 5.0 {
        (secondary, 0.0, chroma)
    } else {
        (chroma, 0.0, secondary)
    };

    [
        (r1 + match_light).clamp(0.0, 1.0),
        (g1 + match_light).clamp(0.0, 1.0),
        (b1 + match_light).clamp(0.0, 1.0),
    ]
}

/// Menghitung nilai *Visible Atmospherically Resistant Index* (`VARI`) untuk satu piksel RGB.
///
/// # Scientific Grounding
/// Berdasarkan Coswosk et al. (2024) dan Gitelson et al. (2002), indeks VARI memiliki
/// korelasi linear tertinggi ($r = 0.99$) terhadap aktivitas fotosintesis kanopi:
/// $$\text{VARI} = \text{clamp}\left(\frac{G - R}{G + R - B + \epsilon}, -1.0, 1.0\right)$$
///
/// # Arguments
/// * `pixel` - Referensi piksel RGB ternormalisasi `[r, g, b]` dalam rentang `[0.0, 1.0]`.
///
/// # Returns
/// Nilai `f64` kontinu dalam rentang `[-1.0, 1.0]`.
///
/// # Examples
/// ```
/// use vegetation_condition::color::pixel_vari;
///
/// let healthy_leaf = [0.2, 0.6, 0.1];
/// let score = pixel_vari(&healthy_leaf);
/// assert!((score - (0.4 / 0.7)).abs() < 1e-6);
/// ```
pub fn pixel_vari(pixel: &[f64; 3]) -> f64 {
    let [r, g, b] = *pixel;
    let denom = g + r - b;
    let safe_denom = if denom.abs() < EPSILON {
        EPSILON
    } else {
        denom
    };
    ((g - r) / safe_denom).clamp(-1.0, 1.0)
}

/// Menghitung nilai *Red-Blue Vegetation Index* (`RBVI`) untuk satu piksel RGB.
///
/// # Scientific Grounding
/// Berdasarkan Matyukira & Mhangara (2025), kontras kanal Merah terhadap Biru efektif
/// menangkap dehidrasi berat dan jaringan nekrosis tanpa multikolinearitas tinggi:
/// $$\text{RBVI} = \frac{R - B}{R + B + \epsilon}$$
///
/// # Arguments
/// * `pixel` - Referensi piksel RGB ternormalisasi `[r, g, b]` dalam rentang `[0.0, 1.0]`.
///
/// # Returns
/// Nilai `f64` indeks RBVI.
///
/// # Examples
/// ```
/// use vegetation_condition::color::pixel_rbvi;
///
/// let necrotic = [0.6, 0.4, 0.2];
/// assert!((pixel_rbvi(&necrotic) - 0.5).abs() < 1e-5);
/// ```
pub fn pixel_rbvi(pixel: &[f64; 3]) -> f64 {
    let [r, _, b] = *pixel;
    (r - b) / (r + b + EPSILON)
}

/// Menghitung nilai *Normalized Chromatic Excess Green* (`ExG`) untuk satu piksel RGB.
///
/// # Scientific Grounding
/// Mengikuti formulasi kromatik ternormalisasi Woebbecke et al. (1995) dan Peticilă et al. (2025):
/// $$S = R + G + B + \epsilon, \quad r = \frac{R}{S}, \; g = \frac{G}{S}, \; b = \frac{B}{S}, \quad \text{ExG} = 2g - r - b$$
///
/// # Arguments
/// * `pixel` - Referensi piksel RGB ternormalisasi `[r, g, b]` dalam rentang `[0.0, 1.0]`.
///
/// # Returns
/// Nilai `f64` indeks ExG kromatik.
///
/// # Examples
/// ```
/// use vegetation_condition::color::pixel_chromatic_exg;
///
/// let green = [0.2, 0.6, 0.2];
/// assert!((pixel_chromatic_exg(&green) - 0.8).abs() < 1e-5);
/// ```
pub fn pixel_chromatic_exg(pixel: &[f64; 3]) -> f64 {
    let [r, g, b] = *pixel;
    let sum = r + g + b + EPSILON;
    (2.0 * g - r - b) / sum
}

/// Menghitung tingkat kecerahan fotometrik (*brightness*) rata-rata tiga kanal RGB.
///
/// # Arguments
/// * `pixel` - Referensi piksel RGB ternormalisasi `[r, g, b]` dalam rentang `[0.0, 1.0]`.
///
/// # Returns
/// Nilai luminansi rata-rata dalam rentang `[0.0, 1.0]`.
///
/// # Examples
/// ```
/// use vegetation_condition::color::pixel_brightness;
///
/// assert!((pixel_brightness(&[0.3, 0.6, 0.9]) - 0.6).abs() < 1e-6);
/// ```
pub fn pixel_brightness(pixel: &[f64; 3]) -> f64 {
    let [r, g, b] = *pixel;
    (r + g + b + EPSILON) / 3.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hsl_matches_primary_green_and_achromatic_gray() {
        let green = rgb_to_hsl(&[0.0, 1.0, 0.0]);
        assert!((green.hue_deg - 120.0).abs() < 1e-6);
        let gray = rgb_to_hsl(&[0.5, 0.5, 0.5]);
        assert_eq!((gray.hue_deg, gray.saturation), (0.0, 0.0));
    }

    #[test]
    fn vari_handles_zero_pixel_safely() {
        let score = pixel_vari(&[0.0, 0.0, 0.0]);
        assert!(score.is_finite());
        assert!((-1.0..=1.0).contains(&score));
    }
}
