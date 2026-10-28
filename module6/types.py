"""Type Definitions and Immutable Value Objects for Module 6.

Module: module6.types
Platform: Lambdasz Aerial Analytics

This module contains dataclasses and structured types encapsulating
the analytical outputs of the vegetation condition analysis pipeline.
All data structures are immutable (frozen) to adhere strictly to the
pure functional programming paradigm.

Classes:
    VegetationAnalysisResult: Immutable container encapsulating all computed
        vegetation metrics, condition maps, and intermediate masks for an aerial scene.
"""

from __future__ import annotations

from dataclasses import dataclass
from typing import Any, Dict
import numpy as np


@dataclass(frozen=True)
class VegetationAnalysisResult:
    """Immutable data container encapsulating analytical outputs for a single aerial image.

    This container stores both scalar statistics and spatial grid arrays produced
    by submodules M6.1 through M6.5, along with the initial canopy segmentation mask.

    Attributes:
        image_name (str): Basename of the analyzed aerial image (e.g., 'IMG_SAMPLE_1.jpeg').
        image_path (str): Full or relative path to the image file.
        total_pixels (int): Total number of pixels in the scene (height * width).
        vegetation_pixels (int): Total number of active canopy pixels identified.
        vegetation_coverage_pct (float): Fraction of scene covered by active canopy (0.0 - 100.0%).
        vari_grid (np.ndarray): 2D float32 array [-1.0, 1.0] of VARI values across the scene.
        mean_vari (float): Average VARI value computed exclusively over active canopy pixels.
        color_metrics (Dict[str, float]): Dictionary containing RGB mean/std and HSL Hue/Saturation.
        classified_grid (np.ndarray): 2D uint8 array of condition classes (0=Background, 1=Severe, 2=Mod, 3=Vigorous).
        condition_stats (Dict[str, Any]): Summary statistics for each condition class.
        yellowing_mask (np.ndarray): 2D boolean mask indicating foliar chlorosis.
        yellowing_pct (float): Percentage of active canopy exhibiting chlorosis (0.0 - 100.0%).
        browning_mask (np.ndarray): 2D boolean mask indicating foliar necrosis/browning.
        browning_pct (float): Percentage of active canopy exhibiting necrosis (0.0 - 100.0%).
        mask (np.ndarray): 2D boolean mask of active vegetation canopy.
        rgb_img (np.ndarray): 3D float32 normalized RGB array [0.0, 1.0].
    """

    image_name: str
    image_path: str
    total_pixels: int
    vegetation_pixels: int
    vegetation_coverage_pct: float
    vari_grid: np.ndarray
    mean_vari: float
    color_metrics: Dict[str, float]
    classified_grid: np.ndarray
    condition_stats: Dict[str, Any]
    yellowing_mask: np.ndarray
    yellowing_pct: float
    browning_mask: np.ndarray
    browning_pct: float
    mask: np.ndarray
    rgb_img: np.ndarray
