"""Submodule M6.3: Multi-tier Canopy Condition Classification.

Module: module6.condition
Platform: Lambdasz Aerial Analytics

This module discretizes the continuous VARI canopy intensity field into
three qualitative physiological condition states (Vigorous, Moderate Stress, Severe Stress).

Classification Hierarchy:
    - Class 3 (Vigorous):        VARI >= 0.25 (Robust photosynthetic canopy)
    - Class 2 (Moderate Stress): 0.05 <= VARI < 0.25 (Mild water stress / light senescence)
    - Class 1 (Severe Stress):   VARI < 0.05 (Severe chlorosis, canopy thinning, desiccation)
    - Class 0 (Non-vegetation):  Background non-canopy pixels

Functions:
    classify_vegetation_condition: Maps VARI continuous field to discrete condition classes.
"""

from __future__ import annotations

from typing import Any, Dict, Optional, Tuple, Union
import numpy as np

from module6.constants import DEFAULT_VARI_MODERATE, DEFAULT_VARI_VIGOROUS


def classify_vegetation_condition(
    vari_grid: np.ndarray,
    mask: np.ndarray,
    thresholds: Optional[Union[Dict[str, float], Tuple[float, float]]] = None,
) -> Tuple[np.ndarray, Dict[str, Any]]:
    """Classify continuous canopy VARI intensity into 3 discrete physiological states.

    Discretizes the canopy into Vigorous (Class 3), Moderate Stress (Class 2),
    Severe Stress (Class 1), and Non-vegetation background (Class 0). Calculates the
    relative percentage area of each class with respect to total active canopy pixels.

    Args:
        vari_grid (np.ndarray): 2D float32 array of shape (H, W) with VARI values in [-1.0, 1.0].
        mask (np.ndarray): 2D boolean mask of shape (H, W) indicating active canopy pixels.
        thresholds (Optional[Union[Dict[str, float], Tuple[float, float]]], optional):
            Custom threshold specification. If dict, keys "vigorous" and "moderate" are used.
            If tuple, format (th_vigorous, th_moderate) is expected.
            Defaults to None (uses DEFAULT_VARI_VIGOROUS = 0.25, DEFAULT_VARI_MODERATE = 0.05).

    Returns:
        Tuple[np.ndarray, Dict[str, Any]]:
            - classified_grid: 2D uint8 array with values in {0, 1, 2, 3}.
            - statistics_dict: Dictionary containing:
                - "total_vegetation_pixels": Total active canopy pixels (int).
                - "vigorous_pixels": Pixels in Class 3 (int).
                - "moderate_stress_pixels": Pixels in Class 2 (int).
                - "severe_stress_pixels": Pixels in Class 1 (int).
                - "vigorous_pct": Percentage of canopy in Class 3 (0.0 - 100.0%).
                - "moderate_stress_pct": Percentage of canopy in Class 2 (0.0 - 100.0%).
                - "severe_stress_pct": Percentage of canopy in Class 1 (0.0 - 100.0%).

    Example:
        >>> import numpy as np
        >>> from module6.condition import classify_vegetation_condition
        >>> vari = np.array([[0.30, 0.15], [0.02, 0.00]], dtype=np.float32)
        >>> mask = np.array([[True, True], [True, False]], dtype=bool)
        >>> grid, stats = classify_vegetation_condition(vari, mask)
        >>> int(grid[0, 0]), int(grid[0, 1]), int(grid[1, 0]), int(grid[1, 1])
        (3, 2, 1, 0)
    """
    # Parse thresholds with immutability guarantees
    if thresholds is None:
        th_vigorous = DEFAULT_VARI_VIGOROUS
        th_moderate = DEFAULT_VARI_MODERATE
    elif isinstance(thresholds, dict):
        th_vigorous = float(thresholds.get("vigorous", DEFAULT_VARI_VIGOROUS))
        th_moderate = float(thresholds.get("moderate", DEFAULT_VARI_MODERATE))
    elif isinstance(thresholds, (list, tuple)) and len(thresholds) >= 2:
        th_vigorous = float(thresholds[0])
        th_moderate = float(thresholds[1])
    else:
        th_vigorous = DEFAULT_VARI_VIGOROUS
        th_moderate = DEFAULT_VARI_MODERATE

    # Pure functional classification via nested np.where
    classified_grid = np.where(
        ~mask,
        0,
        np.where(
            vari_grid >= th_vigorous,
            3,
            np.where(
                vari_grid >= th_moderate,
                2,
                1,
            ),
        ),
    ).astype(np.uint8)

    total_veg = int(np.sum(mask))
    if total_veg > 0:
        vigorous_count = int(np.sum(classified_grid == 3))
        moderate_count = int(np.sum(classified_grid == 2))
        severe_count = int(np.sum(classified_grid == 1))

        vigorous_pct = (vigorous_count / total_veg) * 100.0
        moderate_pct = (moderate_count / total_veg) * 100.0
        severe_pct = (severe_count / total_veg) * 100.0
    else:
        vigorous_count = 0
        moderate_count = 0
        severe_count = 0
        vigorous_pct = 0.0
        moderate_pct = 0.0
        severe_pct = 0.0

    stats = {
        "total_vegetation_pixels": total_veg,
        "vigorous_pixels": vigorous_count,
        "moderate_stress_pixels": moderate_count,
        "severe_stress_pixels": severe_count,
        "vigorous_pct": vigorous_pct,
        "moderate_stress_pct": moderate_pct,
        "severe_stress_pct": severe_pct,
    }

    return classified_grid, stats
