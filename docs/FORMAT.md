# The SlickBI project format

Version 2. This document is the public specification for a SlickBI project: the directory form the
application saves, and the single-file `.scz` form it can also read and export. It is published so
that a project can be read, diffed and archived without SlickBI.

The machine-readable definition is [`workbook.schema.json`](workbook.schema.json), generated from
the same Rust types the application serialises. For the exact name, type and default of every
field, the schema is authoritative; this document explains the shape, the meaning and the rules.

## Containers

A project is a **directory**. One file per entity is what makes a project reviewable in git: editing
one chart changes one small file, so `git log` is that chart's history and a rename is a rename.

```
project.json                    the manifest: metadata and the list of parts
models/<name>.json              one semantic model per file
worksheets/<name>.json          one chart per file
reports/<name>.json             one report per file
queries/<Query Name>.sql        one query per file, exactly the text the author typed
data/<table>.parquet            extracts, one per table
.gitignore                      excludes data/
```

- `project.json` is required. It carries the document fields that are not an entity (see below),
  the order the parts are shown in, and the file each query lives in.
- Part file names come from the entity's name, lowercased with single dashes (`Revenue by region` →
  `worksheets/revenue-by-region.json`). Two names that produce the same file name get `-2`, `-3`.
- The name inside the part is unchanged when the file name changes, so renaming an entity is a file
  rename and git follows it. A save removes the parts the previous manifest listed and this one does
  not, and never touches a file the project does not own.
- `data/` holds read-only snapshots of source data, one Parquet file per table, named after the
  table's SQL name. It is binary, may hold personal data, and is therefore excluded by the
  `.gitignore` written into every new project. Sharing data is an explicit export, never a side
  effect of saving.
- Part paths are relative to the project directory. A path that is absolute or contains `..` is
  refused, so a manifest cannot read outside its project.

### The manifest

`project.json` is a plain JSON object:

```json
{
  "format_version": 2,
  "kind": "slickbi-project",
  "id": "book-1",
  "meta": { "name": "Annual review" },
  "connections": [],
  "parameters": [],
  "theme": { "name": "Light" },
  "models": ["models/sales.json"],
  "worksheets": ["worksheets/revenue-by-region.json"],
  "reports": ["reports/annual-review.json"],
  "queries": [
    { "id": "query_1", "name": "Top regions", "file": "queries/Top regions.sql" }
  ]
}
```

`kind` must be `slickbi-project`. The arrays are the order the parts appear in the application.
A query's `id` and `name` live in the manifest because a `.sql` file must stay pure SQL; the SQL
text is the file's whole content.

## The single-file form

A `.scz` is a zip archive with the same document inside one `workbook.json`:

```
workbook.json        the document (see below)
data/<table>.parquet optional extracts, one per table, named after the table
```

- `workbook.json` is required and is the single source of truth.
- Any other entry is ignored, so a future version can add sidecars without breaking older readers.

SlickBI **reads** `.scz` because workbooks must open forever. It no longer saves one: saving writes
the project directory, and `File → Export → Workbook (.scz)…` writes a single file with **no data**,
for a bug report or a template. Nothing in either container is a secret; passwords, keys and tokens
never appear in a project.

## Versioning

The document carries a top-level `format_version` integer. A project carries it in `project.json`;
the parts inherit it. The version this build reads and writes is **2**.

- A document with a **newer** version is refused before any other field is read, with a typed
  "unsupported version" error. It is never partially loaded.
- A document with a missing or non-integer `format_version` is refused with its own error.
- A version 1 document or project is migrated to version 2 on open; its meaning is unchanged.

### Migration policy

1. The format version is bumped only together with a migration step in `slickbi-spec` and a
   committed fixture of the previous version.
2. Each migration is a pure function from one version's JSON to the next; it never needs the
   application, an engine or a display.
3. Opening a previous version runs the chain of migrations and must produce identical semantics for
   the document's meaning (the fields may gain defaults; a chart must measure the same thing).
4. The published schema is kept per version; the changelog records what changed and what the
   migration did.

## The document

Assembled from the manifest and its parts, a `Workbook` has these top-level fields:

| Field | Type | Notes |
|---|---|---|
| `format_version` | integer | `2` for this document. |
| `id` | string | Workbook identifier. |
| `meta` | `WorkbookMeta` | `name` (required), `description`, `created`, `modified`, `app_version`. Timestamps are informational and may be absent. |
| `connections` | array of `Connection` | Data sources. Never a secret. Kinds: `csv`, `parquet`, `json`, `excel`, `open_document`, `numbers`, `sqlite`, `postgres`, `mysql`. A database connection records `options.mode` as `live` or `snapshot`. |
| `models` | array of `DataModel` | Tables, columns, fields, relationships. One file each. |
| `worksheets` | array of `Worksheet` | One chart per tab. One file each. |
| `reports` | array of `Report` | Composed documents that reference worksheets. One file each. |
| `parameters` | array of `Parameter` | Named values calculations and filters can read. |
| `queries` | array of `NamedQuery` | SQL documents the author saved. One `.sql` file each. |
| `theme` | `Theme` or absent | Default palette, background, foreground, font. |

Inside a workbook, every object is addressed by a stable string identifier (`WorksheetId`,
`FieldId`, …). Reports reference worksheets by id; worksheets reference models and fields by id.
Identifiers are unique within their kind.

### The semantic model

A `DataModel` holds `tables` (each with `columns`, a name, a classified type and nullability) and
`fields`. A `Field` exposes either a column or a calculated expression:

- `source` is tagged: `{"kind":"column","column":"…"}` or
  `{"kind":"expression","expression":"…"}`. The expression language is owned by `slickbi-calc`.
- `role` is `dimension` or `measure`; `data_type` is one of `integer`, `number`, `text`, `boolean`,
  `date`, `timestamp`, `unknown`.
- `format` optionally describes display (`number` with decimals/thousands/currency, `date` with a
  pattern, or `text` with a character cap).
- `hidden` and `description` are presentation metadata; neither changes a query.

### Parameters

A workbook may declare `parameters`: objects with an `id`, a `name`, a `data_type` and a current
`value` (a tagged scalar). A calculation refers to one as `[Name]`; a filter may set `parameter`
to its id instead of listing literal values. Changing a parameter re-renders every worksheet that
reads it.

### Queries

A `NamedQuery` is a SQL document the author wrote:

- `id` and `name` identify it; `name` is unique within the workbook, without regard to case, because
  it becomes a file name.
- `sql` is the text exactly as typed, stored verbatim as `queries/<name>.sql`.

Loading a project reads every listed `.sql` file into the document, so the queries are available
without opening files by hand. **Saving a project never runs a query, and opening one never runs a
query either**; the text is preserved, not executed. Execution belongs to a separate feature.

### Worksheets

A `Worksheet` owns what a chart **measures** and is never edited by a report:

- `mark` selects the shape: `bar`, `line`, `area`, `point`, `rect`, `text`, `arc`, `donut`, `table`,
  `rule`.
- `encoding` holds the shelves: `x`, `y`, `x2`, `y2`, `color`, `size`, `opacity`, `shape`, `text`,
  `detail[]`, `tooltip[]`. Each non-empty shelf carries a field id, an aggregation and optional
  title/scale. Every non-aggregated shelf becomes part of the `GROUP BY`.
- `filters` are predicates applied before aggregation.
- `transforms` are steps between reading and drawing (`bin`, `aggregate`, `calculate`, `window`,
  `sort`, `limit`).
- `sort` and `limit` order and cap the result.

### Reports

A `Report` owns **presentation only**:

- `canvas` (width and height), `target` (`screen` or `print` with page setup), `theme`, `elements`.
- A chart element holds a `worksheet` id and presentation `overrides` (`show_title`, `show_legend`,
  `show_axes`, `padding`, `border`, `background`) plus an optional title. It can never change the
  fields, aggregation or filters; a report that needs different data references a forked worksheet.
- A text element holds markdown.

Deleting a worksheet that a report references leaves the reference in place; the report renders a
placeholder. A missing worksheet is not a malformed document.

## Validation

On load, `slickbi-spec` checks structural invariants: non-empty names, unique identifiers, unique
query names (without regard to case), every worksheet's model and fields exist, every report element
has an area, and a chart's fields belong to its model. Validation is separate from parsing so an
in-memory draft may be invalid without being unrepresentable.

## Schema

`docs/workbook.schema.json` is generated from the implementation and committed. Two tests keep it
honest:

- the committed file equals the freshly generated schema (so it cannot drift), and
- a representative workbook, serialised by the application, validates against that schema with
  zero errors (MVP-20).

`cargo run -p slickbi-app -- schema` prints the current schema.

## Changelog

- **2** — the project directory, one file per model, worksheet, report and query, and the `queries`
  collection. Version 1 documents migrate with no queries and otherwise identical meaning.
- **1** — first public format: workbook metadata, connections, models (single table and
  relationships), worksheets, reports and theme.
