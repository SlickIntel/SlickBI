---
id: UI-{{date:YYYYMMDD}}-01
title: "{{title}}"
status: open
type: visual              # visual | bug | copy | accessibility | performance | missing-state | design-decision
severity: medium
area: start-screen
build: ""
os: ""
viewport: ""
theme: light
created: {{date:YYYY-MM-DD}}
tags:
  - ui-issue
---

> [!tip] One issue per note
> Fill the sections marked with an asterisk. Keep the **Expected result** and **Acceptance criteria** concrete enough to review as pass/fail. Replace every `‹placeholder›`.
>
> Use backticks around literal UI text or code, for example `` `Review` ``. To show an angle bracket outside code, write `&lt;` or `&gt;` instead of the raw character; inside backticks it is safe.

# ‹Short, specific title›

## 1. One-line summary \*

‹What looks wrong or should look different, in one sentence.›

Example: “The Examples gallery clips long descriptions at 720 px, so the last line is unreadable.”

## 2. Where and how to get there \*

- **Clean start:** ‹launch app with no workbook open›
- **Path:** ‹Start → Browse 15 examples → Coffee shop → Open›
- **Active tab / mode:** ‹Charts | Reports | dialog name›
- **Example or workbook:** ‹DS03 coffee-shop; 1,000 rows›
- **Selected fields / filters / parameters:** ‹only if relevant›
- **Preconditions:** ‹resized window, scrolled list, open panel, specific selection›

## 3. Steps to reproduce \*

1. ‹Exact action›
2. ‹Exact action›
3. ‹Exact action›

**Frequency:** ‹always / 3 of 5 / intermittent›  
**First seen:** ‹build or date›  
**Last known good:** ‹build or date, if known›

## 4. Actual result \*

- **What happens:** ‹describe, do not diagnose›
- **Exact text shown:** `` ‹text› `` or ‹none›
- **Measured values:** ‹cut at 2 lines; 18 px below the edge; ~400 ms›
- **Screenshot / recording:** `‹path or attachment›` — ‹what the annotation marks›
- **Console / log:** ‹error text or none›

## 5. Expected result \*

Describe the finished visual state as if it were already fixed. Behaviour changes only where the visual fix needs them.

- **Layout:** ‹position, width, spacing, alignment, wrapping›
- **Behaviour:** ‹click, hover, focus, Escape, drag, scroll, resize›
- **Copy:** `` ‹new text› `` replacing `` ‹old text› ``
- **Empty / loading / error state:** ‹what should show›
- **Keyboard / focus:** ‹tab order, focus ring, Enter/Space/Escape›
- **At narrow and wide sizes:** ‹900 px and 1400 px, if relevant›

**Fix brief (one sentence):**  
In ‹screen›, make ‹element› ‹desired behaviour› when ‹condition›, while keeping ‹thing that must not change›.

## 6. Acceptance criteria \*

Every line must be objectively pass/fail.

- [ ] ‹At 1320×860, the full description is visible without horizontal scrolling.›
- [ ] ‹At 900 px wide, the description wraps to at most 3 lines and Open stays visible.›
- [ ] ‹Hovering a row shows the full description in a tooltip.›
- [ ] ‹Clicking Open loads the playable workbook and closes the gallery.›
- [ ] ‹The existing parameter filter and report scene still work.›
- [ ] ‹No new warning, no new dependency, and `cargo xtask ci` passes.›

## 7. States to check

- [ ] Empty list
- [ ] Loading / generating
- [ ] Populated
- [ ] Error state
- [ ] Very long text
- [ ] Narrow window (~900 px)
- [ ] Wide window (~1400 px)
- [ ] Keyboard only
- [ ] Dark theme
- [ ] High-DPI / scaled display

## 8. Constraints and non-goals

- **Must not change:** ‹data, chart values, saved workbook format, start-screen behaviour›
- **Out of scope:** ‹other screens, redesign, animations, new dependencies›
- **Design reference:** ‹screenshot, Figma frame, existing screen to match›
- **Performance:** ‹for example, stay under 100 ms; no extra query per hover›

## 9. Evidence and references

- **Screenshots:** `‹path›` (before), `‹path›` (annotated)
- **Related issues:** ‹IDs or links›
- **Duplicate check:** searched ‹terms›; ‹result›
- **User impact:** ‹who hits this, how often, what it blocks›

## 10. Optional implementation hints

- **Likely files / area:** `‹path or module›`
- **Suspected cause:** ‹only if known›
- **Suggested approach:** ‹if you have one›
- **Tests to add:** ‹unit, scene, or screenshot test›

%%
Template notes:
- This file is compatible with Obsidian's core Templates plugin. {{title}}, {{date:YYYYMMDD}} and {{date:YYYY-MM-DD}} are filled when inserted from the template.
- Increment the -01 suffix in `id` for each issue filed on the same day.
- Keep the frontmatter properties; they make the issues filterable in Obsidian's search and Bases.
- Do not put raw angle brackets around placeholders. Use the guillemets ‹ › shown here, or HTML entities &lt; and &gt;.
%%
