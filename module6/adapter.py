"""Decoupled Canopy Segmentation Adapter (Mock Module 4).

Module: module6.adapter
Platform: Lambdasz Aerial Analytics

This module provides a standalone, decoupled adapter that isolates vegetation
canopies from drone RGB imagery using baseline Excess Green (ExG) thresholding.
It enables Module 6 to be developed, tested, and benchmarked independently without
requiring a live integration dependency on Module 4.

Scientific Grounding:
    - Woebbecke, D. M., et al. (1995). Color indices for weed identification under
      various soil, residue, and lighting conditions. Transactions of the ASAE, 38(1), 259–269.
    - Peticilă, A., et al. (2025). Vegetation Indices from UAV Imagery: Emerging Tools for
      Precision Agriculture and Forest Management. AgriEngineering, 7(12), 431.

Functions:
    mock_detect_vegetation: Segments active vegetation canopy pixels from RGB imagery.
"""

from __future__ import annotations

import numpy as np

from module6.constants import (
    DEFAULT_EXG_THRESHOLD,
    DEFAULT_MAX_BRIGHTNESS,
    DEFAULT_MIN_BRIGHTNESS,
    EPSILON,
)


def mock_detect_vegetation(
    rgb_float: np.ndarray,
    exg_threshold: float = DEFAULT_EXG_THRESHOLD,
    min_brightness: float = DEFAULT_MIN_BRIGHTNESS,
    max_brightness: float = DEFAULT_MAX_BRIGHTNESS,
) -> np.ndarray:
    """Isolate active vegetation canopy from background elements using normalized chromatic ExG.

    This function computes normalized chromatic coordinates (r, g, b) and the Excess
    Greenness index (ExG = 2g - r - b). It applies joint spectral constraints (ExG threshold,
    green dominance G > R, and photometric luminance bounds) to suppress non-vegetation
    artifacts such as baseball sand, bare soil, asphalt roads, water bodies, and rooftops.

    Mathematical Formulation:
        S = R + G + B + eps
        r = R / S,  g = G / S,  b = B / S
        ExG = 2g - r - b
        Brightness = (R + G + B) / 3.0

        Vegetation Mask = (ExG > exg_threshold) & (G > R) & (min_brightness < Brightness < max_brightness)

    Args:
        rgb_float (np.ndarray): Normalized float32 RGB image array of shape (H, W, 3)
            with channel values in [0.0, 1.0].
        exg_threshold (float, optional): Minimum ExG threshold for active canopy.
            Defaults to DEFAULT_EXG_THRESHOLD (0.04).
        min_brightness (float, optional): Lower luminance cutoff to eliminate deep shadows.
            Defaults to DEFAULT_MIN_BRIGHTNESS (0.08).
        max_brightness (float, optional): Upper luminance cutoff to eliminate specular glare/clouds.
            Defaults to DEFAULT_MAX_BRIGHTNESS (0.95).

    Returns:
        np.ndarray: 2D boolean array of shape (H, W), where True indicates active canopy.

    Example:
        >>> import numpy as np
        >>> from module6.adapter import mock_detect_vegetation
        >>> sample = np.zeros((10, 10, 3), dtype=np.float32)
        >>> sample[:, :, 1] = 0.6  # High green reflectance
        >>> sample[:, :, 0] = 0.2  # Moderate red
        >>> sample[:, :, 2] = 0.2  # Moderate blue
        >>> mask = mock_detect_vegetation(sample)
        >>> bool(mask[0, 0])
        True
    """
    r_chan = rgb_float[..., 0]
    g_chan = rgb_float[..., 1]
    b_chan = rgb_float[..., 2]

    # Calculate normalized chromatic coordinates
    spectral_sum = r_chan + g_chan + b_chan + EPSILON
    r_norm = r_chan / spectral_sum
    g_norm = g_chan / spectral_sum
    b_norm = b_chan / spectral_sum

    # Excess Greenness (ExG) index
    exg = 2.0 * g_norm - r_norm - b_norm

    # Photometric luminance (mean brightness)
    brightness = spectral_sum / 3.0

    # Composite spectral mask isolating active chlorophyll canopy
    vegetation_mask = (
        (exg > exg_threshold)
        & (g_chan > r_chan)
        & (brightness > min_brightness)
        & (brightness < max_brightness)
    )

    return vegetation_mask
