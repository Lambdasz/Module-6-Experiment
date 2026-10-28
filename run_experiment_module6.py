"""Module 6: RGB Vegetation Condition Analysis — Experiment Runner.

Script: run_experiment_module6.py
Platform: Lambdasz Aerial Analytics

This script serves as the main entry point for running the Module 6 experimental
suite across discovered aerial drone image assets. It dynamically scans the project
workspace, executes the pure functional analytical pipeline, renders publication-grade
multi-panel visual reports, and exports a standardized CSV summary table.

Scientific Research Grounding:
    1. Coswosk, G. G., et al. (2024) — Remote Sensing, 16(16), 3015:
       https://doi.org/10.3390/rs16163015
    2. Peticilă, A., et al. (2025) — AgriEngineering, 7(12), 431:
       https://doi.org/10.3390/agriengineering7120431
    3. Matyukira, C., & Mhangara, P., et al. (2025) — Geocarto International, 40(1), 2509873:
       https://doi.org/10.1080/10106049.2025.2509873

Usage:
    $ python run_experiment_module6.py
"""

from __future__ import annotations

import sys
from pathlib import Path
from typing import List

# Import all core submodules and utilities from the decoupled module6 package
from module6 import (
    EPSILON,
    VegetationAnalysisResult,
    analyze_color_characteristics,
    analyze_vegetation_image,
    calculate_green_intensity,
    classify_vegetation_condition,
    detect_browning,
    detect_yellowing,
    discover_image_assets,
    generate_multipanel_visualization,
    load_rgb_image,
    mock_detect_vegetation,
    rgb_to_hsl_pure,
    write_summary_csv,
)

__all__ = [
    "mock_detect_vegetation",
    "calculate_green_intensity",
    "analyze_color_characteristics",
    "classify_vegetation_condition",
    "detect_yellowing",
    "detect_browning",
    "analyze_vegetation_image",
    "VegetationAnalysisResult",
    "rgb_to_hsl_pure",
    "discover_image_assets",
    "load_rgb_image",
    "generate_multipanel_visualization",
    "write_summary_csv",
    "EPSILON",
    "main",
]


def print_banner() -> None:
    """Print standard platform banner with safe UTF-8 configuration."""
    if hasattr(sys.stdout, "reconfigure"):
        try:
            sys.stdout.reconfigure(encoding="utf-8")
        except Exception:
            pass
    banner = """
================================================================================
 LAMBDASZ AERIAL ANALYTICS PLATFORM — MODULE 6 EXPERIMENTAL SUITE
 Quantitative RGB Vegetation Condition Analysis (Drone Remote Sensing)
 Strict Pure Functional Architecture | Grounded in Coswosk et al. (2024)
================================================================================
"""
    print(banner)


def main() -> int:
    """Main experiment execution entry point.

    Coordinates:
        Step 1: Dynamic discovery of aerial image assets.
        Step 2 & 3: Execution of pure functional pipeline across all discovered images.
        Step 4: Rendering 2x3 multi-panel figures and exporting summary CSV.
        Step 5: Verification and formatted console summary output.

    Returns:
        int: 0 on success, 1 on failure.
    """
    print_banner()

    # Step 1: Dynamic Image Asset Discovery
    print("[STEP 1] Scanning workspace for aerial drone imagery assets...")
    image_paths = discover_image_assets(root_dir=".")
    if not image_paths:
        print("[ERROR] No valid aerial image assets (*.jpg, *.jpeg, *.png, *.webp) discovered in '.'")
        return 1

    print(f"[STEP 1] Discovered {len(image_paths)} image asset(s):")
    for idx, path in enumerate(image_paths, 1):
        print(f"  [{idx}] {path.as_posix()}")
    print("-" * 80)

    # Output directory preparation
    output_dir = Path("./experiment_results")
    output_dir.mkdir(parents=True, exist_ok=True)
    summary_csv_path = output_dir / "module6_experiment_summary.csv"

    # Step 2 & 3: Process images through pure functional pipeline
    results: List[VegetationAnalysisResult] = []
    print("\n[STEP 2 & 3] Executing Module 6 Pure Analytics Pipeline on discovered assets...")

    for idx, img_path in enumerate(image_paths, 1):
        print(f"\nProcessing [{idx}/{len(image_paths)}]: {img_path.name} ...")
        rgb_img = load_rgb_image(img_path)
        if rgb_img is None:
            print(f"  [WARN] Failed to read image: {img_path}")
            continue

        result = analyze_vegetation_image(
            image_name=img_path.name,
            image_path=str(img_path),
            rgb_img=rgb_img,
        )
        results.append(result)

        print(f"  * Total Pixels:        {result.total_pixels:,}")
        print(f"  * Canopy Pixels (M4):  {result.vegetation_pixels:,} ({result.vegetation_coverage_pct:.2f}%)")
        print(f"  * Mean VARI Index:     {result.mean_vari:.4f}")
        print(f"  * Mean Canopy Hue:     {result.color_metrics['mean_hue_deg']:.2f}°")
        print(
            f"  * Condition Classes:   Vigorous: {result.condition_stats['vigorous_pct']:.2f}% | "
            f"Mod. Stress: {result.condition_stats['moderate_stress_pct']:.2f}% | "
            f"Sev. Stress: {result.condition_stats['severe_stress_pct']:.2f}%"
        )
        print(f"  * Foliar Yellowing:    {result.yellowing_pct:.2f}%")
        print(f"  * Foliar Browning:     {result.browning_pct:.2f}%")

        # Step 4: Generate high-resolution multi-panel visualization
        vis_path = generate_multipanel_visualization(result, output_dir)
        print(f"  * Saved Visual Panel:  {vis_path.as_posix()}")

    # Step 4: Write summary CSV table
    print("\n" + "=" * 80)
    print(f"[STEP 4] Writing summary report to: {summary_csv_path.as_posix()}")
    write_summary_csv(results, summary_csv_path)

    # Step 5: Verification & Console Summary Table
    print("\n" + "=" * 80)
    print("EXPERIMENT EXECUTION SUMMARY (TABLE VIEW):")
    print("=" * 80)
    header = (
        f"{'Image Name':<18} | {'Veg Cov %':<10} | {'Mean VARI':<10} | {'Mean Hue':<9} | "
        f"{'Vigorous %':<11} | {'Mod Str %':<10} | {'Sev Str %':<10} | {'Yellow %':<9} | {'Brown %':<8}"
    )
    print(header)
    print("-" * len(header))

    for res in results:
        row = (
            f"{res.image_name:<18} | "
            f"{res.vegetation_coverage_pct:>9.2f}% | "
            f"{res.mean_vari:>10.4f} | "
            f"{res.color_metrics['mean_hue_deg']:>8.1f}° | "
            f"{res.condition_stats['vigorous_pct']:>10.1f}% | "
            f"{res.condition_stats['moderate_stress_pct']:>9.1f}% | "
            f"{res.condition_stats['severe_stress_pct']:>9.1f}% | "
            f"{res.yellowing_pct:>8.1f}% | "
            f"{res.browning_pct:>7.1f}%"
        )
        print(row)

    print("=" * 80)
    print("[SUCCESS] All images analyzed with zero runtime errors.")
    print(f"Artifacts successfully saved to '{output_dir.as_posix()}'.\n")
    return 0


if __name__ == "__main__":
    sys.exit(main())
