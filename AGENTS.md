# WinDiff: Agent Instructions

## Project Overview

WinDiff is a native Windows desktop utility written in Rust for capturing, comparing, and analyzing Windows registry changes.

WinDiff answers one question: **What changed in my Windows registry between two points in time?**

The core workflow is:

```text
Capture before → Make a change outside WinDiff → Capture after → Compare → Inspect/export differences
```

Existing snapshots can also be opened and compared without accessing the live registry.

WinDiff is an independent continuation of the WinViewRs project. It builds upon the inherited
read-only registry capture engine and is a reimplementation inspired by WinSetView by Les Ferch:

https://github.com/LesFerch/WinSetView

`ROADMAP.md` is the authoritative development plan. Read it in full before planning or implementing
features. The previous WinViewRs/WinSetView milestones are retired; do not continue them.

## Repository Structure

- `crates/winview-core/`: Platform-neutral models, registry traits, decoding, and test support.
- `crates/winview-registry/`: Windows registry adapter, decoding, and bounded traversal.
- `crates/winview-app/`: CLI commands, output formatting, and the feature-gated desktop GUI.
- `docs/`: Historical WinViewRs development records, superseded by `ROADMAP.md`.
- `ROADMAP.md`: Authoritative WinDiff roadmap and milestone definitions.

Internal crate names (`winview-core`, `winview-registry`, `winview-app`) are retained temporarily.
Do not perform a workspace-wide crate or module rename. Use WinDiff as the product name.

## Development Principles

- `ROADMAP.md` is the authoritative development plan; follow its milestones and scope.
- WinDiff is a read-only registry snapshot comparison utility.
- Reuse existing registry models, adapters, decoding, traversal, and background workers.
- Prioritize working features over architecture expansion and visual polish.
- Keep milestones small and independently reviewable.
- Preserve existing tests and add focused regression tests for new behavior.
- Never claim unexecuted verification passed. Report actual command results and test counts.
- Do not add a new architectural layer solely for hypothetical future features.

## Engineering Standards

- Use Rust for the core application and Windows integration.
- Prefer modular architecture and strongly typed interfaces.
- Follow idiomatic Rust conventions.
- Keep changes small, testable, and well documented.
- Do not introduce dependencies without justification.
- Use test-driven development where appropriate.
- After implementation, run the applicable verification commands from `ROADMAP.md`
  (`cargo fmt --all -- --check`, `cargo check --workspace`,
  `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, and the
  GUI-feature variants when touching GUI or shared code).
- Do not suppress warnings or remove meaningful tests merely to obtain passing checks.

## Safety Requirements

- All Windows registry access is read-only. No registry writes or deletions.
- No Explorer restarts or automatic elevation.
- No backup restoration or configuration editing.
- No apply, restore, or reset functionality.
- Export writes only explicitly selected new local files; never overwrite an existing destination.
- Captures are not atomic; compare observed state, not a complete event history.
- Keep capture, import, comparison, and UI resource use bounded. Reject or explicitly mark
  incomplete data rather than silently truncating it.

## Privacy

- Never commit actual captured registry snapshots containing private system information.
  Captures may contain private paths, tokens, identifiers, and other sensitive data.
- Use synthetic fixtures for tests and demonstrations.
- Do not upload snapshots automatically or include them in logs or CI artifacts.

## Cost

- No paid dependencies, services, or automatic overage costs. Ask before spending money.

## Licensing

WinSetView is licensed under the MIT License.

Preserve the original copyright and license notices for reused or adapted material.

Clearly attribute Les Ferch and distinguish WinDiff from the original WinSetView project and from the
inherited WinViewRs implementation.

## Agentic Development Workflow

1. Plan before implementing.
2. Define shared interfaces before splitting implementation tasks.
3. Ask for approval before major architecture changes.
4. Delegate independent work to separate agents when appropriate.
5. Use separate Git worktrees for parallel coding tasks.
6. Do not allow multiple agents to edit the same files simultaneously.
7. Review and test all changes before merging.
8. Commit completed milestones with descriptive messages.
9. Push only to the WinDiff origin repository; never push to WinViewRs.
10. Report completed work, tests, assumptions, and remaining issues.

## Current Milestone

The active roadmap is `ROADMAP.md`.

- WD-000 — Establish the pivot baseline [DONE]
- WD-001 — Compare existing JSON snapshots via CLI [DONE]
- WD-002 — Interactive comparison screen [DONE]
- WD-003 — Direct before/after capture [DONE]
- WD-004 — Generalized scoped registry capture [DONE]
- WD-005 — Useful reports and benchmark decision [DONE]
- WD-006 — Portable v0.1 release [IN PROGRESS]

No registry modifications are authorized.