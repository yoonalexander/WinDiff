# WinDiff Design Research

Concise synthesis of the references studied for the WinDiff UI/UX redesign. This is an
internal working note, not a reproduction of third-party content.

## Fluent 2 — Typography

- Segoe UI / Segoe UI Variable is the native Windows typeface; system fonts are the platform
  default. WinDiff loads Segoe UI from the system when present.
- Semantic type ramp (Windows): Caption 12/16, Body 14/20, Body Strong 14/20, Body large 18/24,
  Subtitle 20/28, Title 28/36. WinDiff maps these to Title 26 / Subtitle 20 / Section 17 /
  Body 14 / Small 12 / Micro 11 / Mono 13.
- Sentence case; avoid all caps. Left-align LTR text. Baseline alignment for vertical rhythm.
- Text contrast: normal ≥ 4.5:1, large (≥18.5px bold or 24px regular) ≥ 3:1.

## Fluent 2 — Layout & Windows app design

- A consistent 4px spacing grid produces predictable rhythm and alignment.
- Native desktop apps use a stable navigation region, a content region, and clear commanding.
- Progressive disclosure: primary task first, technical detail on demand.
- Predictable, reversible interactions; clear system status.

## NNGroup — 10 usability heuristics (applied)

1. Visibility of system status → loading/progress/result states are explicit.
2. Match real world → "before/after snapshot", plain language, no internal jargon.
3. User control & freedom → Cancel, Clear, Replace; non-destructive.
4. Consistency & standards → shared tokens/components across every screen.
5. Error prevention → disabled actions explain prerequisites; overwrite prevention.
6. Recognition over recall → visible labels, hints, next-action cues.
7. Flexibility & efficiency → search, filters, pagination for large results.
8. Aesthetic & minimalist design → no decoration without function; density preserved.
9. Error recovery → plain-language errors with a suggested action.
10. Help & documentation → contextual hints; concise limitations text.

## WCAG 2.2 AA (measurable subset)

- Text contrast 4.5:1 (normal) / 3:1 (large). Verified for the WinDiff palette.
- Non-text contrast 3:1 for meaningful control boundaries — partially met (documented).
- Focus visible; color not the sole means of conveying information.
- Full conformance and assistive-technology support are **not** claimed.

## Application references (patterns extracted, not copied)

- **PowerToys** — restrained native chrome, small consistent controls, utilitarian density.
- **Windows 11 Settings** — clear page title + subtitle, grouped sections, left nav.
- **GitHub Desktop** — focused change-list + detail split, minimal chrome, strong list focus.
- **Beyond Compare** — high information density, compact rows, aligned columns.
- **VS Code (light + diff)** — neutral surfaces, monospace for code/paths, subtle borders,
  clear added/removed/modified semantics beyond color.

## Net design decisions

- White/blue light theme, 4px grid, Segoe UI, semantic type ramp.
- Sidebar + content shell; Compare as the default startup experience.
- Compact inline stats instead of oversized cards; dense, aligned results table.
- Shared component helpers; status = color + label; visible focus ring.