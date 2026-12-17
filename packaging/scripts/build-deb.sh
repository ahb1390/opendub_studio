#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
VERSION="${1:-0.1.0}"
# Debian upstream version must start with a digit and exclude underscores
DEB_VERSION="${VERSION#v}"
ARCH="amd64"
PKG_NAME="opendub-video-studio"
DIST_DIR="$ROOT_DIR/dist"
STAGE_DIR="$(mktemp -d)"
trap 'rm -rf "$STAGE_DIR"' EXIT

GUI_BIN="$ROOT_DIR/target/release/opendub-studio"
CLI_BIN="$ROOT_DIR/target/release/opendub-cli"

if [[ ! -x "$GUI_BIN" || ! -x "$CLI_BIN" ]]; then
  echo "Release binaries missing. Run 'cargo build --release --workspace' first." >&2
  exit 1
fi

mkdir -p \
  "$DIST_DIR" \
  "$STAGE_DIR/DEBIAN" \
  "$STAGE_DIR/usr/bin" \
  "$STAGE_DIR/usr/share/applications" \
  "$STAGE_DIR/usr/share/metainfo" \
  "$STAGE_DIR/usr/share/icons/hicolor/48x48/apps" \
  "$STAGE_DIR/usr/share/icons/hicolor/128x128/apps" \
  "$STAGE_DIR/usr/share/icons/hicolor/256x256/apps" \
  "$STAGE_DIR/usr/share/icons/hicolor/512x512/apps" \
  "$STAGE_DIR/usr/share/icons/hicolor/scalable/apps" \
  "$STAGE_DIR/usr/share/doc/$PKG_NAME"

install -m 0755 "$GUI_BIN" "$STAGE_DIR/usr/bin/opendub-studio"
install -m 0755 "$CLI_BIN" "$STAGE_DIR/usr/bin/opendub-cli"
install -m 0644 "$ROOT_DIR/assets/opendub-video-studio.desktop" "$STAGE_DIR/usr/share/applications/opendub-video-studio.desktop"
install -m 0644 "$ROOT_DIR/assets/io.github.opendub_studio.OpenDubVideoStudio.metainfo.xml" "$STAGE_DIR/usr/share/metainfo/io.github.opendub_studio.OpenDubVideoStudio.metainfo.xml"

install -m 0644 "$ROOT_DIR/assets/icons/opendub-video-studio-48.png" "$STAGE_DIR/usr/share/icons/hicolor/48x48/apps/opendub-video-studio.png"
install -m 0644 "$ROOT_DIR/assets/icons/opendub-video-studio-128.png" "$STAGE_DIR/usr/share/icons/hicolor/128x128/apps/opendub-video-studio.png"
install -m 0644 "$ROOT_DIR/assets/icons/opendub-video-studio-256.png" "$STAGE_DIR/usr/share/icons/hicolor/256x256/apps/opendub-video-studio.png"
install -m 0644 "$ROOT_DIR/assets/icons/opendub-video-studio-512.png" "$STAGE_DIR/usr/share/icons/hicolor/512x512/apps/opendub-video-studio.png"
install -m 0644 "$ROOT_DIR/assets/icons/opendub-video-studio.svg" "$STAGE_DIR/usr/share/icons/hicolor/scalable/apps/opendub-video-studio.svg"

install -m 0644 "$ROOT_DIR/LICENSE" "$STAGE_DIR/usr/share/doc/$PKG_NAME/copyright"
if [[ -f "$ROOT_DIR/README.md" ]]; then
  install -m 0644 "$ROOT_DIR/README.md" "$STAGE_DIR/usr/share/doc/$PKG_NAME/README.md"
fi

INSTALLED_KB="$(du -sk "$STAGE_DIR/usr" | awk '{print $1}')"

cat > "$STAGE_DIR/DEBIAN/control" <<EOF
Package: $PKG_NAME
Version: $DEB_VERSION
Section: video
Priority: optional
Architecture: $ARCH
Maintainer: OpenDub Contributors <maintainers@opendub.local>
Installed-Size: $INSTALLED_KB
Depends: libc6 (>= 2.35), libgtk-4-1 (>= 4.6.0), libglib2.0-0 (>= 2.72.0), libfontconfig1, ffmpeg
Recommends: fonts-vazirmatn | fonts-noto-core
Homepage: https://github.com/opendub-studio/opendub-video-studio
Description: Standalone Linux video dubbing sync, mixing, and subtitle studio
 OpenDub Video Studio combines original video files with dubbed audio tracks
 without external browser extensions or online services. Features automatic
 black-screen extension, sync offset compensation, multi-track/mixed audio,
 and soft or hardcoded Persian/RTL bilingual subtitles powered by FFmpeg.
EOF

cat > "$STAGE_DIR/DEBIAN/postinst" <<'EOF'
#!/bin/sh
set -e
if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database -q /usr/share/applications || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
  gtk-update-icon-cache -q -t -f /usr/share/icons/hicolor || true
fi
EOF
chmod 0755 "$STAGE_DIR/DEBIAN/postinst"

cat > "$STAGE_DIR/DEBIAN/postrm" <<'EOF'
#!/bin/sh
set -e
if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database -q /usr/share/applications || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
  gtk-update-icon-cache -q -t -f /usr/share/icons/hicolor || true
fi
EOF
chmod 0755 "$STAGE_DIR/DEBIAN/postrm"

OUT_DEB="$DIST_DIR/${PKG_NAME}_${DEB_VERSION}_${ARCH}.deb"
dpkg-deb --build --root-owner-group "$STAGE_DIR" "$OUT_DEB"
dpkg-deb --info "$OUT_DEB"
dpkg-deb --contents "$OUT_DEB"
echo "Built DEB package: $OUT_DEB"
