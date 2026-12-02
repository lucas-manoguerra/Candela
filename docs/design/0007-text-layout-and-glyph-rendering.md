# ADR 0007: Text layout and glyph rendering boundary

- Status: proposed

## Context

Candela scenes currently contain formatted label strings and screen positions. Series-marker label geometry can be derived through a host-provided width/height callback (`SeriesMarkerTextMetrics`), while each framework example renders text with its own text API. This creates inconsistent font metrics, fallback behavior, shaping, baselines, antialiasing, and DPI handling across hosts.

Text is not one indivisible operation. Candela needs deterministic measurement/layout for axes and overlays, glyph shaping/rasterization, and a way to submit glyphs to both GPU and CPU/offscreen renderers. A GPU-only text library cannot be the only text contract because offscreen CPU output and non-wgpu hosts are part of the selected architecture (ADR 0006).

## Decision

Keep text semantics and layout behind a Candela-owned abstraction, split into these stages:

1. **Text request/style:** content, font family/fallback request, weight, slant, size, letter spacing, alignment, direction, locale, and logical/physical scale context.
2. **Text layout/measurement:** line metrics, advance, ink bounds, baseline, clusters, and positioned glyph IDs. Layout must be usable headlessly and without a GPU.
3. **Glyph rasterization/cache:** converts positioned glyphs into coverage/color images or backend-neutral glyph image descriptors. Cache keys include font identity/version, glyph ID, variation axes, raster size, subpixel phase, hinting/render mode, and device scale where relevant.
4. **Text rendering adapter:** uploads or composites glyph images/atlases into a render target. GPU atlas management must remain separate from core layout.

The public/core API must not expose `cosmic_text`, `glyphon`, `glyph_brush`, `wgpu`, or a specific framework's font types. Backend adapters may use them behind optional features/crates.

## Candidate evaluation

| Candidate | Strengths | Limits / risks | Proposed role |
|---|---|---|---|
| Glyphon | Direct wgpu text rendering; uses COSMIC Text for shaping/layout and an atlas; can render into an existing wgpu render pass | Tied to wgpu; does not by itself provide Candela's CPU/offscreen contract; version compatibility with wgpu must be pinned and tested | Leading GPU text adapter candidate, if "Glyph" means Glyphon |
| COSMIC Text directly | Shaping, font discovery/fallback, layout, metrics; can be used independently of wgpu; SwashCache supports glyph rasterization | Candela must own the atlas/GPU upload and renderer integration if not using Glyphon; mutable font-system/cache lifecycle must be managed | Leading layout/measurement candidate and CPU raster experiment |
| Swash | Font shaping/rasterization building block and glyph image production | Lower-level; font discovery/layout/fallback responsibilities need separate components | Rasterization candidate beneath a Candela-owned text service |
| glyph_brush / wgpu_glyph / wgpu_text | Existing glyph positioning/cache and wgpu drawing ecosystem | Different shaping/fallback and dependency model; verify current maintenance and API compatibility before adoption | Benchmark/control candidate, not default |
| fontdue / ab_glyph | Lightweight CPU rasterization and simple glyph metrics | Not a full shaping/layout/fallback solution by themselves | Minimal CPU fallback/control candidate |
| Host-native text APIs | Natural integration with each framework and platform | Inconsistent metrics and appearance across hosts; complicates cross-backend visual parity | Temporary compatibility adapters, not the canonical text layout contract |

## Recommendation

Prototype **COSMIC Text + Swash for shared text shaping/measurement and CPU glyph rasterization**, with **Glyphon as the first GPU atlas/rendering adapter candidate**. Keep the core interface independent of both. Compare against at least one simpler CPU rasterizer and one alternate GPU path before committing to a production dependency.

If the intended library is `glyphon` (rather than a crate literally named `glyph`), this ADR treats it as the GPU text renderer. Glyphon is not a substitute for the complete text-layout contract or CPU fallback.

## Required benchmark corpus

- Latin numeric axes, negative values, decimal precision, currency and percentage symbols.
- Mixed scripts and fallback: Latin, Cyrillic, Greek, Arabic/RTL, Devanagari, Japanese, Korean, and Simplified/Traditional Chinese.
- Combining marks, ligatures, emoji/color glyphs where supported, and long labels.
- Font sizes at fractional scales and DPR 1.0, 1.25, 1.5, 1.75, 2.0, and 3.0.
- Cold and warm shaping/layout/raster caches; repeated labels; changing last-price/crosshair labels; many unique marker labels.
- Measure width/height/baseline accuracy, shaping/layout latency, raster latency, atlas misses/evictions, upload bytes, draw calls, CPU/GPU time, and visual output.

## Consequences

- Candela owns a stable text request/layout contract and deterministic test fixtures.
- GPU text acceleration can be replaced without changing chart semantics.
- CPU/offscreen rendering remains possible without initializing a GPU.
- Host-native text remains usable as a temporary bridge, but its metrics must be supplied through the same layout interface and visual differences must be tracked.
- Font discovery policy, bundled/system font policy, licensing, and deterministic testing require explicit decisions before release.

## References

- https://docs.rs/glyphon/latest/glyphon/
- https://docs.rs/cosmic-text/latest/cosmic_text/
- https://github.com/pop-os/cosmic-text
- https://docs.rs/swash/latest/swash/
- https://docs.rs/fontdue/latest/fontdue/
- https://docs.rs/ab_glyph/latest/ab_glyph/
- https://docs.rs/wgpu_glyph/latest/wgpu_glyph/
