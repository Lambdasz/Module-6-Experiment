"""Submodule M6.1: Canopy Green Intensity Quantification.

Module: module6.greenness
Platform: Lambdasz Aerial Analytics

This module quantifies continuous canopy photosynthetic intensity and vigor
using the Visible Atmospherically Resistant Index (VARI).

Scientific Grounding:
    - Coswosk, G. G., et al. (2024). Utilizing Visible Band Vegetation Indices from
      Unmanned Aerial Vehicle Images for Maize Phenotyping. Remote Sensing, 16(16), 3015.
      Demonstrated that VARI exhibits the highest linear correlation (r = 0.99)
      with green canopy biomass and photosynthetic activity under UAV field conditions.
    - Gitelson, A. A., et al. (2002). Novel algorithms for remote estimation of vegetation
      fraction. Remote Sensing of Environment, 80(1), 76–87.
      Original derivation of VARI minimizing atmospheric and illumination sensitivity.

Functions:
    calculate_green_intensity: Computes continuous canopy vigor index grid.
"""

from __future__ import annotations

import numpy as np

from module6.constants import EPSILON


def calculate_green_intensity(
    rgb_img: np.ndarray,
    mask: np.ndarray,
    method: str = "VARI",
) -> np.ndarray:
    """Compute continuous canopy green intensity bounded in [-1.0, 1.0].

    Calculates the Visible Atmospherically Resistant Index (VARI) across active
    vegetation canopy pixels. Background non-vegetation pixels evaluate strictly to 0.0.

    Mathematical Formulation:
        VARI = (Green - Red) / (Green + Red - Blue + eps)

    Args:
        rgb_img (np.ndarray): Normalized float32 RGB array of shape (H, W, 3) with values in [0.0, 1.0].
        mask (np.ndarray): 2D boolean mask of shape (H, W) indicating active canopy pixels.
        method (str, optional): Canopy greenness index formulation. Currently supports "VARI".
            Defaults to "VARI".

    Returns:
        np.ndarray: 2D float32 array of shape (H, W) containing continuous VARI values
            bounded in [-1.0, 1.0] for active canopy, and 0.0 for non-vegetation pixels.

    Raises:
        ValueError: If an unsupported method is supplied.

    Example:
        >>> import numpy as np
        >>> from module6.greenness import calculate_green_intensity
        >>> rgb = np.zeros((2, 2, 3), dtype=np.float32)
        >>> rgb[:, :, 1] = 0.6  # Green
        >>> rgb[:, :, 0] = 0.2  # Red
        >>> rgb[:, :, 2] = 0.1  # Blue
        >>> mask = np.ones((2, 2), dtype=bool)
        >>> vari = calculate_green_intensity(rgb, mask, method="VARI")
        >>> float(vari[0, 0]) > 0.5
        True
    """
    if method.upper() != "VARI":
        raise ValueError(f"Unsupported green intensity method: '{method}'. Supported: 'VARI'")

    r = rgb_img[..., 0]
    g = rgb_img[..., 1]
    b = rgb_img[..., 2]

    # Numerator and numerically stabilized denominator
    numerator = g - r
    denominator = g + r - b
    denominator_safe = np.where(np.abs(denominator) < EPSILON, EPSILON, denominator)

    raw_vari = numerator / denominator_safe
    clipped_vari = np.clip(raw_vari, -1.0, 1.0)

    # Pure masking without mutating underlying arrays
    vari_grid = np.where(mask, clipped_vari, 0.0).astype(np.float32)
    return vari_grid
