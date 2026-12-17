#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
VERSION="${1:-0.1.0}"
RPM_VERSION="${VERSION#v}"
RPM_VERSION="${RPM_VERSION//-/.}"
DIST_DIR="$ROOT_DIR/dist"

GUI_BIN="$ROOT_DIR/target/release/opendub-studio"
CLI_BIN="$ROOT_DIR/target/release/opendub-cli"

if [[ ! -x "$GUI_BIN" || ! -x "$CLI_BIN" ]]; then
  echo "Release binaries missing. Run 'cargo build --release --workspace' first." >&2
  exit 1
fi

RPM_TOP="$(mktemp -d)"
trap 'rm -rf "$RPM_TOP"' EXIT
mkdir -p "$RPM_TOP"/{BUILD,BUILDROOT,RPMS,SOURCES,SPECS,SRPMS} "$DIST_DIR"

rpmbuild -bb \
  --target x86_64 \
  --define "_topdir $RPM_TOP" \
  --define "pkg_version $RPM_VERSION" \
  --define "src_root $ROOT_DIR" \
  --undefine "dist" \
  "$ROOT_DIR/packaging/rpm/opendub-video-studio.spec"

BUILT_RPM="$(find "$RPM_TOP/RPMS/x86_64" -name '*.rpm' | head -n 1)"
if [[ -z "$BUILT_RPM" ]]; then
  echo "ERROR: No RPM produced by rpmbuild" >&2
  exit 1
fi

OUT_RPM="$DIST_DIR/opendub-video-studio-${RPM_VERSION}.x86_64.rpm"
cp "$BUILT_RPM" "$OUT_RPM"

rpm -qip "$OUT_RPM"
rpm -qlp "$OUT_RPM"
rpm -qpR "$OUT_RPM"
echo "Built RPM package: $OUT_RPM"
