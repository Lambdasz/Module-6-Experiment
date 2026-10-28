"""Pure Functional Analytical Pipeline Orchestrator.

Module: module6.pipeline
Platform: Lambdasz Aerial Analytics

This module composes submodules M6.1 through M6.5 into a deterministic,
referentially transparent functional pipeline that processes an aerial drone image
and returns an immutable VegetationAnalysisResult.

Functions:
    analyze_vegetation_image: Pure analytics orchestrator mapping RGB image to analytical result.
"""

from __future__ import annotations

import numpy as np

from module6.adapter import mock_detect_vegetation
from module6.browning import detect_browning
from module6.condition import classify_vegetation_condition
from module6.constants import EPSILON
from module6.greenness import calculate_green_intensity
from module6.spectral import analyze_color_characteristics
from module6.types import VegetationAnalysisResult
from module6.yellowing import detect_yellowing


def analyze_vegetation_image(
    image_name: str,
    image_path: str,
    rgb_img: np.ndarray,
) -> VegetationAnalysisResult:
    """Execute complete Module 6 analytics pipeline on an RGB aerial image.

    Coordinates canopy isolation (Mock M4), greenness quantification (M6.1),
    spectral characteristic analysis (M6.2), condition classification (M6.3),
    foliar chlorosis detection (M6.4), and foliar necrosis detection (M6.5).

    This function is strictly pure: it performs no disk I/O, does not mutate the
    input image array, and returns a new immutable VegetationAnalysisResult.

    Args:
        image_name (str): Identifier/name of the aerial image.
        image_path (str): File system path to the image.
        rgb_img (np.ndarray): Normalized float32 RGB array of shape (H, W, 3) in [0.0, 1.0].

    Returns:
        VegetationAnalysisResult: Immutable dataclass encapsulating all metrics, grids,
            and masks computed for the image.

    Example:
        >>> import numpy as np
        >>> from module6.pipeline import analyze_vegetation_image
        >>> dummy = np.zeros((10, 10, 3), dtype=np.float32)
        >>> dummy[:, :, 1] = 0.5
        >>> res = analyze_vegetation_image("test.jpg", "path/test.jpg", dummy)
        >>> res.image_name
        'test.jpg'
    """
    height, width, _ = rgb_img.shape
    total_pixels = height * width

    # Step 2: Canopy isolation via Mock Module 4 Adapter
    veg_mask = mock_detect_vegetation(rgb_img)
    veg_pixels = int(np.sum(veg_mask))
    coverage_pct = (veg_pixels / (total_pixels + EPSILON)) * 100.0

    # Step 3.1: M6.1 Green Intensity
    vari_grid = calculate_green_intensity(rgb_img, veg_mask, method="VARI")
    mean_vari = float(np.mean(vari_grid[veg_mask])) if veg_pixels > 0 else 0.0

    # Step 3.2: M6.2 Color characteristics
    color_metrics = analyze_color_characteristics(rgb_img, veg_mask)

    # Step 3.3: M6.3 Condition classification
    classified_grid, condition_stats = classify_vegetation_condition(vari_grid, veg_mask)

    # Step 3.4: M6.4 Yellowing / Chlorosis detection
    yellowing_mask, yellowing_pct = detect_yellowing(rgb_img, veg_mask)

    # Step 3.5: M6.5 Browning / Necrosis detection
    browning_mask, browning_pct = detect_browning(rgb_img, veg_mask)

    return VegetationAnalysisResult(
        image_name=image_name,
        image_path=image_path,
        total_pixels=total_pixels,
        vegetation_pixels=veg_pixels,
        vegetation_coverage_pct=coverage_pct,
        vari_grid=vari_grid,
        mean_vari=mean_vari,
        color_metrics=color_metrics,
        classified_grid=classified_grid,
        condition_stats=condition_stats,
        yellowing_mask=yellowing_mask,
        yellowing_pct=yellowing_pct,
        browning_mask=browning_mask,
        browning_pct=browning_pct,
        mask=veg_mask,
        rgb_img=rgb_img,
    )
