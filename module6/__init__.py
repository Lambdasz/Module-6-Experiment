"""Module 6: Quantitative RGB Vegetation Condition Analysis Package.

Package: module6
Platform: Lambdasz Aerial Analytics

This package provides pure functional computer vision algorithms for evaluating
the health, vigor, and visual condition of vegetation canopies from standard
visible RGB drone imagery (without NIR or multispectral sensors).

Architecture & Submodule Layout:
    - module6.constants: Numerical stability epsilons and default threshold parameters.
    - module6.types: Immutable dataclass value objects (VegetationAnalysisResult).
    - module6.color: Referentially transparent RGB-to-HSL color space conversions.
    - module6.adapter: Mock Module 4 adapter for standalone canopy isolation (ExG).
    - module6.greenness: Submodule M6.1 — VARI canopy green intensity quantification.
    - module6.spectral: Submodule M6.2 — RGB & HSL photometric/chromatic analysis.
    - module6.condition: Submodule M6.3 — Multi-tier canopy physiological classification.
    - module6.yellowing: Submodule M6.4 — Chlorosis & early senescence detection.
    - module6.browning: Submodule M6.5 — Foliar necrosis & desiccation (RBVI) detection.
    - module6.pipeline: Pure analytical orchestrator composing M6.1 through M6.5.
    - module6.io: Separated disk I/O, asset discovery, visualization rendering, and CSV export.

Scientific Research Grounding:
    1. Coswosk, G. G., et al. (2024). Utilizing Visible Band Vegetation Indices from
       Unmanned Aerial Vehicle Images for Maize Phenotyping. Remote Sensing, 16(16), 3015.
       https://doi.org/10.3390/rs16163015
    2. Peticilă, A., et al. (2025). Vegetation Indices from UAV Imagery: Emerging Tools for
       Precision Agriculture and Forest Management. AgriEngineering, 7(12), 431.
       https://doi.org/10.3390/agriengineering7120431
    3. Matyukira, C., & Mhangara, P., et al. (2025). Assessing environmental drivers of vegetation
       health using enhanced vegetation index and principal component analysis.
       Geocarto International, 40(1), 2509873.
       https://doi.org/10.1080/10106049.2025.2509873

Pydoc Usage:
    View documentation in the terminal:
        $ python -m pydoc module6
        $ python -m pydoc module6.greenness
        $ python -m pydoc module6.condition
        $ python -m pydoc module6.yellowing
        $ python -m pydoc module6.browning

    Generate HTML documentation:
        $ python -m pydoc -w module6
"""

from __future__ import annotations

from module6.adapter import mock_detect_vegetation
from module6.browning import detect_browning
from module6.color import rgb_to_hsl_pure
from module6.condition import classify_vegetation_condition
from module6.yellowing import detect_yellowing
from module6.constants import (
    DEFAULT_BROWNING_MIN_RBVI,
    DEFAULT_BROWNING_R_G_RATIO,
    DEFAULT_EXG_THRESHOLD,
    DEFAULT_VARI_MODERATE,
    DEFAULT_VARI_VIGOROUS,
    DEFAULT_YELLOWING_HUE_MAX,
    DEFAULT_YELLOWING_HUE_MIN,
    DEFAULT_YELLOWING_SAT_MIN,
    EPSILON,
)
from module6.greenness import calculate_green_intensity
from module6.io import (
    discover_image_assets,
    generate_multipanel_visualization,
    load_rgb_image,
    write_summary_csv,
)
from module6.pipeline import analyze_vegetation_image
from module6.spectral import analyze_color_characteristics
from module6.types import VegetationAnalysisResult

__all__ = [
    # Core Submodules
    "mock_detect_vegetation",
    "calculate_green_intensity",
    "analyze_color_characteristics",
    "classify_vegetation_condition",
    "detect_yellowing",
    "detect_browning",
    # Pipeline & Data Structures
    "analyze_vegetation_image",
    "VegetationAnalysisResult",
    # Color conversions
    "rgb_to_hsl_pure",
    # I/O & Visualization
    "discover_image_assets",
    "load_rgb_image",
    "generate_multipanel_visualization",
    "write_summary_csv",
    # Constants
    "EPSILON",
    "DEFAULT_VARI_VIGOROUS",
    "DEFAULT_VARI_MODERATE",
    "DEFAULT_YELLOWING_HUE_MIN",
    "DEFAULT_YELLOWING_HUE_MAX",
    "DEFAULT_YELLOWING_SAT_MIN",
    "DEFAULT_BROWNING_MIN_RBVI",
    "DEFAULT_BROWNING_R_G_RATIO",
    "DEFAULT_EXG_THRESHOLD",
]

__version__ = "1.0.0"
