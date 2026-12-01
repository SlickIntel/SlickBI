# Architecture

Prose, deliberately. There is no code in this document; it describes responsibilities, boundaries
and flows. When this document and the code disagree, one of them is a defect.

## Principles

1. **One document, two surfaces.** Worksheets hold data and encoding. Reports hold presentation
   and reference worksheets. The workbook is the only source of truth.
2. **The scene is the contract.** Screen and export both consume the same scene graph, so what
   you see is what you export.
3. **Pure functions where possible.** The planner is a pure function of model, worksheet and
   filter state. Everything expensive and testable stays out of the UI.
4. **No hidden network.** The application makes no request the user did not cause.
5. **Errors are types, not strings.** No behaviour is selected by matching on an error message.

## Components

```
┌────────────────────────────────────────────────────────────┐
│ app   winit + egui                                          │
│  data pane · shelves · worksheet tabs · report canvas       │
├────────────────────────────────────────────────────────────┤
│ scene   marks, scales, axes, legends, layout, hit index     │
├────────────────────────────────────────────────────────────┤
│ planner  worksheet + model + filter state → SQL             │
│ calc     expression language → typed AST → SQL              │
│ model    tables, fields, roles, relationships               │
├────────────────────────────────────────────────────────────┤
│ engine     DuckDB · Arrow · cancellation · extracts          │
│ connectors files, SQLite, Postgres, MySQL, …                │
├────────────────────────────────────────────────────────────┤
│ workbook   project directory IO, .scz read, migrations      │
└────────────────────────────────────────────────────────────┘

Backends of the scene:
  render-gpu    on-screen (wgpu)
  render-view   watermarked 1× preview, free
  export-pro    print SVG/PDF/HTML, paid, shipped separately
```

The arrow only ever points one way. `scene` knows nothing about SQL; `planner` knows nothing
about pixels; `engine` knows nothing about charts.

## Crates

| Crate | Owns | May depend on |
|---|---|---|
| `slickbi-spec` | The document model: workbook, model, worksheet, report, ids, versions | serde, schemars |
| `slickbi-calc` | Expression parsing, typing and SQL lowering | spec |
| `slickbi-model` | Resolution of fields, roles, relationships, naming | spec |
| `slickbi-planner` | Logical plan and SQL emission per dialect | spec, model, calc |
| `slickbi-engine` | DuckDB session, Arrow results, cancellation, extract files | spec, arrow, duckdb |
| `slickbi-connectors` | Source adapters and schema discovery | engine, arrow |
| `slickbi-scene` | Scales, layout, marks, axes, legends, spatial index | spec, arrow |
| `slickbi-render-view` | CPU preview renderer (watermarked, 1×) | scene |
| `slickbi-render-gpu` | wgpu renderer for the scene | scene, wgpu, vello, parley |
| `slickbi-workbook` | Project directory IO (one file per entity), `.scz` reading and export, fixture loading | spec, serde |
| `slickbi-examples` | The fifteen launch datasets, deterministic generators, charts and reports | spec, engine |
| `slickbi-app` | Shell, panes, interaction, state machines, and the single binary entry point | all of the above except services |
| `slickbi-cli` | Headless CLI commands and argument dispatch, linked into the `slickbi` binary | core crates |
| `slickbi-git` | The common git flow for a project: init, commit, remote, push, fetch, fast-forward pull, through the system `git` | std only |
| `slickbi-mcp` | Local MCP server over stdio, reached through the `slickbi` binary | cli, core crates |
| `slickbi-wasm` | Browser entry point | app, core crates, duckdb-wasm |
| `xtask` | CI and packaging harness | none |

Services are separate binaries and are never linked into the desktop application:

| Service | Owns |
|---|---|
| `cloud-accounts` | Sign-up at purchase, sessions, password reset, deletion |
| `cloud-billing` | Stripe checkout, portal, webhooks, entitlements |
| `cloud-sync` | Workbook and snapshot storage, conflict detection |
| `cloud-publish` | Published reports, embeds, static assets, revocation |
| `cloud-query` | Server-side execution against user sources, per-tenant limits |
| `cloud-vault` | Encrypted data source credentials, rotation, audit |
| `cloud-worker` | Scheduled refresh, deletion jobs, metering rollups |

Boundaries enforced by CI:

- Nothing below `scene` depends on `wgpu`, `winit` or `egui`.
- `spec`, `calc`, `model` and `planner` do not depend on `engine`.
- `app` does not name `duckdb` anywhere; it goes through `engine`.
- Services do not appear in the desktop dependency graph.

## The document model

A workbook contains:

- **Connections.** Where data comes from. Never contains a password or key.
- **Models.** Tables, columns, fields, types, roles and, later, relationships.
- **Worksheets.** One chart each. Encoding, transforms, filters, sort, limit, mark.
- **Reports.** Canvas size, theme, pages, elements. A chart element holds a worksheet id and a
  set of presentation overrides.
- **Parameters and theme.**

The reference rule is enforced in the type system, not in the UI:

- A report element may address only presentation properties of its chart: title, legend, axes,
  padding, border, background.
- Fields, aggregations, filters and marks belong to the worksheet and cannot be set from a report.
- Resolution happens once, when a report is rendered: worksheet id → worksheet → model → plan.
  A missing worksheet resolves to a placeholder element, not an error state that destroys the
  report.

## Data flow

**Authoring a worksheet**

1. The UI mutates the worksheet in the open workbook.
2. The worksheet is planned: resolve fields, expand calculations, derive grouping from encodings,
   apply transforms and filters, order, limit.
3. The planner emits SQL for the DuckDB dialect, with parameters bound.
4. The engine executes it on its own thread and streams Arrow batches back.
5. The scene builder turns batches into scales, positions and marks.
6. The GPU backend draws the scene. The hit index is built alongside it.

Steps 2–5 run off the UI thread, coalesced: rapid edits cancel the previous plan and query.

**Reading a source**

CSV, Parquet and JSON are registered as views over the file, so every query reads its current
contents. A CSV's text columns that hold money (`$1,234.56`, `-$7.77`, `($1.23)`) are selected
through an expression that strips the formatting, and a file whose dates are written month/day/year
is read with that date format, so the model sees numbers and dates rather than text.

Excel, OpenDocument and Apple Numbers have no DuckDB scanner without an extension. Their first
sheet (or the sheet the user picks) is read through a native Rust parser, and the rows are
registered as a typed table: numbers, text, booleans, real dates and timestamps. A formula cell
contributes the value the spreadsheet stored beside the formula, which is the result the user sees.
Database sources are read the same way through their native driver. A database connection is
**live** by default: the planned statement itself runs on the source, with each result column cast
to text and parsed back into Arrow, and a construct the source cannot run (a calculation, a type
override, an operator it lacks) is refused with a reason. Choosing a snapshot queries the imported
copy instead; the copy is written either way so a save carries an extract.

**Rendering a report**

1. For each element referencing a worksheet: reuse the worksheet's cached scene if its inputs are
   unchanged, otherwise plan and build.
2. Compose: place scenes into element frames, apply overrides, draw text, background and theme.
3. Cross-filter state is applied as an additional predicate layer per element, compiled into the
   same plan path. There is no separate "filtered query" implementation.

**Editing a worksheet that a report uses**

The report subscribes to a workspace-level revision counter. A worksheet mutation bumps the
revision, marks dependants dirty, and schedules one rebuild on the next frame. Reports never cache
across a revision bump.

## Threading

| Thread | Owns |
|---|---|
| UI | egui state, input, scene assembly on the UI thread when the scene is small |
| Engine | The single DuckDB connection and the query queue |
| Scene | Layout and scale building for large results, using a bounded pool |
| Render | wgpu device, queue and surface |

The engine thread is single because a DuckDB connection is not `Sync`.

The engine caps DuckDB at 512 MiB and four threads, and disables DuckDB’s external-file cache.
The cap makes a desktop chart spill rather than take the machine, and the cache setting matters:
repeated queries over a one-million-row Parquet view otherwise grew RSS from ~190 MB to ~1.7 GB in
two minutes. With the settings, a repeated 1M-row chart holds at ~120 MB, and the 300 ms chart
gate and the soak harness run in CI. Every submitted query
carries a cancellation handle; superseded queries are interrupted rather than abandoned.

## Workbook format

A project is a directory (O07), so that git is the history: one file per model, worksheet, report
and query.

```
project.json                   the manifest: format version, id, meta, connections,
                               parameters, theme and the ordered part list
models/<name>.json             one semantic model per file
worksheets/<name>.json         one chart per file
reports/<name>.json            one report per file
queries/<Query Name>.sql       one query per file, verbatim SQL
data/<table>.parquet           extracts, one per table
.gitignore                     excludes data/
```

`project.json` plus the parts are assembled into one document and read through the same path as a
`.scz`, so version migration and every invariant apply identically to both containers. Saving
rewrites only the parts that changed and removes the ones that left the document, which is what
makes a rename a git rename.

`.scz` remains readable: it is a zip with `workbook.json` and optional `data/<table>.parquet`
entries. A `.scz` is still exported with no data for bug reports; it is never the save format.

Properties that are not negotiable:

- The format is documented publicly, with a JSON Schema generated from the implementation, and a
  changelog per version (O01, O02, O05).
- Opening a newer format fails cleanly with a typed error. Partial loading never happens.
- Every migration is a pure function from the previous version, covered by a fixture.
- Extracts are never committed by accident: every project carries a `.gitignore` for `data/`.
- No secret is ever written into a workbook.

## Git

A project is a directory, so git is the natural history for it. Saving a new project asks for a
parent folder and a name, creates `parent/<name>/` and offers to initialise the repository there,
so the folder and its history start together. `slickbi-git` wraps the user's own
`git` binary rather than embedding a library: their SSH agent, credential helper, hooks and
configuration apply, and SlickBI never reads or stores a credential. `GIT_TERMINAL_PROMPT` is
cleared so a command that needs input fails with a message instead of hanging behind the window.

- Operations run on a worker thread; the window polls the result and stays responsive.
- Only the project's own files are staged. A repository that also has changes staged elsewhere
  refuses the commit, so no unrelated work rides along.
- Pull is fast-forward only and refuses a dirty working tree, so it can never overwrite an
  uncommitted edit. When the branch and its upstream have both moved on, the counts are reported
  and the local branch is left untouched: conflict resolution belongs to the user's own tooling.
- A successful pull rewrites files under the open project, so the application reopens the project
  immediately; otherwise the next save would overwrite the commits that just arrived.
- Fetch and push are the only network requests. They happen when the user asks or when they set a
  fetch interval; the default is never.

## Rendering

- The scene is resolution-independent, in points. Backends apply DPI.
- Dense marks use instanced pipelines; vector and text go through vello. Text is shaped once, with
  parley, and the shaped run is stored in the scene so every backend agrees on line breaks.
- Hit testing is a CPU spatial index over scene primitives with datum references, which keeps it
  testable without a GPU.
- Aggregation, binning and downsampling happen in SQL, before the scene. The renderer is never the
  place where a million rows become a hundred points.
- The export backend and the GPU backend are compared by an image-diff test on every chart type.
  Drift is a build failure.

## Engine

- DuckDB 2.0, embedded, built from the bundled amalgamation with the `parquet` and `json` readers
  statically linked; the `duckdb` crate re-exports `arrow` so the engine, scene and connectors
  share one Arrow version.
- Extensions are not auto-installed or auto-loaded (`autoinstall_known_extensions` and
  `autoload_known_extensions` are both set off at open). Nothing reaches the network by default;
  the HTTP client in the dependency tree is a build-time-only dependency of `libduckdb-sys`.
- Arrow is the only interchange format between engine, scene and connectors.
- Extracts are Parquet files inside the workbook, created on demand.
- Cancellation is an `InterruptHandle` obtained per connection; an interrupted query fails with an
  error, and a superseded worksheet query is interrupted rather than abandoned.
- The engine interface is deliberately narrow — open, register a source, execute SQL with bound
  values, interrupt — so a different engine could be substituted without touching the planner.

## Storage and secrets

| Item | Where |
|---|---|
| Workbooks and extracts | User's filesystem, wherever they choose |
| Data source credentials | OS keychain on desktop; encrypted vault on the hosted service |
| Account password | Argon2id hash on the server |
| Entitlement token | Short-lived signed token, stored locally, refreshed on launch |
| Session | Server-side, revocable |

Nothing in the desktop app writes to a hidden application directory except preferences, logs the
user asked for, and the crash dump they opted into.

## Hosted services (0.3.0 and later)

- Static published bundles are served by `cloud-publish` from an internal blob abstraction. There
  is no CDN in v1; the abstraction exists so one can be added without touching call sites.
- Live published reports are queried by `cloud-query`, which holds no credentials of its own and
  asks `cloud-vault` to decrypt per query, in memory, for the duration of that query.
- Every query is compiled from a stored worksheet and a stored model. No endpoint accepts SQL.
- Per-tenant limits: statement timeout, row ceiling, concurrent connections, monthly query count.
- `cloud-worker` performs scheduled refresh and deletion. Deletion is a job with a receipt, so
  "deleted" means "verified deleted", not "marked deleted".
- Users who will not hand over credentials can point a published report at their own desktop
  agent instead. The agent serves the same compiled requests over a loopback listener and is
  never required.

## Automation

- The CLI and the MCP server are thin wrappers over the same core. Neither has behaviour the
  other lacks.
- They are not separate executables. The `slickbi` binary opens the window with no arguments and
  runs a CLI command (and, later, `slickbi mcp`) when given one, so an installation has one binary
  and one version to update. The app bundle therefore contains the CLI, and the installer only
  links that binary onto `PATH`.
- The MCP server speaks stdio only, binds nothing, and requires a per-session opt-in.
- Print export through automation requires a valid Pro entitlement, checked the same way as the
  GUI. Data export through automation is free, as it is in the GUI.

## Packaging

Every artifact carries one executable, `slickbi`, which serves the window, the CLI and later the
MCP server. An installer places it once (the macOS alpha puts it inside `SlickBI.app`) and adds the
terminal name `slickbi` pointing at that same file, so an app update updates the CLI too.

| Platform | Artifact | Signing |
|---|---|---|
| Windows | MSI and portable zip | Authenticode, HSM-backed certificate |
| macOS | Universal DMG | Developer ID, notarised, hardened runtime |
| Linux | `.deb`, AppImage, AUR package | Repository signing for the AUR-independent formats |

Built per platform on native runners; the engine's C++ dependency makes cross-compilation a
worse trade than three runners.
