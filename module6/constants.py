"""Constants and Numerical Configuration for Module 6 (RGB Vegetation Condition Analysis).

Module: module6.constants
Platform: Lambdasz Aerial Analytics

This module defines numerical constants and default threshold hyperparameters
used across the vegetation condition analysis submodules.

Attributes:
    EPSILON (float): Small regularization constant (1e-6) added to denominators
        to prevent ZeroDivisionError, NaN, or Inf during spectral division.
    DEFAULT_VARI_VIGOROUS (float): VARI threshold for Class 3 (Vigorous canopy).
    DEFAULT_VARI_MODERATE (float): VARI threshold for Class 2 (Moderate Stress).
    DEFAULT_YELLOWING_HUE_MIN (float): Lower bound of Hue angle for chlorosis (degrees).
    DEFAULT_YELLOWING_HUE_MAX (float): Upper bound of Hue angle for chlorosis (degrees).
    DEFAULT_YELLOWING_SAT_MIN (float): Minimum HSL saturation for chlorosis.
    DEFAULT_BROWNING_MIN_RBVI (float): Minimum RBVI for necrotic/dry foliage.
    DEFAULT_BROWNING_R_G_RATIO (float): Minimum Red-to-Green ratio for browning.
    DEFAULT_EXG_THRESHOLD (float): Minimum Excess Green for mock vegetation detection.
"""

from __future__ import annotations

# Regularization constant to guarantee numerical stability across all division operations
EPSILON: float = 1e-6

# M6.3 Condition classification thresholds
DEFAULT_VARI_VIGOROUS: float = 0.25
DEFAULT_VARI_MODERATE: float = 0.05

# M6.4 Chlorosis / Yellowing detection parameters (Coswosk et al., 2024)
DEFAULT_YELLOWING_HUE_MIN: float = 50.0
DEFAULT_YELLOWING_HUE_MAX: float = 75.0
DEFAULT_YELLOWING_SAT_MIN: float = 0.20

# M6.5 Necrosis / Browning detection parameters (Matyukira & Mhangara, 2025)
DEFAULT_BROWNING_MIN_RBVI: float = 0.15
DEFAULT_BROWNING_R_G_RATIO: float = 0.90

# Mock Module 4 Adapter thresholds (Peticilă et al., 2025)
DEFAULT_EXG_THRESHOLD: float = 0.04
DEFAULT_MIN_BRIGHTNESS: float = 0.08
DEFAULT_MAX_BRIGHTNESS: float = 0.95
