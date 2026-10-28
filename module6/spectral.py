"""Submodule M6.2: Spectral and Color Space Characteristic Analysis.

Module: module6.spectral
Platform: Lambdasz Aerial Analytics

This module extracts photometric and chromatic distribution statistics
(RGB mean/std, pure HSL Hue angle, and Saturation) isolated strictly to active
vegetation canopy pixels.

Scientific Grounding:
    - Coswosk, G. G., et al. (2024). Remote Sensing, 16(16), 3015.
      Established that HSL Hue angle (H: r = 0.97–0.99) and CIELab chromatic
      components serve as the most stable spectral discriminators for canopy phenology,
      insusceptible to subtle UAV solar angle and exposure variations.

Functions:
    analyze_color_characteristics: Extracts RGB and HSL spectral statistics from canopy.
"""

from __future__ import annotations

from typing import Dict
import numpy as np

from module6.color import rgb_to_hsl_pure


def analyze_color_characteristics(
    rgb_img: np.ndarray,
    mask: np.ndarray,
) -> Dict[str, float]:
    """Extract photometric and chromatic distribution metrics from active canopy.

    Extracts mean and standard deviation of Red, Green, and Blue channels, as well as
    mean HSL Hue angle (0° - 360°) and mean Saturation (0.0 - 1.0) strictly on active
    vegetation canopy pixels.

    Args:
        rgb_img (np.ndarray): Normalized float32 RGB array of shape (H, W, 3) in [0.0, 1.0].
        mask (np.ndarray): 2D boolean mask of shape (H, W) indicating active canopy pixels.

    Returns:
        Dict[str, float]: Dictionary containing:
            - "mean_r": Mean red channel reflectance of canopy [0.0, 1.0].
            - "mean_g": Mean green channel reflectance of canopy [0.0, 1.0].
            - "mean_b": Mean blue channel reflectance of canopy [0.0, 1.0].
            - "std_r": Standard deviation of red channel reflectance.
            - "std_g": Standard deviation of green channel reflectance.
            - "std_b": Standard deviation of blue channel reflectance.
            - "mean_hue_deg": Average HSL Hue angle of canopy in degrees [0.0, 360.0].
            - "mean_saturation": Average HSL Saturation of canopy [0.0, 1.0].
            All values return 0.0 if no canopy pixels are present.

    Example:
        >>> import numpy as np
        >>> from module6.spectral import analyze_color_characteristics
        >>> rgb = np.zeros((2, 2, 3), dtype=np.float32)
        >>> rgb[:, :, 1] = 0.5
        >>> mask = np.ones((2, 2), dtype=bool)
        >>> stats = analyze_color_characteristics(rgb, mask)
        >>> round(stats["mean_hue_deg"], 1)
        120.0
    """
    total_veg = int(np.sum(mask))
    if total_veg == 0:
        return {
            "mean_r": 0.0,
            "mean_g": 0.0,
            "mean_b": 0.0,
            "std_r": 0.0,
            "std_g": 0.0,
            "std_b": 0.0,
            "mean_hue_deg": 0.0,
            "mean_saturation": 0.0,
        }

    # Extract active canopy pixel slices immutably
    r_veg = rgb_img[..., 0][mask]
    g_veg = rgb_img[..., 1][mask]
    b_veg = rgb_img[..., 2][mask]

    hue, saturation, _ = rgb_to_hsl_pure(rgb_img)
    hue_veg = hue[mask]
    sat_veg = saturation[mask]

    return {
        "mean_r": float(np.mean(r_veg)),
        "mean_g": float(np.mean(g_veg)),
        "mean_b": float(np.mean(b_veg)),
        "std_r": float(np.std(r_veg)),
        "std_g": float(np.std(g_veg)),
        "std_b": float(np.std(b_veg)),
        "mean_hue_deg": float(np.mean(hue_veg)),
        "mean_saturation": float(np.mean(sat_veg)),
    }
