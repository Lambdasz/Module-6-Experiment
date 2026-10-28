"""I/O and Visualization Utilities for Module 6.

Module: module6.io
Platform: Lambdasz Aerial Analytics

This module encapsulates all disk read/write, file system discovery, and
Matplotlib visualization rendering operations, keeping them strictly decoupled
from the pure computational mathematical submodules.

Functions:
    discover_image_assets: Scans directories recursively for drone imagery assets.
    load_rgb_image: Reads an image from disk and converts to normalized float32 RGB.
    generate_multipanel_visualization: Renders and saves 2x3 high-resolution comparative panel.
    write_summary_csv: Writes analytical summary metrics to CSV table.
"""

from __future__ import annotations

import csv
from pathlib import Path
from typing import List, Optional, Union
import cv2
import matplotlib.colors as mcolors
import matplotlib.patches as mpatches
import matplotlib.pyplot as plt
import numpy as np

from module6.types import VegetationAnalysisResult


def discover_image_assets(root_dir: str = ".") -> List[Path]:
    """Dynamically discover UAV aerial image assets recursively.

    Scans the specified root directory and all subdirectories for valid image files
    with extensions .jpg, .jpeg, .png, and .webp. Automatically excludes version control
    and result output directories.

    Args:
        root_dir (str, optional): Root directory to initiate recursive scan. Defaults to ".".

    Returns:
        List[Path]: Sorted list of discovered image Paths.

    Example:
        >>> from module6.io import discover_image_assets
        >>> assets = discover_image_assets(".")
        >>> isinstance(assets, list)
        True
    """
    valid_extensions = {".jpg", ".jpeg", ".png", ".webp"}
    ignore_patterns = {".git", "experiment_results", "__pycache__", ".ipynb_checkpoints"}

    discovered: List[Path] = []
    for item in Path(root_dir).rglob("*"):
        if item.is_file() and item.suffix.lower() in valid_extensions:
            if not any(part in ignore_patterns for part in item.parts):
                discovered.append(item)

    return sorted(discovered)


def load_rgb_image(image_path: Union[str, Path]) -> Optional[np.ndarray]:
    """Read an image file from disk and return a normalized float32 RGB array.

    Args:
        image_path (Union[str, Path]): Path to the target image file.

    Returns:
        Optional[np.ndarray]: Normalized float32 RGB array of shape (H, W, 3) in [0.0, 1.0],
            or None if the image could not be loaded.

    Example:
        >>> from module6.io import load_rgb_image
        >>> img = load_rgb_image("assets/IMG_SAMPLE_1.jpeg")
        >>> img is not None
        True
    """
    path_str = str(image_path)
    bgr_img = cv2.imread(path_str)
    if bgr_img is None:
        return None

    rgb_uint8 = cv2.cvtColor(bgr_img, cv2.COLOR_BGR2RGB)
    rgb_float = rgb_uint8.astype(np.float32) / 255.0
    return rgb_float


def generate_multipanel_visualization(
    result: VegetationAnalysisResult,
    output_dir: Path,
    dpi: int = 200,
) -> Path:
    """Render and save a publication-grade 2x3 multi-panel comparative figure.

    Generates a 6-panel scientific analysis visualization:
        1. Original Drone RGB Imagery
        2. Mock M4 Vegetation Canopy Mask Overlay
        3. M6.1 VARI Greenness Intensity Map (Heatmap with colorbar)
        4. M6.3 Canopy Condition Classification Map (Vigorous / Moderate / Severe)
        5. M6.4 Foliar Chlorosis / Yellowing Mask Overlay
        6. M6.5 Necrosis / Browning Mask Overlay

    Args:
        result (VegetationAnalysisResult): Analysis result container.
        output_dir (Path): Destination folder for the generated plot.
        dpi (int, optional): Image resolution in dots per inch. Defaults to 200.

    Returns:
        Path: Path to the saved visualization image file.
    """
    output_dir.mkdir(parents=True, exist_ok=True)
    stem = Path(result.image_name).stem
    save_path = output_dir / f"{stem}_module6_analysis.png"

    fig, axes = plt.subplots(2, 3, figsize=(18, 12), dpi=dpi)
    fig.patch.set_facecolor("#0F172A")  # Dark slate navy background

    title_text = (
        f"Lambdasz Aerial Analytics — Module 6 Vegetation Condition Analysis\n"
        f"Asset: {result.image_name} | Canopy Coverage: {result.vegetation_coverage_pct:.2f}% | "
        f"Mean VARI: {result.mean_vari:.3f} | Mean Hue: {result.color_metrics['mean_hue_deg']:.1f}°"
    )
    fig.suptitle(title_text, fontsize=15, fontweight="bold", color="#F8FAFC", y=0.98)

    for ax in axes.flat:
        ax.set_facecolor("#1E293B")
        ax.tick_params(colors="#94A3B8", labelsize=8)
        for spine in ax.spines.values():
            spine.set_color("#334155")

    # Panel 1: Original Aerial Image
    axes[0, 0].imshow(result.rgb_img)
    axes[0, 0].set_title("1. Original Drone RGB Imagery", fontsize=11, fontweight="bold", color="#38BDF8")
    axes[0, 0].axis("off")

    # Panel 2: Mock M4 Vegetation Mask Overlay
    gray_bg = np.dot(result.rgb_img[..., :3], [0.2989, 0.5870, 0.1140])
    gray_rgb = np.stack([gray_bg] * 3, axis=-1) * 0.4
    emerald_color = np.array([0.13, 0.77, 0.36], dtype=np.float32)
    m4_overlay = np.where(result.mask[..., None], result.rgb_img * 0.4 + emerald_color * 0.6, gray_rgb)

    axes[0, 1].imshow(np.clip(m4_overlay, 0.0, 1.0))
    axes[0, 1].set_title(
        f"2. Mock M4 Vegetation Canopy Mask\nCoverage: {result.vegetation_coverage_pct:.2f}% ({result.vegetation_pixels:,} px)",
        fontsize=11,
        fontweight="bold",
        color="#4ADE80",
    )
    axes[0, 1].axis("off")

    # Panel 3: M6.1 VARI Greenness Heatmap
    vari_masked = np.ma.masked_where(~result.mask, result.vari_grid)
    cmap_vari = plt.get_cmap("RdYlGn").copy()
    cmap_vari.set_bad(color="#1E293B")
    im3 = axes[0, 2].imshow(vari_masked, cmap=cmap_vari, vmin=-0.1, vmax=0.45)
    cbar3 = fig.colorbar(im3, ax=axes[0, 2], fraction=0.046, pad=0.04)
    cbar3.set_label("VARI Index Value", color="#F8FAFC", fontsize=9)
    cbar3.ax.tick_params(colors="#94A3B8", labelsize=8)
    axes[0, 2].set_title(
        f"3. M6.1 VARI Greenness Intensity Map\nMean VARI: {result.mean_vari:.3f} (Coswosk et al., 2024)",
        fontsize=11,
        fontweight="bold",
        color="#A3E635",
    )
    axes[0, 2].axis("off")

    # Panel 4: M6.3 Condition Classification Map
    discrete_colors = ["#1E293B", "#EF4444", "#F59E0B", "#10B981"]
    cmap_classes = mcolors.ListedColormap(discrete_colors)
    bounds = [-0.5, 0.5, 1.5, 2.5, 3.5]
    norm_classes = mcolors.BoundaryNorm(bounds, cmap_classes.N)

    axes[1, 0].imshow(result.classified_grid, cmap=cmap_classes, norm=norm_classes)
    legend_patches = [
        mpatches.Patch(color="#10B981", label=f"Vigorous (VARI >= 0.25): {result.condition_stats['vigorous_pct']:.1f}%"),
        mpatches.Patch(color="#F59E0B", label=f"Moderate Stress (0.05-0.25): {result.condition_stats['moderate_stress_pct']:.1f}%"),
        mpatches.Patch(color="#EF4444", label=f"Severe Stress (VARI < 0.05): {result.condition_stats['severe_stress_pct']:.1f}%"),
        mpatches.Patch(color="#1E293B", label="Non-vegetation"),
    ]
    axes[1, 0].legend(
        handles=legend_patches,
        loc="lower right",
        fontsize=8,
        facecolor="#0F172A",
        edgecolor="#334155",
        labelcolor="#F8FAFC",
    )
    axes[1, 0].set_title("4. M6.3 Canopy Condition Classification", fontsize=11, fontweight="bold", color="#FCD34D")
    axes[1, 0].axis("off")

    # Panel 5: M6.4 Yellowing / Chlorosis Mask
    yellow_highlight = np.array([1.0, 0.90, 0.05], dtype=np.float32)
    yellow_overlay = np.where(
        result.yellowing_mask[..., None],
        result.rgb_img * 0.3 + yellow_highlight * 0.7,
        result.rgb_img * 0.6,
    )
    axes[1, 1].imshow(np.clip(yellow_overlay, 0.0, 1.0))
    axes[1, 1].set_title(
        f"5. M6.4 Foliar Chlorosis / Yellowing\nDetected: {result.yellowing_pct:.2f}% (Hue 50°-75°)",
        fontsize=11,
        fontweight="bold",
        color="#FACC15",
    )
    axes[1, 1].axis("off")

    # Panel 6: M6.5 Browning / Necrosis Mask
    brown_highlight = np.array([0.95, 0.35, 0.05], dtype=np.float32)
    brown_overlay = np.where(
        result.browning_mask[..., None],
        result.rgb_img * 0.3 + brown_highlight * 0.7,
        result.rgb_img * 0.6,
    )
    axes[1, 2].imshow(np.clip(brown_overlay, 0.0, 1.0))
    axes[1, 2].set_title(
        f"6. M6.5 Necrosis / Browning Mask\nDetected: {result.browning_pct:.2f}% (RBVI > 0.15 & R > 0.9G)",
        fontsize=11,
        fontweight="bold",
        color="#FB923C",
    )
    axes[1, 2].axis("off")

    plt.tight_layout(rect=[0, 0.03, 1, 0.95])
    plt.savefig(save_path, facecolor=fig.get_facecolor(), edgecolor="none", dpi=dpi)
    plt.close(fig)

    return save_path


def write_summary_csv(
    results: List[VegetationAnalysisResult],
    output_path: Path,
) -> None:
    """Export analytical summary metrics to a standardized CSV report file.

    Columns:
        [image_name, total_pixels, vegetation_pixels, vegetation_coverage_pct,
         mean_vari, mean_hue_deg, vigorous_pct, moderate_stress_pct,
         severe_stress_pct, yellowing_pct, browning_pct]

    Args:
        results (List[VegetationAnalysisResult]): List of analysis result containers.
        output_path (Path): Destination CSV file path.
    """
    output_path.parent.mkdir(parents=True, exist_ok=True)
    fieldnames = [
        "image_name",
        "total_pixels",
        "vegetation_pixels",
        "vegetation_coverage_pct",
        "mean_vari",
        "mean_hue_deg",
        "vigorous_pct",
        "moderate_stress_pct",
        "severe_stress_pct",
        "yellowing_pct",
        "browning_pct",
    ]

    with open(output_path, mode="w", newline="", encoding="utf-8") as f:
        writer = csv.DictWriter(f, fieldnames=fieldnames)
        writer.writeheader()
        for res in results:
            writer.writerow({
                "image_name": res.image_name,
                "total_pixels": res.total_pixels,
                "vegetation_pixels": res.vegetation_pixels,
                "vegetation_coverage_pct": round(res.vegetation_coverage_pct, 4),
                "mean_vari": round(res.mean_vari, 4),
                "mean_hue_deg": round(res.color_metrics["mean_hue_deg"], 2),
                "vigorous_pct": round(res.condition_stats["vigorous_pct"], 2),
                "moderate_stress_pct": round(res.condition_stats["moderate_stress_pct"], 2),
                "severe_stress_pct": round(res.condition_stats["severe_stress_pct"], 2),
                "yellowing_pct": round(res.yellowing_pct, 2),
                "browning_pct": round(res.browning_pct, 2),
            })
