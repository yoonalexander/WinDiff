# WinDiff Design System

**Status:** Active UI/UX redesign (autonomous). Authoritative product plan: `ROADMAP.md`.
**Platform:** Native Windows desktop utility, Rust + egui/eframe 0.37.

This document is the single source of truth for WinDiff's visual language. Every screen and
helper must derive colors, spacing, typography and component structure from the tokens below.
Do not hardcode raw colors or pixel margins in screen code.

---

## 1. Design direction

WinDiff is a **professional Windows developer utility** for registry snapshot comparison. The
target aesthetic combines:

- **Microsoft PowerToys** — native desktop polish and restraint.
- **GitHub Desktop** — a clear, focused change-review workflow.
- **Beyond Compare** — practical information density.

The product communicates **reliability, clarity, precision and technical competence** through a
clean, restrained white-and-blue light theme.

### Explicitly avoided

Generic AI-dashboard aesthetics, excessive cards, oversized rounded containers, decorative
shadows, gradients, illustrations, glassmorphism, neon colors, excessive whitespace, emoji
navigation, inconsistent icon styles, badge spam, hero sections, decorative animation, and
inconsistent margins/borders. Simplicity never comes at the cost of information density.

---

## 2. Research applied

- **Fluent 2 typography** — semantic type ramp (Caption 12 / Body 14 / Body large 18 /
  Subtitle 20 / Title 28); sentence case; left alignment; baseline rhythm; 4.5:1 normal-text
  and 3:1 large-text contrast. Segoe UI is the native Windows face.
- **Fluent 2 layout / Windows app design** — consistent 4px spacing grid, predictable
  navigation, clear commanding, content-first density.
- **NNGroup 10 heuristics** — visibility of system status, real-world language, user control,
  consistency/standards, error prevention, recognition over recall, efficiency, aesthetic &
  minimalist design, error recovery, help in context.
- **WCAG 2.2 AA** — measurable contrast targets (see §4).

Full research notes: `docs/design/DESIGN_RESEARCH.md`.

---

## 3. Color tokens

Defined in `crates/winview-app/src/gui/style.rs` (`palette` module). Values are the exact
sRGB hex used by the renderer.

| Token | Hex | Role | Contrast on `#FFFFFF` |
|---|---|---|---|
| `CANVAS` | `#F8FAFC` | Application background behind content | — |
| `SURFACE` | `#FFFFFF` | Content panels, cards, tables | — |
| `SIDEBAR` | `#F1F5F9` | Navigation / master list background | — |
| `TEXT` | `#0F172A` | Primary text | 17.0:1 |
| `TEXT_SECONDARY` | `#475569` | Secondary text | 7.6:1 |
| `TEXT_MUTED` | `#64748B` | Metadata, hints (on white only) | 4.8:1 |
| `BORDER` | `#E2E8F0` | Decorative separators, card outlines, grid | 1.25:1 (exempt) |
| `CONTROL_BORDER` | `#94A3B8` | Input / control boundaries | 2.6:1 (see note) |
| `ACCENT` | `#2563EB` | Primary accent, links, focus | 5.2:1 |
| `ACCENT_HOVER` | `#1D4ED8` | Hovered primary | 6.4:1 |
| `ACCENT_PRESSED` | `#1E40AF` | Pressed primary | 8.1:1 |
| `SELECTION` | `#DBEAFE` | Selected row / nav fill | — |
| `HOVER` | `#EFF6FF` | Subtle hover fill | — |
| `FOCUS` | `#2563EB` | Focus ring | 5.2:1 |
| `DISABLED_BG` | `#F1F5F9` | Disabled control fill | — |
| `DISABLED_TEXT` | `#94A3B8` | Disabled control text | 2.6:1 (disabled, exempt) |
| `SUCCESS` | `#15803D` | Added / success | 5.0:1 |
| `WARNING` | `#B45309` | Modified / uncertain | 5.0:1 |
| `ERROR` | `#B91C1C` | Removed / error | 6.5:1 |
| `UNCERTAIN` | `#B45309` | Uncertain evidence (shares warning) | 5.0:1 |

**Contrast note:** Normal text tokens meet WCAG AA (4.5:1). `CONTROL_BORDER` (#94A3B8) is
2.6:1 against white, below the 3:1 non-text target; the keyboard focus ring (`FOCUS`, 5.2:1)
provides a strong, compliant component indicator. This is a documented limitation, not a claim
of full WCAG conformance.

Status colors are always paired with a text label — color is never the only indicator.

---

## 4. Typography

Segoe UI is loaded from the system (`C:\Windows\Fonts\segoeui.ttf`) when available; egui's
embedded font is the fallback. Proprietary fonts are **not** redistributed.

| Role | Size | Weight | Token |
|---|---|---|---|
| Page title | 26 | Semibold | `TYPE_TITLE` |
| Subtitle | 20 | Semibold | `TYPE_SUBTITLE` |
| Section heading | 17 | Semibold | `TYPE_SECTION` |
| Body | 14 | Regular | `TYPE_BODY` |
| Body strong | 14 | Semibold | `TYPE_BODY_STRONG` |
| Small / caption | 12 | Regular | `TYPE_SMALL` |
| Micro | 11 | Regular | `TYPE_MICRO` |
| Monospace (paths/values) | 13 | Regular | `TYPE_MONO` |

Sentence case throughout. Left-align body text. Registry paths and raw values use monospace.

---

## 5. Spacing (4px grid)

`space` module tokens: `SP1=4`, `SP2=8`, `SP3=12`, `SP4=16`, `SP5=20`, `SP6=24`, `SP8=32`,
`SP12=48`.

| Use | Value |
|---|---|
| Main page margin | 24 (`SP6`) |
| Section separation | 24 (`SP6`) |
| Panel padding | 16 (`SP4`) |
| Related control spacing | 8 (`SP2`) |
| Nav horizontal padding | 12–16 |
| Standard control height | 32 |

---

## 6. Components

Shared helpers live in `style::helpers`. Screens must use them instead of ad-hoc frames.

- `page_header(title, subtitle, actions)` — page title block with optional right-aligned actions.
- `section_heading(text)` — 17px semibold section label.
- `surface(ui, radius)` — white/bordered container frame.
- `primary_button` / `secondary_button` / `ghost_button` — consistent commanding.
- `nav_item(selected, label)` — sidebar navigation row with left selection indicator.
- `status_badge(text, kind)` — subtle status chip (color + label).
- `stat(text, value, label)` — compact inline statistic (not an oversized card).
- `data_table` conventions — striped rows, 12–13px cells, 32px rows, muted headers.
- `empty_state(title, description, action)` — centered guidance for empty content.
- `field(...)` — labeled input with control border + focus ring.

Corner radii: controls/badges 4 (`R_SM`), panels 6 (`R_MD`).

---

## 7. Accessibility targets

- Normal text ≥ 4.5:1, large text ≥ 3:1 (verified for palette in §3).
- Visible keyboard focus ring on all interactive controls.
- Status never conveyed by color alone.
- No essential control clipped at the minimum supported window size (640×400 client).
- Responsive down to 960×670 and 1280×800; verified at 1440×900 and 1920×1080 where possible.

Full conformance is **not** claimed; assistive-technology support is not verified.