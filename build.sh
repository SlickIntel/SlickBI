#!/bin/sh
# Run the full gate, build the release app, build the DMG, and optionally install it.
#
# Usage:
#   ./build.sh            # tests, release binary, .app, zip and DMG
#   ./build.sh --install  # the above, then install to /Applications or ~/Applications and open
#   ./build.sh --help
set -eu
cd "$(dirname "$0")"

usage() {
    cat <<'USAGE'
Usage: ./build.sh [--install]

Without flags:
  1. cargo xtask ci       (format, clippy, boundaries, all normal tests)
  2. release binary
  3. dist/SlickBI.app, zip and DMG via scripts/package-macos.sh

With --install:
  Does the same, then installs SlickBI.app to /Applications when writable, otherwise
  ~/Applications. Set SLICKBI_INSTALL_DIR to choose another destination. The installed app is
  opened after the copy.
USAGE
}

INSTALL=0
for argument in "$@"; do
    case "$argument" in
        --install)
            INSTALL=1
            ;;
        -h|--help)
            usage
            exit 0
            ;;
        *)
            echo "build.sh: unknown argument '$argument'" >&2
            usage >&2
            exit 2
            ;;
    esac
done

if [ "$(uname -s)" != "Darwin" ]; then
    echo "build.sh: the DMG package and app install are macOS-only" >&2
    exit 1
fi

echo "==> 1/3 Full test and lint gate"
cargo xtask ci

echo "==> 2/3 Release binary and macOS package"
./scripts/package-macos.sh

if [ "$INSTALL" -eq 1 ]; then
    if [ -n "${SLICKBI_INSTALL_DIR:-}" ]; then
        DEST="$SLICKBI_INSTALL_DIR"
    elif [ -w /Applications ]; then
        DEST="/Applications"
    else
        DEST="$HOME/Applications"
    fi
    mkdir -p "$DEST"
    echo "==> 3/3 Installing SlickBI.app to $DEST"
    osascript -e 'tell application "SlickBI" to quit' >/dev/null 2>&1 || true
    sleep 1
    rm -rf "$DEST/SlickBI.app"
    ditto "dist/SlickBI.app" "$DEST/SlickBI.app"
    open "$DEST/SlickBI.app"
    echo "Installed and opened $DEST/SlickBI.app"
else
    echo "==> 3/3 Package only; run ./build.sh --install to install and open it"
fi
