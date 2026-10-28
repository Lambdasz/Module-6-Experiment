"""Pure Functional Color Space Conversion Utilities.

Module: module6.color
Platform: Lambdasz Aerial Analytics

This module implements mathematically exact, vectorized, pure functional color space
transformations from normalized RGB [0.0, 1.0] to HSL (Hue, Saturation, Lightness).

All operations are referentially transparent, thread-safe, and vectorized via NumPy,
guaranteeing zero in-place mutation and deterministic execution.

Functions:
    rgb_to_hsl_pure: Converts normalized RGB float array to HSL components.
"""

from __future__ import annotations

from typing import Tuple
import numpy as np

from module6.constants import EPSILON


def rgb_to_hsl_pure(rgb: np.ndarray) -> Tuple[np.ndarray, np.ndarray, np.ndarray]:
    """Convert a normalized RGB float array [0.0, 1.0] to HSL color components.

    Mathematical Formulation:
        Let R, G, B in [0.0, 1.0].
        C_max = max(R, G, B)
        C_min = min(R, G, B)
        Delta = C_max - C_min
        Lightness (L) = (C_max + C_min) / 2.0

        Saturation (S):
            If Delta == 0: S = 0.0
            If L <= 0.5:   S = Delta / (C_max + C_min + eps)
            If L > 0.5:    S = Delta / (2.0 - C_max - C_min + eps)

        Hue (H) in degrees [0.0, 360.0):
            If Delta == 0: H = 0.0
            If C_max == R: H = 60.0 * (((G - B) / Delta) mod 6)
            If C_max == G: H = 60.0 * (((B - R) / Delta) + 2.0)
            If C_max == B: H = 60.0 * (((R - G) / Delta) + 4.0)

    Args:
        rgb (np.ndarray): Normalized float32 or float64 array of shape (..., 3)
            with values bounded in [0.0, 1.0].

    Returns:
        Tuple[np.ndarray, np.ndarray, np.ndarray]:
            - hue: Float array in degrees [0.0, 360.0).
            - saturation: Float array in range [0.0, 1.0].
            - lightness: Float array in range [0.0, 1.0].

    Example:
        >>> import numpy as np
        >>> from module6.color import rgb_to_hsl_pure
        >>> rgb = np.array([[[1.0, 1.0, 0.0]]], dtype=np.float32)  # Pure yellow
        >>> h, s, l = rgb_to_hsl_pure(rgb)
        >>> float(h[0, 0]), float(s[0, 0]), float(l[0, 0])
        (60.0, 1.0, 0.5)
    """
    r = rgb[..., 0]
    g = rgb[..., 1]
    b = rgb[..., 2]

    cmax = np.maximum(np.maximum(r, g), b)
    cmin = np.minimum(np.minimum(r, g), b)
    delta = cmax - cmin

    # Lightness: midpoint of extrema
    lightness = (cmax + cmin) / 2.0

    # Saturation: ratio of chroma to available range
    denom_s = np.where(lightness <= 0.5, cmax + cmin + EPSILON, 2.0 - cmax - cmin + EPSILON)
    saturation = np.where(delta < EPSILON, 0.0, delta / denom_s)

    # Hue: angular position on the color hexagon
    delta_safe = np.where(delta < EPSILON, EPSILON, delta)
    h_r = 60.0 * (((g - b) / delta_safe) % 6.0)
    h_g = 60.0 * (((b - r) / delta_safe) + 2.0)
    h_b = 60.0 * (((r - g) / delta_safe) + 4.0)

    hue_raw = np.where(
        delta < EPSILON,
        0.0,
        np.where(cmax == r, h_r, np.where(cmax == g, h_g, h_b)),
    )
    hue = np.mod(hue_raw, 360.0)

    return hue, saturation, lightness
