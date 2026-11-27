# WIP.md — Report Present / Edit modes, paper sizes, drag-and-drop and full-screen

Status: planned. This is a build plan for another agent. The format follows `AGENTS.md`: short
authoritative sections, no waffle, concrete acceptance criteria.

Feature IDs: this is the report-builder work tracked in the GitHub Project as item `#1` / `I03`.
It is **presentation-only**; it must not change what any worksheet measures. The MVP report is a
tiled grid and free-form layout is explicitly out of the MVP, so this is a post-MVP feature. The
target release is `0.1.x` (the first released MVP is `0.1.0`); the maintainer owns tags.

---

## Goal

Reports are the thing people show. Add an obvious **Present** and **Edit** mode. **Present is the
default whenever a report is opened or the Reports tab is entered.** Present mode is a clean,
read-only view: no palette, no element list, no remove controls, no drag handles, no borders that
only exist for editing. Edit mode is where authors add, remove, arrange, resize and restyle charts
and text with drag-and-drop, alignment guides, grid snapping and paper-size-aware layout. A report
can be shown as a slide, a dashboard, or a printable paper document.

## Current state (investigated)

Everything below is in the working tree today.

- `crates/app/src/main.rs`
  - `enum Mode { Charts, Reports }` only. No Present/Edit distinction.
  - `reports_ui` always shows the left palette and the editor chrome.
  - `report_palette` lists reports, theme, `ADD` buttons, worksheet list, `＋ Text block`, and
    `report_elements`.
  - `report_elements` / `element_buttons` draw `↑ ↓ ×` reorder/remove controls and
    `element_geometry` draws `◀ ▲ ▼ ▶ W H` nudge/resize controls.
  - `element_style` exposes Title/Legend/Axes/Border/Pad checkboxes only; `Overrides.background`
    is not exposed.
  - `report_canvas` draws the document header, the cross-filter banner, then calls
    `paint_report_document`.
  - `paint_report_document(ui, session, report, report_index, dark, editing)` paints the canvas
    and, when `editing` is true, draws a `×` remove button on every element. This is the "big ugly
    X" the user wants gone from Present mode.
  - `paint_report_document` already scales report scenes at native point size and draws at the
    report scale (added for MVP-18). Keep this; it is how Edit and Present must both render.
- `crates/app/src/lib.rs`
  - `Session::add_report` hardcodes `ReportTarget::Screen` and `Canvas::standard()`.
  - `Session::add_chart_to_report` / `add_text_to_report` use `grid_frame`, which hardcodes two
    columns and a 400-point row height.
  - `Session::move_element`, `resize_element`, `reorder_element`, `remove_report_element`,
    `set_chart_title`, `set_text_element`, `set_chart_overrides`, `set_report_theme` already
    mutate the document. Reuse them; do not reimplement.
  - `report_display_scale` clamps `0.2..=1.4`; `scaled_frame` scales a frame.
- `crates/spec/src/report.rs`
  - `ReportTarget` is already `Screen` or `Print { page: PageSetup }`.
  - `PageSetup` has `PageSize::{A4, Letter, Legal, Custom{width,height}}`, `Orientation`, and
    `Margins`. Nothing in the UI uses `Print`.
  - `Overrides` already has `show_title`, `show_legend`, `show_axes`, `padding`, `border`,
    `background`. `ChartElement` carries `worksheet`, `title`, `overrides`.
  - `Element` has `frame: Rect` and `kind: ElementKind::{Chart, Text}`.
- `crates/spec/src/workbook.rs` has `Theme`; reports reference it by name.
- `crates/spec/src/chart.rs` `Worksheet` owns the data: `mark`, `encoding`, `transforms`,
  `filters`, `sort`, `limit`. Editing a chart's fields means editing its worksheet.

## Terminology

| Term | Meaning |
|---|---|
| **Present** | Read-only, default view of a report. No editing chrome. |
| **Edit** | Authoring view: palette, drag-and-drop, handles, snap, guides, paper controls. |
| **Canvas** | The report drawing surface in points. For screen reports it scales to the window; for print reports it is the paper size in points. |
| **Paper size** | The physical page the report prints to: A4, Letter, Legal, or custom. |
| **Fit window** | Present mode scaled to fill the SlickBI window, no side panels. |
| **Full screen** | Borderless OS full screen; Esc exits. |

---

## Design

### 1. Modes

- Add a report view state distinct from the top-level `Mode::Reports`:
  `enum ReportMode { Present, Edit }` in `crates/app/src/main.rs`.
- **Present is the default.** Entering `reports_ui` with no explicit mode, opening a `.scz` that
  has reports, and clicking the **Reports** tab all start in `Present`.
- In **Present**:
  - No `report_palette`, no `report_elements`, no `element_geometry`, no `×` remove buttons, no
    borders/padding-only decorations, no hover edit affordances.
  - `paint_report_document` is called with `editing = false`.
  - The document header (report name) stays; the cross-filter banner may stay.
  - A minimal toolbar shows **Edit**, **Fit window**, **Full screen**, and the report name.
- In **Edit**:
  - The current palette/element list returns, but the canvas uses `editing = true` and gains real
    drag-and-drop (section 3) instead of only the nudge controls.
  - Clicking **Present** (or **Esc** from full screen) returns to Present.

### 2. Paper size

- Expose a **Page** control in Edit mode: size (A4 / Letter / Legal / Custom), orientation
  (Portrait / Landscape), and margins.
- Set `Report.target` to `ReportTarget::Print { page: PageSetup { ... } }` for paper reports, and
  keep `ReportTarget::Screen` for dashboards that fit the window.
- When the target is `Print`, derive `Report.canvas` from the page dimensions in points:
  - A4 595 × 842
  - Letter 612 × 792
  - Legal 612 × 1008
  - Custom uses the entered width/height.
  - Landscape swaps width and height.
- Reuse `PageSetup`/`PageSize` from the spec; do not invent parallel types.
- Switching size keeps element positions where they still fit; clamp elements that fall outside
  with the existing `move_element`/`resize_element` clamping. Report that an element was clamped.
- The canvas still renders through `report_display_scale` so a paper report is readable at the
  window and prints at true size.

### 3. Drag-and-drop editing

- **Add:** drag a worksheet from a chart list (the left palette) onto the canvas. On drop, create a
  chart element at the drop point with a sensible default size (e.g. 400 × 240 points), not the
  old grid cell.
- **Move:** drag an element's body to move it. Show a live ghost/outline.
- **Resize:** eight handles (four edges + four corners) on a selected element; drag to resize with
  the existing minimums (`MIN_ELEMENT_WIDTH` 80, `MIN_ELEMENT_HEIGHT` 60).
- **Snap:** snap element edges and centers to the canvas center, to other elements' edges/centers,
  and to an 8-point grid while dragging.
- **Free placement:** holding a modifier (e.g. Alt/Option) disables snapping so the author can
  place freely.
- **Alignment guides:** draw temporary guides at shared edges/centers during drag; they disappear
  on release and never accumulate in the scene or the PNG.
- **Z-order:** keep `reorder_element`; add **Send to back / Bring to front** (not just ±1) and
  keyboard `[` / `]` in Edit mode.
- **Text boxes:** double-click a text element to edit markdown on the canvas; move and resize like
  charts. Keep the palette multiline editor as a fallback.
- **Chart editing:** in Edit mode, clicking a chart selects it; an **Edit chart** action opens the
  worksheet in `Mode::Charts` so fields, mark and encoding are edited with the existing editor.
  Keep the inline overrides (Title/Legend/Axes/Pad/Border) and add `Background` to the override
  panel.

### 4. Chart overrides and readability

- Expose every `Overrides` field in the Edit panel, including `background`.
- When a chart is selected in Edit mode, show a focused inspector with: title text, show title,
  show legend, show axes, padding, border, background colour.
- Nothing in the inspector may change `Worksheet.encoding`, `mark`, `filters` or `sort`; those
  changes happen in Charts mode. The report inspector is presentation-only, matching the
  worksheet/report split already in `AGENTS.md`.

### 5. Full screen and fit window

- **Fit window:** Present mode with no side panels; the report is scaled by
  `report_display_scale` to the available central area.
- **Full screen:** send `egui::ViewportCommand::Fullscreen(true)` (via the eframe viewport) so the
  report fills the whole display with no OS chrome. `Esc` sends `Fullscreen(false)` and returns to
  Present fit-window.
- **Slides / dashboards / paper:** a Present-mode report is one document:
  - dashboard = `ReportTarget::Screen` fitted to the window;
  - paper = `ReportTarget::Print` at page size;
  - slide show = arrow keys navigate between reports (next/previous report) in Present mode, with
    the current report name in the corner and no other chrome.
- Keep the existing vertical scroll for Edit mode and for dashboards that exceed the window; do
  not scroll in full screen unless the report is taller than the display, in which case scale to
  fit.

---

## Tasks, in order

Do not start step 2 before step 1 compiles and its tests pass.

1. **Add `ReportMode`** and default `Present`. Thread it through `reports_ui`. Hide the palette and
   editor chrome in Present; call `paint_report_document(..., editing = false)`. Show Edit /
   Present / Fit / Full-screen toolbar.
2. **Paper size UI and target.** Add Page controls in Edit; set `Report.target` and `Report.canvas`
   from `PageSetup`; clamp on change. Update `add_report` to keep `Screen` for new dashboards.
3. **Drag-and-drop.** Add-drop from the chart list; move; resize handles; snap and guides; free
   placement modifier; z-order to front/back.
4. **Text boxes on canvas.** Double-click to edit; move/resize; keep palette fallback.
5. **Chart inspector.** Add `Background` to overrides; add the selected-chart inspector; wire
   "Edit chart" to Charts mode.
6. **Full screen and slides.** Fit-window Present; OS full screen with Esc; arrow-key slide
   navigation between reports.

## Acceptance criteria

Each line is pass/fail and becomes a test.

### Modes

- [ ] Opening a report (or clicking Reports) shows Present by default, with no `×`, no palette, no
  element list, no borders or handles.
- [ ] Present mode renders the identical report image as before (MVP-18 harness still passes at
  1400 and 900 px with the existing tolerance).
- [ ] Edit mode shows the palette and editing chrome and allows all current mutations.
- [ ] Switching Present → Edit → Present does not change any element frame or report data.

### Paper size

- [ ] A4 / Letter / Legal / Custom set the canvas to the correct point dimensions; Landscape
  swaps them.
- [ ] Changing paper size keeps elements that fit, clamps those that do not, and reports the
  clamp.
- [ ] A `Print` report saves and reopens with the same `PageSetup` and layout.
- [ ] The CLI report renderer draws the same print-size canvas as the app.

### Drag-and-drop

- [ ] Dropping a worksheet creates a chart element at the drop point.
- [ ] Dragging an element moves it and the frame is clamped to the canvas.
- [ ] Resizing via corner/edge handles respects the minimums and clamps.
- [ ] Edges and centers snap to the 8-point grid, canvas center, and other elements' edges/centers.
- [ ] Alt/Option disables snapping for free placement.
- [ ] Alignment guides appear during drag and never appear in the PNG or saved workbook.
- [ ] Bring-to-front / send-to-back change draw order, and save/reopen preserves it.

### Chart inspector

- [ ] Title, legend, axes, padding, border and background are editable and persist.
- [ ] The inspector never changes worksheet `mark`, `encoding`, `filters` or `sort`.
- [ ] "Edit chart" opens the worksheet in Charts mode with that worksheet active.

### Full screen and slides

- [ ] Fit window removes side panels and scales the report to the central area.
- [ ] Full screen is borderless; Esc exits to Present.
- [ ] Arrow keys navigate to the next/previous report in Present mode.

### Non-goals / do not change

- Do not change worksheet data semantics, calculations, filters or aggregations.
- Do not add PDF export (0.0.4), maps (0.4.0), or relationships/joins (0.2.0).
- Do not remove the existing Charts worksheet editor; report charts stay live references to
  worksheets.
- Do not change the `.scz` format version unless `ReportTarget::Print` already serializes; it does
  today, so no migration is required.
- Do not create release tags; the maintainer owns tags.

## Tests to add

- `crates/app/src/main.rs` unit/integration with the existing `egui_kittest` harness:
  - Present mode contains no element with an accessibility label "Remove from report".
  - Paper-size change sets canvas dimensions and clamps out-of-bounds elements.
  - Drag/drop add + move + resize + snap round-trips through save/reopen.
- `crates/spec` tests already cover `ReportTarget`/`PageSetup` serialization; add a round-trip for
  `Print` with `Custom` and `Landscape` if not present.
- Keep `mvp18_app_and_export_report_images_match` green; extend it with one A4 report if cheap.
- Run `cargo xtask ci` before marking the project item Done.

## Definition of done

1. All acceptance criteria above are covered by tests.
2. `cargo xtask ci` passes locally on the final commit.
3. `docs/FEATURES.md` marks the report-builder feature status, and `docs/MVP.md` is updated only
   if scope is moved (it is not moved by this plan).
4. The GitHub Project item `#1` moves to Done with the commit and the verification command.
