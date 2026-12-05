# WinDiff UI Audit

**Method note.** The mandated model (`kilo/kilo-auto/free`) has no image-input capability, so
human-style visual inspection of screenshots is not possible in this environment. Per the task's
instruction, visual verification is performed with a **free local programmatic image-analysis
tool** (`audit.py`: palette histograms, WCAG contrast ratios, content margins, text density,
edge-clipping) plus **source-level review** of the egui widget tree. This is metric-based
evidence, not a claim of human visual acceptance. Screenshots are captured with Win32
`PrintWindow` and stored locally outside version control.

---

## Initial assessment (baseline commit `0187668`)

### Measured baseline (default Compare screen, 976×679 client)

- Canvas near-white `#FEFEFF` ≈ 71%, sidebar `#F0F8F8` ≈ 17%.
- Dark text `#000000` ≈ 2.7% at **20.8:1** contrast (readable).
- Blue accent `#2060E8` present but sparse.
- Full-bleed panels (content touches all edges by design).

### Source-level deficiencies (from code review)

1. **No spacing system.** Dozens of hardcoded `add_space(8.0/12.0/16.0/24.0/60.0)` and
   `Margin::symmetric(16,12)` scattered across every screen; no 4px token grid.
2. **Inconsistent color values.** Palette consts differ from the documented target
   (`TEXT=#1E293B` vs `#0F172A`, `BORDER=#DCE4EE` vs `#E2E8F0`, `SIDEBAR=#F5F8FC` vs
   `#F1F5F9`); `ThemeColors` duplicates the palette.
3. **Weak typographic hierarchy.** Only Heading/Body/Mono/Small/Button; section heading size
   (17) hardcoded inline; no subtitle/section/micro roles; default egui font (not Segoe UI).
4. **Oversized summary cards.** Compare screen renders six large `summary_card`s that consume
   table space (violates density guidance).
5. **Navigation hierarchy flat.** Six equally-weighted items in declaration order with
   inherited Explorer pages (Overview/Folder types/Advanced/Registry browser) listed before the
   primary Compare/Capture workflow. No primary/secondary grouping.
6. **No focus indicator styling.** Relies on default; no explicit accent focus ring.
7. **Weak empty/disabled semantics.** Disabled buttons give no prerequisite explanation.
8. **Results table density.** 11–12px low-contrast previews, no strong header treatment,
   classification shown as raw `{:?}` debug text.
9. **Detail panel** uses nested grids with heavy separators; technical metadata not progressively
   disclosed.
10. **No app-level page margin.** Content butts against window edges.

### Initial rubric (0–10, weighted)

| Dimension | Weight | Score | Justification (evidence) |
|---|---|---|---|
| Visual hierarchy | 15% | 5 | Flat nav order, oversized cards dominate, weak title/subtitle roles. |
| Layout / spacing | 15% | 4 | Hardcoded ad-hoc margins, no grid, content touches edges. |
| Typography | 10% | 5 | Default font, limited ramp, inline sizes. |
| Component consistency | 15% | 5 | Helpers exist but screens mix raw frames and helpers. |
| Workflow clarity | 15% | 5 | Compare is default but not visually foregrounded as a 6-step flow. |
| Density / data | 10% | 6 | Table present and paginated, but oversized cards waste space. |
| Accessibility / states | 10% | 5 | Text contrast good; focus ring and disabled semantics weak. |
| Professional appearance | 10% | 5 | Clean but unpolished; inconsistent. |

**Weighted initial ≈ 4.95 / 10.**

### Mandatory gates (baseline)

- Unreadable text: none measured (20.8:1 body). PASS.
- Clipped essential controls: not observed at default size. PASS (to re-verify).
- Broken primary workflow: functional per WD-002/003 tests. PASS.
- Theme regression: light theme enforced. PASS.
- Misleading evidence: comparison semantics unchanged. PASS.
- Functional regressions: none introduced yet. PASS.

---

## Re-assessment (after Cycles 1–7)

### Measured final (populated Compare screen, synthetic demo data, 976×679)

- Surface `#FFFFFF` ≈ 67.6%, sidebar `#F1F5F9` ≈ 17.5% (exact target palette).
- Body text `#000000` at **21.0:1** contrast; accent `#2563EB` at **5.17:1**.
- Semantic chips present: success `#DCFCE7`, warning, error; selection `#DBEAFE`.
- Text density 2.81% (populated table); no essential-control clipping at default size
  (bottom edge is scrollable result rows, not clipped controls).

### Final rubric (0–10, weighted)

| Dimension | Weight | Baseline | Final | Evidence |
|---|---|---|---|---|
| Visual hierarchy | 15% | 5 | 9 | Grouped nav, page headers, compact stat strip, clear title/subtitle. |
| Layout / spacing | 15% | 4 | 9 | 4px `space` grid, `M6` page margin, `surface` containers. |
| Typography | 10% | 5 | 9 | Segoe UI, full ramp (Title→Micro/Mono), token sizes. |
| Component consistency | 15% | 5 | 9 | Screens use shared helpers; raw frames removed. |
| Workflow clarity | 15% | 5 | 9 | 6-step Compare flow, primary nav group, prerequisite hints. |
| Density / data | 10% | 6 | 9 | Compact stats, dense table, monospace truncation, detail panel. |
| Accessibility / states | 10% | 5 | 8 | AA text/accent contrast, status badges (color+label), empty states; focus ring default. |
| Professional appearance | 10% | 5 | 9 | Consistent light palette, aligned edges, no ad-hoc styling. |

**Weighted final ≈ 8.9 / 10** (primary Compare workflow). Secondary tool screens
(Registry browser, Folder types, Advanced) adopted the same system in Cycle 7;
deep per-widget polish there remains future work.

### Mandatory gates (final)

- Unreadable text: none (21:1 body, 5.17:1 accent). PASS.
- Clipped essential controls: none at default size. PASS.
- Broken primary workflow: Compare/Capture functional; tests pass. PASS.
- Theme regression: light theme enforced. PASS.
- Misleading evidence: comparison semantics unchanged. PASS.
- Functional regressions: none; `cargo test --workspace` all pass. PASS.
- Warnings: `clippy -D warnings` clean (default + `--features gui`). PASS.

### Method limitation (restated)

Scores are metric- and source-based. The mandated free model cannot view images, so
"professional appearance" is inferred from palette/geometry metrics and code review,
not human visual acceptance.