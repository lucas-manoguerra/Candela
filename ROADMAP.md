# Roadmap

This roadmap describes project milestones, not guaranteed delivery dates.

## Phase 1 — Standalone foundation

- [x] Create the independent Candela repository.
- [x] Establish Cargo metadata, licensing, governance, and contribution policies.
- [x] Extract the native chart crate from the application workspace.
- [x] Establish cross-platform CI, MSRV checks, Rustdoc, and package validation.
- [ ] Complete standalone API review and renderer integration migration.
- [ ] Complete release and dependency policy audits.

## Phase 2 — Behavioral parity

- [ ] Track every supported upstream v5.3.0 behavior with an explicit parity issue.
- [x] Integrate calendar-aware weighted tick selection and collision-aware time-axis spacing.
- [ ] Complete renderer-measured time-label widths, adaptive edge alignment, and upstream-equivalent range-boundary behavior.
- [ ] Complete pane lifecycle and multiple-pane composition (model registry, series assignment, weighted pane rectangles, and independent per-pane vertical viewports are implemented; pane-aware axes, autoscale aggregation, and crosshair/grid composition remain).
- [ ] Complete price-scale and overlay behavior, including independent histogram rendering and remaining series-specific scale semantics.
- [ ] Complete crosshair, marker, and series option semantics.
- [ ] Add remaining upstream series types and extension contracts.
- [ ] Document intentional differences.

## Phase 3 — Ecosystem and integrations

- [ ] Publish renderer adapter contracts and a reference adapter.
- [ ] Add integration examples for host applications.
- [ ] Finalize feature flags and dependency boundaries.
- [ ] Expand property-based and cross-platform regression coverage.
- [ ] Establish performance baselines after parity gates are met.

## Phase 4 — Public release

- [ ] Complete public API and Rustdoc review.
- [ ] Complete security, license, and supply-chain review.
- [ ] Validate package contents and crates.io metadata.
- [ ] Publish an initial pre-1.0 crate.
- [ ] Establish a compatibility and deprecation policy.
- [ ] Define the criteria for a 1.0 release.