# Lambdasz Aerial Analytics Platform — Module 6 (Pure Functional Rust)

## RGB Vegetation Condition Analysis (Drone Remote Sensing)

[![Rust](https://img.shields.io/badge/Rust-2021%20(1.100%2B)-orange.svg)](https://www.rust-lang.org/)
[![Functional](https://img.shields.io/badge/Paradigm-100%25%20Pure%20Functional-emerald.svg)]()
[![Arity](https://img.shields.io/badge/Max%20Arity-%E2%89%A4%202%20Params-blue.svg)]()
[![License](https://img.shields.io/badge/License-MIT-lightgrey.svg)](LICENSE)

---

## 1. Deskripsi Modul & Integrasi Langsung Modul 4

**Module 6 (`vegetation-condition-analysis`)** merupakan plugin dan pustaka analitik kondisi vegetasi berbasis citra udara RGB tampak (*visible-band UAV imagery*) pada platform **Lambdasz Aerial Analytics**. Seluruh kode Python terdahulu telah ditulis ulang menjadi **100% Pure Functional Rust Crate & Binary Plugin** yang terintegrasi langsung melalui dependensi lokal Cargo dengan **Module 4 (`rgb-vegetation-detection` / `rgb_vegetation`)** pada `@[Aerial-Analytics-Platform]`.

### Integrasi Langsung dengan `rgb_vegetation` (Modul 4)

- **Pemuat & Tipe Citra**: Memakai langsung `rgb_vegetation::load_image` dan `rgb_vegetation::RgbArray` (`[0.0, 255.0]`) disertai transformasi murni `normalize_rgb` dan `denormalize_rgb`.
- **Tiga Mode Sumber Mask Kanopi (`CanopyMaskSource`)**:
  1. **`Module4Index { method, threshold }`**: Memanggil langsung `rgb_vegetation::calculate_vegetation_index` (`ExG`, `ExR`, atau `VARI`) dan `rgb_vegetation::apply_threshold`.
  2. **`AutoChromatic(CanopyFilterConfig)`**: Isolasi kanopi kromatik otomatis ($ExG = 2g - r - b > 0.04$, $G > R$, dan rentang luminansi $0.08 < L < 0.95$).
  3. **`MaskFile(PathBuf)`**: Membaca berkas PNG masker biner eksternal hasil eksekusi plugin Modul 4.
- **Metrik Pengayaan & Georeferensi**: Memanggil `rgb_vegetation::analyze_green_pixels`, `rgb_vegetation::count_green_pixels`, `rgb_vegetation::calculate_gsd`, `rgb_vegetation::calculate_gsd_from_hfov`, `rgb_vegetation::calculate_bounds_from_gps`, serta `rgb_vegetation::calculate_bounds_from_geometry`.

---

## 2. Hukum Pemrograman Fungsional Murni & Fixed Parameter Arity

Seluruh kode sumber Rust di bawah `src/` mematuhi aturan ketat berikut:

1. **Zero Imperative Constructs**:
   - Dilarang menggunakan `let mut`, parameter `mut`, perulangan `for`, `while`, `loop`, `continue`, `break`, serta mutasi koleksi *in-place* (`.push()`, `.extend()`, `.sort_by()`, `.insert()`).
   - Seluruh transformasi dan agregasi memakai *pure iterator combinators* (`.iter()`, `.map()`, `.filter()`, `.flat_map()`, `.zip()`, `.fold()`, `.collect()`), akumulator *immutable* (`VariAccumulator`, `SpectralMeanAccumulator`, `SpectralVarianceAccumulator`, `ConditionAccumulator`, `PlotAccumulator`), produk Kartesius 2D, *ray-casting* fungsional murni, dan *Railway-Oriented Programming* (`Result`, `Option`, `?`, `.and_then()`, `.map_err()`).
2. **Fixed Parameter Arity ($\le 2$ Parameter)**:
   - Setiap fungsi dan metode di seluruh crate maksimal menerima **1 (Unary) atau 2 (Binary) parameter**, ditegakkan langsung oleh compiler melalui `clippy.toml` (`too-many-arguments-threshold = 2`) dan `#![deny(clippy::too_many_arguments)]`.
   - Parameter berelasi dibungkus ke dalam *immutable context value objects* (`CanopyView`, `VariCanopyView`, `CanopyContext`, `RasterExtent`, `AnalysisInput`, `PipelineConfig`) dan *currying* (`make_condition_classifier`, `make_yellowing_predicate`, `make_browning_predicate`).
3. **Functional Core, Imperative Shell**:
   - Seluruh submodul komputasi inti (`constants`, `error`, `types`, `color`, `adapter`, `greenness`, `spectral`, `condition`, `yellowing`, `browning`, `georef`, `zonation`, `geojson`, `pipeline`) 100% bebas dari efek samping I/O disk, variabel lingkungan, jam sistem, maupun pencetakan konsol.
   - Seluruh efek samping diisolasi di `src/io.rs`, `src/main.rs`, dan `src/bin/experiment.rs`.

---

## 3. Landasan Ilmiah (*Research Grounding*)

1. **Coswosk et al. (2024)** — *Remote Sensing*, 16(16), 3015:
   - Indeks **VARI** ($\frac{G - R}{G + R - B + \epsilon}$) berkorelasi linear tinggi ($r = 0.99$) terhadap aktivitas fotosintesis kanopi.
   - Sudut **Hue ($H$)** HSL ($r = 0.97\text{--}0.99$) paling stabil terhadap variasi eksposur drone; klorosis ditandai oleh pergeseran $50^\circ \le H \le 75^\circ$ dengan $\text{Saturation} > 0.20$.
2. **Peticilă et al. (2025)** — *AgriEngineering*, 7(12), 431:
   - Pra-masking kanopi wajib dilakukan sebelum kalkulasi indeks agar tanah terbuka dan latar belakang non-vegetasi tidak mendistorsi nilai spektral.
3. **Matyukira & Mhangara (2025)** — *Geocarto International*, 40(1), 2509873:
   - Indeks **RBVI** ($\frac{R - B}{R + B + \epsilon} > 0.15$) bersama dominansi kanal Merah ($R > 0.90 \times G$) efektif mendeteksi nekrosis dan daun kering tanpa multikolinearitas tinggi.
4. **Gitelson et al. (2002)** — *Remote Sensing of Environment*, 80(1), 76–87:
   - Formulasi asli indeks VARI yang tahan terhadap efek atmosfer dan iluminasi tampak.

---

## 4. Arsitektur Modular Proyek

```text
Module-6-Experiment/
├── Cargo.toml                  # Konfigurasi crate & tautan lokal ke Modul 4
├── clippy.toml                 # Penegakan aritas parameter <= 2
├── rustfmt.toml                # Standar pemformatan Rust konsisten
├── manifest.json               # Kontrak manifest plugin Module 2
├── parameters.json             # Skema parameter UI & eksekusi plugin
├── inputs.json                 # Persyaratan citra masukan & dukungan AOI
├── outputs.json                # Skema metrik & artefak luaran
├── execution_payload.json      # Contoh payload eksekusi Module 2
├── execution_result.json       # Contoh hasil eksekusi Module 2
├── assets/                     # Dataset citra drone masukan
├── experiment_results/         # Panel komparatif 2x3 PNG, masker layer, & CSV
└── src/
    ├── lib.rs                  # Root crate, lint strict, & re-export publik
    ├── constants.rs            # Konstanta EPSILON (1e-6) & nilai baku ilmiah
    ├── error.rs                # PluginError (thiserror) & konversi galat Modul 4
    ├── types.rs                # Value objects immutable & akumulator fold murni
    ├── color.rs                # Konversi RGB <-> HSL & primitif VARI/RBVI/ExG
    ├── adapter.rs              # Jembatan langsung rgb_vegetation & isolasi kanopi
    ├── greenness.rs            # M6.1: Grid VARI kontinu & rata-rata kanopi
    ├── spectral.rs             # M6.2: Statistik mean/std RGB & Hue/Sat HSL
    ├── condition.rs            # M6.3: Klasifikasi 3 kelas & kondisi dominan
    ├── yellowing.rs            # M6.4: Deteksi klorosis / penguningan daun
    ├── browning.rs             # M6.5: Deteksi nekrosis / pencokelatan daun
    ├── georef.rs               # Georeferensi via Modul 4 & ray-casting murni
    ├── zonation.rs             # M6.6 & M6.7: Zonasi grid & pemeringkatan plot
    ├── geojson.rs              # Pembangun GeoJSON FeatureCollection murni
    ├── pipeline.rs             # Orkestrator pipeline analitik murni M6.1–M6.7
    ├── io.rs                   # Batas I/O, renderer PNG 2x3 murni, CSV & JSON
    ├── main.rs                 # Entrypoint CLI plugin Module 2
    └── bin/
        └── experiment.rs       # Runner eksperimen batch (assets/ -> experiment_results/)
```

---

## 5. Panduan Eksekusi

### A. Menjalankan Eksperimen Batch Mandiri (`experiment`)

```powershell
# Mode default (AutoChromatic ExG + luminansi + integrasi metrik & pemuat Modul 4)
cargo run --release --bin experiment

# Mode mesin indeks Modul 4 secara langsung (ExG / ExR / VARI)
cargo run --release --bin experiment -- --mask-source module4 --method ExG --threshold 0.10
```

Artefak yang dihasilkan di `./experiment_results/`:
- `{stem}_module6_analysis.png` — Panel komparatif 2x3 resolusi tinggi yang dirender murni di Rust.
- `{stem}_condition_map.png`, `{stem}_yellowing_mask.png`, `{stem}_browning_mask.png` — Layer PNG individual transparan.
- `module6_experiment_summary.csv` — Tabel rekapitulasi 11 metrik untuk seluruh citra.

### B. Menjalankan Plugin CLI Kontrak Module 2 (`main`)

```powershell
# 1. Uji kesiapan & dependensi plugin
cargo run --release --bin main -- --healthcheck

# 2. Eksekusi pipeline berbasis payload JSON
cargo run --release --bin main -- --input execution_payload.json --output execution_result.json
```

### C. Membaca Dokumentasi API & Doctest (`rustdoc`)

```powershell
# Membangun dokumentasi HTML lengkap (termasuk item privat) dan membukanya di browser
cargo doc --no-deps --document-private-items --open

# Menjalankan seluruh unit test dan contoh kode dokumentasi (doctests)
cargo test
cargo test --doc
```

---

## 6. Gerbang Verifikasi (*Verification Gates*)

```powershell
# 1. Audit Zero Imperative Keywords (wajib 0 temuan)
Select-String -Path "src\*.rs","src\**\*.rs" -Pattern "\blet\s+mut\b|\bfor\s+|\bwhile\s+|\bloop\b|\.push\(|\.extend\("

# 2. Formatting & Strict Clippy (Arity <= 2)
cargo fmt --check
cargo clippy --all-targets -- -D warnings -D clippy::too_many_arguments

# 3. Unit Tests, Doctests, & Rustdoc Build
cargo test
cargo test --doc
cargo doc --no-deps --document-private-items

# 4. Verifikasi read-only boundary pada Aerial-Analytics-Platform (wajib kosong)
git -C "../Aerial-Analytics-Platform" status --short
```

## 7. Hasil Uji Eksperimental Terverifikasi (Pure Rust)

Seluruh sampel citra pada `assets/` dievaluasi menggunakan binary `experiment` (mode `AutoChromatic`, threshold VARI sehat `0.25` dan stress `0.05`):

| Sampel | Total Piksel | Piksel Kanopi | Cakupan (%) | Mean VARI | Mean Hue (°) | Vigorous (%) | Moderate Stress (%) | Severe Stress (%) | Yellowing (%) | Browning (%) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `IMG_SAMPLE_1.jpeg` | 1,920,000 | 284,507 | 14.8181 | 0.1231 | 90.94 | 6.29 | 69.17 | 24.53 | 2.15 | 3.92 |
| `IMG_SAMPLE_2.jpeg` | 1,228,800 | 351,730 | 28.6239 | 0.0663 | 76.36 | 0.91 | 52.77 | 46.32 | 27.13 | 23.31 |
| `IMG_SAMPLE_3.jpeg` | 1,228,800 | 151,081 | 12.295 | 0.0834 | 76.86 | 1.48 | 65.31 | 33.21 | 33.52 | 32.28 |
| `IMG_SAMPLE_4.jpeg` | 1,228,800 | 115,017 | 9.3601 | 0.0752 | 80.57 | 0.76 | 62.68 | 36.56 | 17.86 | 20.75 |
| `IMG_SAMPLE_5.jpeg` | 1,228,800 | 269,897 | 21.9643 | 0.0973 | 91.81 | 3.49 | 68.72 | 27.78 | 2.93 | 5.68 |

**Interpretasi Agronomi Singkat:**
- **`IMG_SAMPLE_1.jpeg` & `IMG_SAMPLE_5.jpeg`**: Menunjukkan kondisi vegetasi yang relatif sehat dengan rata-rata Hue hijau optimal (~91°), `mean_vari` tertinggi (`0.1231` dan `0.0973`), serta persentase gejala klorosis/kuning (`2.15%` dan `2.93%`) dan nekrosis/coklat (`3.92%` dan `5.68%`) yang rendah.
- **`IMG_SAMPLE_2.jpeg`, `IMG_SAMPLE_3.jpeg`, & `IMG_SAMPLE_4.jpeg`**: Menunjukkan pergeseran Hue ke rentang hijau-kuning (`76.36°–80.57°`), `mean_vari` lebih rendah (`0.0663–0.0834`), porsi stres berat yang lebih tinggi (`33.21%–46.32%`), serta deteksi klorosis (`17.86%–33.52%`) dan pencoklatan/nekrosis (`20.75%–32.28%`) yang signifikan.
