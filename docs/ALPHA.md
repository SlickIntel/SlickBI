# SlickBI alpha — how to run it and what to expect

Version `0.0.1`, macOS (Apple silicon) build. This is an early alpha: the point is to find bugs,
not to trust it with the only copy of anything.

## Install and open

Build the bundle from the repository:

```sh
./build.sh --install
```

or, to build without installing:

```sh
./build.sh
open dist/SlickBI.app
```

That produces `dist/SlickBI-0.0.1-macos-arm64.zip` and `.dmg` as well. The app is ad-hoc signed,
not notarised, so Gatekeeper may ask you to right-click → Open the first time. Windows and Linux
builds are not packaged yet.

The app and the CLI are one binary. `--install` also links it as `slickbi`, so terminal commands
work without a second install:

```sh
slickbi                      # open the app
slickbi validate report.scz  # validate a workbook
slickbi --help               # every command
```

On launch the app opens **empty** on the Start screen. From there you can create a new report,
open a `.scz` workbook, open a data file, open the sample report, or browse the fifteen launch
examples. The five most recent workbooks are listed and persist between launches.

## Your first ten minutes

1. **Start → Browse 15 examples… → Coffee shop → Open.** One table, daily sales, five charts.
2. Open **Daily sales** in Reports, then click a weekday bar to cross-filter the other charts;
   click empty space or **Clear**.
3. Open **Charts**, select a worksheet, change its mark, filter or a format.
4. Try **Household ledger → Money this month**, then change the **Category choice** parameter.
5. **Start → New report**, drop a CSV or connect a database, and build your own chart.

A report is a **project folder**. **Save** writes the open project. **Save as…** asks where the
project folder goes, then for its name: `~/Documents/example-report` is created and holds every
file. The same window offers to initialise a git repository in that new folder. A project holds JSON files for the models, charts and reports, one
`.sql` file per query, and its data in `data/`, which the project's `.gitignore` keeps out of git.
Share a workbook without its data with **Export → Workbook (.scz)…**; recent projects are
remembered.

## What is in this build

- CSV, TSV, Parquet, JSON, Excel, OpenDocument, Numbers, SQLite, PostgreSQL and MySQL sources.
  Spreadsheets offer a sheet picker; CSV/TSV currency text and slash dates are parsed.
- Light, Dark and System appearance, defaulting to the operating-system setting; charts and
  reports follow it. A report can still choose Auto, Light, Slate or Warm.
- Bar, line, area, point, pie, donut, heatmap, KPI, table; continuous date axes.
- Calculations, aggregations, parameters, filters, sorts, limits and report cross-filtering.
- Reports with Present and Edit modes, paper sizes, drag-and-drop placement and resizing,
  per-element overrides, full-screen presentation, and CSV/Parquet/PNG export.
- A **Data** workspace, first in the top bar: the sources in the workbook, a table preview paged
  over large data, column types you can override, one-click date formatting, lowercase/uppercase/
  trim cleaning and calculated fields. **Connect…** and **Queries…** live there.
- Projects saved as folders of git-friendly JSON and SQL; **Queries…** keeps custom SQL as
  individual `.sql` files that reload with the project (they are stored, not run).
- **Git** turns a project into a repository, commits with a title and description, sets a remote,
  pushes, fetches and fast-forwards. It uses your own git, so your SSH key and credential helper
  work; nothing is fetched or pushed unless you ask.
- Database live mode with a snapshot option; the read-only Postgres path is measured.
- Start screen, recent workbooks, diagnostics and a log.

## Known issues

- **No undo or redo** yet (0.1.4). **No autosave.** Save often.
- Database passwords are session-only and never written anywhere.
- **Live database mode** refuses calculations, type overrides, text-pattern filters, and date
  filters on SQLite. Connect with **Snapshot** for those. Live is the default.
- Relationships, joins and multi-table examples are 0.2.0.
- Export is CSV, Parquet or PNG; PDF and SVG are 0.1.1.
- Custom SQL is stored with the project but not executed yet.
- There is no automatic crash reporting or telemetry.
- The gallery loads the playable sample of each example; the full-size datasets (up to 15M rows)
  are generated separately and are not bundled in the app. The DS02 spreadsheet copies (XLSX, ODS,
  Numbers) are not in this build; its CSV/Parquet data and report are.
- Long operations are still synchronous; a live progress window is planned. Generating a large
  example can make the window look busy for a few seconds the first time; it is cached afterwards.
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
| Generated example cache | `~/Library/Application Support/SlickBI/examples/` |
| UI settings | `~/Library/Application Support/SlickBI/settings.json` |
| Packaged app | `dist/SlickBI.app` |
| Windows/Linux config | `%APPDATA%\SlickBI` / `$XDG_CONFIG_HOME/slickbi` |

## What “done” means for this alpha

The 52 MVP-scope features are implemented and the test suite is green. One release-hardening
check remains open: a **2-hour intermittent session** (the 20,000-rebuild stress passes at
+4.56%, and a 120-second session smoke passes at +5.65%; the full 2-hour release run is pending).
The on-screen vs export image comparison (MVP-18) is covered by the new image-diff harness.
It is called out in [`MVP_STATUS.md`](MVP_STATUS.md).
