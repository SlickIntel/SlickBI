# SlickBI

A desktop application for visual data analysis on Windows, macOS and Linux.

Connect a file or a database. Drag fields onto shelves. Build a chart, then another, each on its
own tab. Compose the charts into a styled report that stays current when the charts change. Save
everything to your own disk, as a project folder of JSON, SQL and data files you can track in git.

[![BuyMeACoffee](https://raw.githubusercontent.com/pachadotdev/buymeacoffee-badges/main/bmc-yellow.svg)](https://buymeacoffee.com/darkfoam)

## Status

Alpha. The MVP-scope features are implemented and a macOS alpha bundle can be built with
[`build.sh`](build.sh). The first released MVP target is 0.1.0 — see
[`docs/MVP.md`](docs/MVP.md), [`docs/ALPHA.md`](docs/ALPHA.md) and [`docs/RELEASES.md`](docs/RELEASES.md).

## What is free

Everything that happens on your machine, forever, with no account: all connectors, all charts,
all calculations, unlimited worksheets and reports, raw data export, and automation through the
CLI and an MCP server.

Paid is only for what leaves your machine: print-quality export, self-contained HTML, hosted sync,
and published reports. See [`docs/PRODUCT.md`](docs/PRODUCT.md).

## Documentation

| Document | Contents |
|---|---|
| [`docs/PRODUCT.md`](docs/PRODUCT.md) | Positioning, plans, promises, encryption posture |
| [`docs/FEATURES.md`](docs/FEATURES.md) | The backlog, by feature ID |
| [`docs/RELEASES.md`](docs/RELEASES.md) | Release plan and exit criteria |
| [`docs/MVP.md`](docs/MVP.md) | MVP boundary, acceptance criteria, demo script |
| [`docs/ALPHA.md`](docs/ALPHA.md) | How to run the alpha, known issues and how to report a bug |
| [`docs/EXAMPLE_DATASETS.md`](docs/EXAMPLE_DATASETS.md) | Launch example datasets and their requirements |
| [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) | System design |
| [`docs/TESTING.md`](docs/TESTING.md) | Test strategy and CI gates |
| [`AGENTS.md`](AGENTS.md) | How work happens in this repository |

## Building

Requires a current stable Rust toolchain and a C++ toolchain for the embedded database engine.

SlickBI ships as one binary. The same executable opens the window with no arguments and serves the
command line when given a command, so the app and the CLI are always the same version.

```
./build.sh              # full gate, release binary, .app, zip and DMG
./build.sh --install    # the above, then install the app, link the slickbi command and open it
```

`build.sh --install` installs `SlickBI.app` to `/Applications` or `~/Applications` and links the
binary inside it as `slickbi` in `/usr/local/bin` or `~/.local/bin`.

```
slickbi                      # open the desktop application
slickbi validate MyProject     # a project folder, or a .scz; see slickbi --help
```

### Build caching

The build is dominated by the bundled DuckDB C++ library. `sccache` is used automatically when it
is installed and `~/.cargo/config.toml` sets `rustc-wrapper = "sccache"`; its cache lives in the
user's cache directory and is capped there, so it cannot fill the disk.

`target/` is disposable: `cargo clean` reclaims it. The profiles in `Cargo.toml` keep it small —
the workspace keeps line tables, dependencies carry no debug info. Without that, one build of the
bundled DuckDB carries about 1.8 GB of debug info per artifact, and stale build hashes accumulate
until `target/` reaches hundreds of gigabytes. Measured here: a clean rebuild with a warm cache
takes about two minutes and leaves `target/` at roughly 9 GB.

`cargo xtask ci` alone runs the format, lint, boundary and test gate, and the tests run the CLI
entry point of the real app binary. The DMG is built by `scripts/package-macos.sh`; `build.sh` runs
it after the gate.

## Licence

Proprietary. Free to download and use under the terms in [`LICENSE.md`](LICENSE.md). The workbook
format is documented publicly and is not encumbered by the application licence.
