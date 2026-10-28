"""Submodule M6.4: Foliar Chlorosis and Early Senescence Detection.

Module: module6.yellowing
Platform: Lambdasz Aerial Analytics

This module detects chlorophyll breakdown, foliar chlorosis, and early canopy
senescence by identifying active vegetation pixels with Hue angles transitioning
into the yellow spectral regime with sufficient saturation.

Scientific Grounding:
    - Coswosk, G. G., et al. (2024). Utilizing Visible Band Vegetation Indices from
      Unmanned Aerial Vehicle Images for Maize Phenotyping. Remote Sensing, 16(16), 3015.
      Established that foliar chlorosis and nitrogen deficiency are characterized
      by Hue angle shifting from green (>90°) into the yellow domain (50° <= Hue <= 75°)
      with significant chromatic saturation (Saturation > 0.20).

Functions:
    detect_yellowing: Identifies chlorotic pixels and calculates canopy damage percentage.
"""

from __future__ import annotations

from typing import Tuple
import numpy as np

from module6.color import rgb_to_hsl_pure
from module6.constants import (
    DEFAULT_YELLOWING_HUE_MAX,
    DEFAULT_YELLOWING_HUE_MIN,
    DEFAULT_YELLOWING_SAT_MIN,
    EPSILON,
)


def detect_yellowing(
    rgb_img: np.ndarray,
    mask: np.ndarray,
    min_hue: float = DEFAULT_YELLOWING_HUE_MIN,
    max_hue: float = DEFAULT_YELLOWING_HUE_MAX,
    min_sat: float = DEFAULT_YELLOWING_SAT_MIN,
) -> Tuple[np.ndarray, float]:
    """Identify chlorosis and foliar yellowing under the active vegetation canopy.

    Applies pure HSL spectral filtering on active canopy pixels to detect chlorophyll
    depletion where Hue is in [min_hue, max_hue] (typically 50° - 75°) and Saturation
    exceeds min_sat (typically > 0.20).

    Args:
        rgb_img (np.ndarray): Normalized float32 RGB array of shape (H, W, 3) in [0.0, 1.0].
        mask (np.ndarray): 2D boolean mask of shape (H, W) indicating active canopy pixels.
        min_hue (float, optional): Lower bound for yellowing Hue angle in degrees.
            Defaults to DEFAULT_YELLOWING_HUE_MIN (50.0).
        max_hue (float, optional): Upper bound for yellowing Hue angle in degrees.
            Defaults to DEFAULT_YELLOWING_HUE_MAX (75.0).
        min_sat (float, optional): Minimum saturation threshold.
            Defaults to DEFAULT_YELLOWING_SAT_MIN (0.20).

    Returns:
        Tuple[np.ndarray, float]:
            - yellowing_mask: 2D boolean mask indicating chlorotic canopy pixels.
            - yellowing_pct: Percentage of active canopy area exhibiting chlorosis (0.0 - 100.0%).

    Example:
        >>> import numpy as np
        >>> from module6.yellowing import detect_yellowing
        >>> rgb = np.zeros((2, 2, 3), dtype=np.float32)
        >>> rgb[:, :, 0] = 0.8  # High Red
        >>> rgb[:, :, 1] = 0.8  # High Green -> Yellow Hue ~60 deg
        >>> mask = np.ones((2, 2), dtype=bool)
        >>> y_mask, y_pct = detect_yellowing(rgb, mask)
        >>> float(y_pct)
        100.0
    """
    hue, saturation, _ = rgb_to_hsl_pure(rgb_img)

    # Pure logical spectral masking
    yellowing_mask = (
        mask
        & (hue >= min_hue)
        & (hue <= max_hue)
        & (saturation > min_sat)
    )

    total_veg = int(np.sum(mask))
    yellowing_pixels = int(np.sum(yellowing_mask))
    yellowing_pct = (yellowing_pixels / (total_veg + EPSILON)) * 100.0 if total_veg > 0 else 0.0

    return yellowing_mask, float(yellowing_pct)
