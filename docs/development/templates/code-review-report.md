# Code review report

> Use one report per review pass. Record the exact head SHA; findings and CI status are invalidated by later commits until rechecked.

## Review metadata

- **Repository:** `lucas-manoguerra/Candela`
- **PR:** <!-- URL and number -->
- **Issue:** <!-- URL and number -->
- **Base:** <!-- branch and SHA -->
- **Head reviewed:** <!-- branch and exact SHA -->
- **Reviewer:** <!-- name / ChatGPT model -->
- **Review date:** <!-- YYYY-MM-DD -->
- **Reference version:** <!-- e.g. Lightweight Charts v5.3.0, or N/A -->

## Verdict

<!-- Approve / Request changes / Needs information / Not ready -->

Rationale:

## Findings

<!-- Put actionable findings first, ordered P0, P1, P2, P3. Copy this block per finding. -->

### [P#] <!-- Short, specific title -->

- **Location:** `path/to/file.rs:line-line`
- **Scenario:**
- **Problem:**
- **Impact:**
- **Suggested fix:**
- **Status:** <!-- Open / Fixed and re-reviewed / Accepted with tracked issue -->

<!-- If none: No confirmed actionable findings. -->

## Acceptance criteria

| Criterion | Status (Met / Not met / Unverified) | Evidence |
| --- | --- | --- |
| <!-- Criterion 1 --> | | |

## Validation and CI

- **Exact head SHA:**
- **Formatting:** <!-- Pass / Fail / Pending / Not run -->
- **Clippy:** <!-- Pass / Fail / Pending / Not run -->
- **Tests (Linux):** <!-- Pass / Fail / Pending / Not run -->
- **Tests (Windows):** <!-- Pass / Fail / Pending / Not run -->
- **Tests (macOS):** <!-- Pass / Fail / Pending / Not run -->
- **MSRV:** <!-- Pass / Fail / Pending / Not run -->
- **Documentation/package:** <!-- Pass / Fail / Pending / Not run -->
- **Dependency/security checks:** <!-- Pass / Fail / Pending / Not run -->
- **Other required checks:**

Commands actually run and results:

## Regression-test assessment

- **Covered:**
- **Missing:**
- **Merge-blocking gaps:**
- **Recommended follow-ups:**

## Non-blocking suggestions and questions

- <!-- Clearly distinguish suggestions from defects. -->

## Residual risks and review limits

- <!-- Missing context, inaccessible reference source, unverified platform, etc. -->

## Merge recommendation

- [ ] Objective and acceptance criteria are met.
- [ ] No unresolved P0/P1 findings remain.
- [ ] P2 findings are fixed or explicitly accepted and tracked.
- [ ] All required CI/CD checks pass for the exact head SHA.
- [ ] Latest changes have been re-reviewed.

**Recommendation:** <!-- Merge / Do not merge / Wait for information -->
