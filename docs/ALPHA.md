# SlickBI alpha — how to run it and what to expect

Version `0.0.1`, macOS (Apple silicon) build. This is an early alpha: the point is to find bugs,
not to trust it with the only copy of anything.

## Install and open

Build the bundle from the repository:

```sh
./scripts/package-macos.sh
open dist/SlickBI.app
```

That produces `dist/SlickBI-0.0.1-macos-arm64.zip` and `.dmg` as well. The app is ad-hoc signed,
not notarised, so Gatekeeper may ask you to right-click → Open the first time. Windows and Linux
builds are not packaged yet.

On launch the app opens **empty** on the Start screen. From there you can create a new report,
open a `.scz` workbook, open a data file, or open the sample report. The five most recent
workbooks are listed and persist between launches.

## Your first ten minutes

1. **Start → Open the sample report.** Two tabs, two charts and a report.
2. On the revenue chart, click a bar to cross-filter the report; click empty space or **Clear**.
3. Open the report's source worksheet with the title, change the mark, filter or a format.
4. Go back to **Charts**, try the **Suggest** button under the mark choices.
5. **Start → New report**, drop a CSV or connect a database, and build a chart.

A report is a workbook (`.scz`). **Save** overwrites the open workbook; **Save as…** chooses a new
file. Recent workbooks are remembered.

## What is in this build

- CSV, TSV, Parquet, JSON, Excel, OpenDocument, Numbers, SQLite, PostgreSQL and MySQL sources.
  Spreadsheets offer a sheet picker; CSV/TSV currency text and slash dates are parsed.
- Bar, line, area, point, pie, donut, heatmap, KPI, table; continuous date axes.
- Calculations, aggregations, parameters, filters, sorts, limits and report cross-filtering.
- Reports with titles, text, themes and per-element overrides; CSV/Parquet/PNG export.
- Database live mode with a snapshot option; the read-only Postgres path is measured.
- Start screen, recent workbooks, diagnostics and a log.

## Known issues

- **No undo or redo** yet (0.1.0). **No autosave.** Save often.
- Database passwords are session-only and never written anywhere.
- **Live database mode** refuses calculations, type overrides, text-pattern filters, and date
  filters on SQLite. Connect with **Snapshot** for those. Live is the default.
- Relationships, joins and multi-table examples are 0.2.0.
- Export is CSV, Parquet or PNG; PDF and SVG are 0.0.4.
- There is no automatic crash reporting or telemetry.
- The full example gallery (15 datasets) is in progress; the sample report is the current example.
- Long operations are still synchronous; a live progress window is planned. A slow file may make
  the window look busy for a moment.
- A report with a hidden title has no title area; click a mark to cross-filter and use the report
  element list to open the worksheet.

## Reporting a bug

1. **Help → Copy diagnostics** (or the button in **Known issues & diagnostics**). It contains the
   version, OS, build profile, open workbook path and the log path — no data from your workbook.
2. **Help → Open log folder**, and attach `slickbi.log` if the app failed.
3. Send both to the person who invited you, with:
   - what you did,
   - what you expected,
   - what happened,
   - a **minimal synthetic** file if the bug needs data.

Do not send customer data, personal data, credentials or a whole workbook. A small synthetic CSV
that reproduces the problem is much more useful. The app makes no network request on its own.

## Files on disk

| What | Where (macOS) |
|---|---|
| Recent workbooks | `~/Library/Application Support/SlickBI/recent.json` |
| Log | `~/Library/Application Support/SlickBI/slickbi.log` |
| Packaged app | `dist/SlickBI.app` |
| Windows/Linux config | `%APPDATA%\SlickBI` / `$XDG_CONFIG_HOME/slickbi` |

## What “done” means for this alpha

The 52 MVP-scope features are implemented and the test suite is green. Two release-hardening
checks are still open: a **2-hour intermittent session** (the 20,000-rebuild stress passes at
+4.56%, and a 120-second session smoke passes at +5.65%; the full 2-hour release run is pending)
and an automated **on-screen vs export image comparison** (MVP-18). They are called out in
[`MVP_STATUS.md`](MVP_STATUS.md).
