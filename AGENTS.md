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
roadmap: <https://github.com/orgs/SlickIntel/projects/1> (**SlickBI Roadmap**). It is not a second
specification: `PRODUCT.md`, `FEATURES.md`, `RELEASES.md` and `MVP.md` remain authoritative for
scope and acceptance. The project holds live status, owners, target dates and links.

Progress and work tasks live in the GitHub project, not in this repository. `WIP.md` is a local
scratch/planning reference only: it is gitignored and must never be committed. When a plan in
`WIP.md` is ready to build, turn it into project items (tracking issues with sub-issues) and drive
the work from the project.

- Use the existing **Status** field: `Backlog`, `Ready`, `In progress`, `In review`, `Done`.
  Post-MVP work normally sits in `Backlog`.
- Use **Priority** (`P0`–`P2`), **Size** (`XS`–`XL`), **Start date** and **Target date** where they
  are known.
- Before starting an item, move it to **In progress** and assign it. If the item is missing, create
  an issue (or a tracking issue with sub-issues) with the feature ID, evidence, expected result and
  acceptance criteria; a one-line title is not a specification.
- The project needs the `project` scope once:
  `gh auth refresh --hostname github.com -s project`. Discover it with
  `gh project list --owner SlickIntel`; do not create a duplicate.

### Closing a task

A task is closed when its acceptance criteria are **demonstrated**, not when the code is written.
The order matters; each step is cheap and skipping one is how a project drifts from reality.

1. **Verify on the exact tree.** Run `cargo xtask ci` on the final commit, not an earlier head, and
   keep the result: the command, the exit status and the suite count. A green run on a different
   commit is not evidence.
2. **Land it on `dev`, then on `main`.** Work merges into `dev` as it finishes; `dev` merges into
   `main` when the wave is complete, and a task is closed only once it is on `main`. With one
   contributor, a pull request is optional, not a second gate. Never merge with the gate red and
   never push a partial commit.
3. **Comment on the issue**, before closing it, with: the commit hash(es) on `main`; the exact
   verification command and its result; each acceptance criterion and how it was checked (the test
   name, or the manual step); and anything deliberately left out, naming the issue that owns it.
4. **Close the issue** in the same step. If any acceptance criterion is unmet, do not close it:
   say what remains and leave it open, or open the issue that owns the remainder and link it.
5. **Move the project item to `Done`** and add the same commit hash to it. The project is the live
   view, the issue is the record; they move together or the next reader is misled.
6. **Tracking issues** close only when every sub-issue is closed. Tick a sub-item when its own
   criteria pass, not when its parent looks nearly finished.

Rules that override the order:

- A **bug** closes only with a regression test that fails without the fix; name the test and say
  that you saw it fail.
- A **format or migration** change closes only with the old fixture still opening.
- A **UI change** closes with evidence: a screenshot or recording, or the maintainer's confirmation
  when the result is a matter of taste and cannot be asserted.
- A **workaround** does not close the issue whose owning-layer defect remains; link the workaround
  and keep the defect open.
- **Closing is not releasing.** Version tags belong to the maintainer, and a closed issue never
  moves a release on its own.
- Never close an issue to make the project look complete. An open issue with an honest comment is
  better than a closed one with a caveat.

## Branch model

- `dev` is the **working branch**: all work lands here first, finished or not yet released.
- `main` is the **completed branch**: it holds only work whose acceptance criteria are demonstrated.
  It moves only by merging `dev` into it, at a wave boundary, with the gate green.
- Feature branches are cut from `dev` as `feat/<feature-id>-<slug>`, for example
  `feat/c03-date-functions`, and are merged back into `dev`.
- Fix branches are cut from `dev` as `fix/<slug>` and merged back into `dev`.
- Release branches are cut from `main` as `release/<version>`. Artifacts are built from there.
  After smoke testing, the release branch merges to `main` and is tagged there.

Never push a broken or partial commit to `main`. Work in progress stays on `dev`, in an unpushed
branch or a stash. `main` is what "complete" means, so an unfinished feature on `main` is a defect
in the process, not a small blemish.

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
3. Cut `release/<version>` from `main`, run `cargo xtask ci` and the packaging build.
4. Install and smoke test on macOS, Windows and Linux. Capture evidence for the release notes.
5. Merge to `main`, tag, and publish artifacts. **The maintainer owns version tags.** Agents
   never create, move or push a release tag; prepare the release and ask the maintainer to tag.
