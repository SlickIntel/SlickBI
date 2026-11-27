# AGENTS.md

SlickBI is a closed-source, local-first desktop BI application for Windows, macOS and Linux.
People author charts and dashboards against their own data, keep their workbooks on their own
disks, and pay only for artifacts that leave their machine.

This file is the operating manual for anyone working in this repository, human or agent. It is
deliberately short. The detail lives in the documents below, and those documents are
authoritative.

## Source of truth

| Document | Owns |
|---|---|
| [`docs/PRODUCT.md`](docs/PRODUCT.md) | Positioning, plans and pricing, the promises we make, the sync and encryption posture |
| [`docs/FEATURES.md`](docs/FEATURES.md) | Every feature with an ID, tier, target release and status. **This is the backlog** |
| [`docs/RELEASES.md`](docs/RELEASES.md) | Release plan and the hard exit criteria for each version |
| [`docs/MVP.md`](docs/MVP.md) | MVP boundary, acceptance criteria and the demo script |
| [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) | System design in prose: crates, threads, data flow, services |
| [`docs/TESTING.md`](docs/TESTING.md) | Test strategy, the boundary map and the CI gates |

If code and documentation disagree, that is a defect. Fix whichever is wrong in the same change.

Feature work is named by its ID from `FEATURES.md` (`D05`, `C02`, `X03`). Commits, tests and
issues reference those IDs so the reason for a change is never a matter of memory.

### Naming

- **`0.0.3`** is the internal MVP candidate; **`0.1.0`** is the first released MVP. Neither is a project item number.
- **`MVP-01` … `MVP-20`** are acceptance criteria in `MVP.md`, not milestones. Use the full ID.
- **`DS01` … `DS15`** are example dataset IDs in `EXAMPLE_DATASETS.md`; data-source features use
  `D01` … `D19`.
- **`P0` → `P1` → `P2`** are priority levels, highest to lowest. `P0` blocks the demo or makes
  the product unusable; `P1` is required for the MVP demo or a serious defect; `P2` is normal or
  future work.

## Work tracking

The SlickBI GitHub Project is the execution kanban for bugs, issues, future features and the
roadmap: <https://github.com/users/darkfoam/projects/4> (**SlickBI Development Roadmap**). It is
not a second specification: `PRODUCT.md`, `FEATURES.md`, `RELEASES.md` and `MVP.md` remain
authoritative for scope and acceptance. The project holds live status, owners, target dates and
links.

- Use the existing **Status** field: `Inbox`, `Backlog`, `Ready`, `In progress`, `In review`,
  `Done`. Use the **Work type** field to separate `Roadmap`, `Feature`, `Future feature`, `Bug`
  and `Issue`. Post-MVP work is `Work type = Future feature` and normally `Status = Backlog`; it
  must not sit in the MVP roadmap column.
- **Capture raw thoughts in Inbox.** A title and a sentence are enough there; no priority, size,
  target date or acceptance criteria are required yet. Triage Inbox items into Backlog or close
  them. Do not start work directly from Inbox.
- Use **Priority** (`P0`–`P2`), **Size** (`XS`–`XL`), **Start date** and **Target date** where
  they are known. The official MVP demo target is **Friday, 4 December 2026**.
- Before starting an item, triage it out of Inbox and move it to **In progress** and assign it.
  If the item is missing, create an issue (or a project draft) with its feature ID, evidence,
  expected result and acceptance criteria; a one-line title is not a specification.
- On completion, comment with the commit, the exact verification command and the result, then
  move the item to **Done**. Close the linked issue only when its acceptance criteria pass.
- The project needs the `project` scope once:
  `gh auth refresh --hostname github.com -s project`. Discover it with
  `gh project list --owner darkfoam`; do not create a duplicate.

## Branch model

- `dev` is the integration branch. **All work happens here.**
- `main` is release-only. It receives merges from `dev` at release time, plus hotfixes.
- Feature branches are cut from `dev` as `feat/<feature-id>-<slug>`, for example
  `feat/c03-date-functions`, and are squashed back into `dev`.
- Fix branches are cut from `main` as `fix/<slug>`, merged to `main`, then merged back into `dev`
  so the fix is never lost to the next release.
- Release branches are cut from `dev` as `release/<version>`. Artifacts are built from there.
  After smoke testing, the release branch merges to `main` and is tagged there.

Never push a broken or partial commit to `dev` or `main`. Work in progress stays on the local
machine, in an unpushed branch or a stash.

## Commits

- Atomic: one logical change, one reason to exist. If the message needs "and", split it.
- Every commit builds and passes the test suite on its own. No "will fix in the next commit".
- Conventional commit prefix, then the feature ID where one applies:
  `feat(spec): add chart encoding types (V08)`
- No commented-out code. No `TODO` without an issue or a feature ID. No dead branches.
- Do not mix formatting-only churn with behaviour changes.

## Definition of done

A change is done when all of the following are true:

1. The behaviour is implemented and covered by unit tests.
2. An integration test exists if the change crosses one of the boundaries in `TESTING.md`.
3. `cargo xtask ci` passes locally on the final commit.
4. Documentation is updated: the feature's status in `FEATURES.md`, and any affected behaviour in
   `ARCHITECTURE.md`.
5. The changelog entry is written if the change is user-visible.
6. No new warning, no new lint allowance, no skipped or ignored test.

"The tests pass" is not the same as "it works". Assert the contract: correct numbers, correct
counts, correct error types. A test that only proves something did not error is not a test.

## Testing rules

Full detail in [`docs/TESTING.md`](docs/TESTING.md). The non-negotiables:

- Every public function in every crate has unit tests, including the error paths.
- Every subsystem boundary has an integration test, run against real components, not mocks. The
  one place mocks are acceptable is the network edge (Stripe, object storage).
- The SQL planner is tested with golden files, one directory per dialect.
- The scene is tested with golden geometry plus image comparison between the on-screen renderer
  and the export renderer. A tolerance is allowed; silent drift is not.
- A bug fix includes a test that fails before the fix. Verify it fails by reverting the fix
  locally before committing.
- Never weaken, delete or rewrite an existing test to make new code pass. If a test is wrong,
  say exactly why, with evidence, in the commit message.

## Format stability

Workbooks are people's work. They must open forever.

- The workbook format is versioned. Opening a newer format is refused with a clear message;
  it is never partially loaded.
- Any change to a serialized type requires a migration, a fixture of the old format, and a test
  that the old fixture still opens with identical semantics.
- Golden fixtures live in `crates/workbook/tests/fixtures/` and are never regenerated by hand
  to make a failing test pass.

## Security rules

- Database credentials are never written to a workbook, a log, a crash report or a test fixture.
- Credentials at rest are encrypted with an AEAD cipher and keys never sit next to the ciphertext.
  Passwords are hashed with Argon2id. These are different operations and must not be confused.
- The app makes no network request the user did not initiate. No telemetry, no update pings
  without consent, no extension downloads from DuckDB's default repository.
- Anything that runs a user's SQL from a remote request compiles it from a stored spec and
  validates it against the model. A viewer never submits raw SQL.
- Published dashboards are unlisted by default and `noindex`. Any feature that makes user data
  public requires an explicit confirmation showing exactly what will be published.

## Crate boundaries

Enforced in CI, not by convention:

- Nothing below `scene` may depend on `wgpu`, `winit` or `egui`.
- `spec`, `calc`, `model` and `planner` must not depend on `engine`.
- The application must not talk to DuckDB directly; it goes through `engine`.
- Services must not be linked into the desktop application. The desktop talks to them over HTTP.

## What not to build

The three buckets in `PRODUCT.md` are a contract, not a mood:

- **Not in v1:** hosted storage, sync, publishing, any service that keeps user content.
- **Not planned:** seats, orgs, SSO, comments, row-level security, live-query embeds that require
  us to hold credentials we did not design for.
- **Out of scope:** ETL, orchestration, warehouse modelling, catalogues, being a system of record.

If a task seems to need something in those buckets, stop and raise it before writing code.

## Versioning

| Phase | Pattern | Rules |
|---|---|---|
| Pre-MVP alpha | `0.0.x` | Internal. `0.0.3` is the MVP candidate, not the released MVP. |
| First released MVP | `0.1.0` | The first build put in front of other people. |
| Post-MVP, pre-1.0 | `0.1.x` | **All non-breaking work lives here.** Features and fixes bump only the patch. |
| Pre-1.0 breaking | `0.2.0`, `0.3.0`, … | A minor bump is reserved for a genuinely breaking change; then resume patch releases. |
| Stable | `1.0.0` | Once out of the MVP/Beta stages; workbooks stay compatible within the major version. |
| Post-1.0 breaking | `2.0.0`, `3.0.0`, … | Major bump for a breaking change; otherwise use `1.x.y`. |

`1.0.0` is not scheduled. It is cut only when the MVP/Beta line meets the stability bar in
`RELEASES.md`. Never tag a release above what the roadmap has reached, and never move a tag after
it is pushed.

## Release process

1. Confirm every exit criterion in `RELEASES.md` for the version is met.
2. Update versions, changelog and `FEATURES.md` statuses.
3. Cut `release/<version>` from `dev`, run `cargo xtask ci` and the packaging build.
4. Install and smoke test on macOS, Windows and Linux. Capture evidence for the release notes.
5. Merge to `main`, tag, and publish artifacts. **The maintainer owns version tags.** Agents
   never create, move or push a release tag; prepare the release and ask the maintainer to tag.
6. Merge `main` back into `dev` so the branches never diverge.
