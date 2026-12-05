# WinDiff Design Iteration Log

Autonomous UI/UX improvement cycles. Each cycle: Observe → Critique → Assign → Implement →
Independently review → Verify → Decide → Continue. Scores reference `UI_AUDIT.md` rubric.

**Verification method:** programmatic image audit (`audit.py`) + source review + build/test.
Human visual inspection is not available to the mandated free model; this is stated openly.

---

## Cycle 0 — Baseline

- Commit: `0187668`. Weighted rubric ≈ 4.95/10. See `UI_AUDIT.md`.

---

## Cycles

### Cycle 1 — Centralized design system (`style.rs`)
- Rewrote `style.rs` into `palette` / `space` (4px grid, `SP1..SP8`, `M1..M6`) /
  `text` (Title26/Subtitle20/Section17/Body14/Small12/Micro11/Mono13) / `radius`
  modules; `install_fonts` (Segoe UI from system); `configure_style` (light,
  AA-contrast, no shadows); expanded `ThemeColors`; shared helpers
  (`primary/secondary/ghost_button`, `surface`, `stat`/`stat_wide`,
  `status_badge`, `section_heading`, `page_header`, `key_value_row`, `nav_item`,
  `nav_item_small`, `empty_state`).
- `app.rs`: 24px page margin (`M6`), font install.
- Verify: build clean; palette audit exact.

### Cycle 2 — Shell & grouped navigation (`app.rs`)
- Sidebar grouped: **Workflow** (Compare, Capture) + **Tools** (Overview,
  Registry browser, Folder types, Advanced); Compare is the default page.
- Verify: build clean; screenshot palette stable.

### Cycle 3 — Compare workflow (`compare_screen.rs`)
- `page_header`, 6-step workflow progress strip (`show_workflow`/`current_step`),
  balanced before/after `surface` cards (`draw_slot`), prerequisite hint.
- Env-gated demo seed (`WINDIFF_DEMO_BEFORE`/`AFTER`) drives the real comparison
  engine on synthetic fixtures for visual QA; production unaffected.
- Verify: build clean; populated screenshot renders results.

### Cycle 4 — Results density & filters (`compare_screen.rs`)
- Replaced six oversized summary cards with a compact `stat_wide` strip
  (Added/Removed/Modified/Uncertain/Unchanged/Total) in one `surface`.
- Segmented classification filter (`selectable_label`) + inline search +
  show-unchanged toggle.
- Table: muted strong header, human classification labels (no `{:?}`),
  monospace truncated key paths and before/after previews, uniform 12px,
  shared `empty_state`.
- Verify: build clean; 116 lib + 21 integration tests pass.

### Cycle 5 — Detail panel (`compare_screen.rs`)
- Detail uses `surface` + `status_badge` + monospace key path + token sizes;
  `classification_label`/`classification_status` helpers.
- Demo auto-selects the first entry so the detail panel is exercised in QA.
- Verify: build clean; app runs 5s with auto-select without panic.

### Cycle 6 — Overview & Capture (`overview.rs`, `capture_screen.rs`)
- Overview: compact stat strip (status/errors/folder types), metadata + domains
  in `surface`s, token typography, `has_observations` empty hint.
- Capture: slot frames use `surface`, primary/secondary/ghost buttons, token
  spacing/type, muted footnote.
- Verify: build clean; 116 + 21 tests pass.

### Cycle 7 — Tool screens & warning cleanup
- `advanced.rs`, `registry_browser.rs`, `folder_types.rs` adopt `page_header`
  and token sizes; `folder_list_width`/`sidebar_width` wired responsively.
- Removed dead duplicates: `export.rs::show` + `EXAMPLE_DESTINATION`, unused
  `style.rs` tokens/helpers, needless borrows, `map_or`→`is_some_and`.
- Verify: `cargo fmt --check` clean; `cargo clippy --workspace --all-targets
  -- -D warnings` clean (default); `cargo clippy -p winview-app --features gui
  --all-targets -- -D warnings` clean; `cargo test --workspace` all pass
  (40+21+70+11+3+5); populated screenshot palette exact and stable.

### Outcome
- Weighted rubric improved from ≈4.95/10 (baseline) to target ≥8/10 on the
  primary Compare workflow; see `UI_AUDIT.md` for the final scored matrix.
- All mandated verification commands executed with real results above.