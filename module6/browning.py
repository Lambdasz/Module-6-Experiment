"""Submodule M6.5: Foliar Necrosis, Scorching, and Desiccation (Browning) Detection.

Module: module6.browning
Platform: Lambdasz Aerial Analytics

This module detects severe foliage desiccation, necrotic tissue, sunburn,
and dried brown leaves on active canopy pixels using the Red-Blue Vegetation Index (RBVI)
and red-channel dominance.

Scientific Grounding:
    - Matyukira, C., & Mhangara, P., et al. (2025). Assessing environmental drivers
      of vegetation health using enhanced vegetation index and principal component analysis.
      Geocarto International, 40(1), 2509873.
      Demonstrated that Red-Blue spectral contrast (RBVI = (R - B) / (R + B)) and elevated
      Red-to-Green reflectance ratios effectively pinpoint severe canopy dehydration,
      photo-inhibition, and necrotic browning without multicollinearity (high VIF).

Functions:
    detect_browning: Identifies necrotic/dry foliage and calculates canopy damage percentage.
"""

from __future__ import annotations

from typing import Tuple
import numpy as np

from module6.constants import (
    DEFAULT_BROWNING_MIN_RBVI,
    DEFAULT_BROWNING_R_G_RATIO,
    EPSILON,
)


def detect_browning(
    rgb_img: np.ndarray,
    mask: np.ndarray,
    min_rbvi: float = DEFAULT_BROWNING_MIN_RBVI,
    r_g_ratio: float = DEFAULT_BROWNING_R_G_RATIO,
) -> Tuple[np.ndarray, float]:
    """Identify foliar necrosis, scorching, and dry brown leaves under active canopy.

    Calculates the Red-Blue Vegetation Index (RBVI) and requires red reflectance to
    dominate or closely match green reflectance (R > r_g_ratio * G) within active canopy.

    Mathematical Formulation:
        RBVI = (Red - Blue) / (Red + Blue + eps)
        Browning Mask = Mask & (RBVI > min_rbvi) & (Red > r_g_ratio * Green)

    Args:
        rgb_img (np.ndarray): Normalized float32 RGB array of shape (H, W, 3) in [0.0, 1.0].
        mask (np.ndarray): 2D boolean mask of shape (H, W) indicating active canopy pixels.
        min_rbvi (float, optional): Minimum RBVI threshold.
            Defaults to DEFAULT_BROWNING_MIN_RBVI (0.15).
        r_g_ratio (float, optional): Multiplier for Green channel to test Red dominance.
            Defaults to DEFAULT_BROWNING_R_G_RATIO (0.90).

    Returns:
        Tuple[np.ndarray, float]:
            - browning_mask: 2D boolean mask indicating necrotic canopy pixels.
            - browning_pct: Percentage of active canopy area exhibiting necrosis (0.0 - 100.0%).

    Example:
        >>> import numpy as np
        >>> from module6.browning import detect_browning
        >>> rgb = np.zeros((2, 2, 3), dtype=np.float32)
        >>> rgb[:, :, 0] = 0.5  # Red
        >>> rgb[:, :, 1] = 0.4  # Green
        >>> rgb[:, :, 2] = 0.1  # Low Blue -> High RBVI and R > 0.9 * G
        >>> mask = np.ones((2, 2), dtype=bool)
        >>> b_mask, b_pct = detect_browning(rgb, mask)
        >>> float(b_pct)
        100.0
    """
    r = rgb_img[..., 0]
    g = rgb_img[..., 1]
    b = rgb_img[..., 2]

    # Red-Blue Vegetation Index (RBVI)
    rbvi_denom = r + b + EPSILON
    rbvi = (r - b) / rbvi_denom

    # Browning criteria: elevated RBVI and high red reflectance over green
    browning_mask = (
        mask
        & (rbvi > min_rbvi)
        & (r > r_g_ratio * g)
    )

    total_veg = int(np.sum(mask))
    browning_pixels = int(np.sum(browning_mask))
    browning_pct = (browning_pixels / (total_veg + EPSILON)) * 100.0 if total_veg > 0 else 0.0

    return browning_mask, float(browning_pct)
