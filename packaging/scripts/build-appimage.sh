#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
VERSION="${1:-0.1.0}"
APP_VERSION="${VERSION#v}"
DIST_DIR="$ROOT_DIR/dist"
TOOLS_CACHE="${OPENDUB_TOOLS_CACHE:-$ROOT_DIR/.cache/packaging-tools}"
WORK_DIR="$(mktemp -d)"
trap 'rm -rf "$WORK_DIR"' EXIT

GUI_BIN="$ROOT_DIR/target/release/opendub-studio"
CLI_BIN="$ROOT_DIR/target/release/opendub-cli"

if [[ ! -x "$GUI_BIN" || ! -x "$CLI_BIN" ]]; then
  echo "Release binaries missing. Run 'cargo build --release --workspace' first." >&2
  exit 1
fi

mkdir -p "$DIST_DIR" "$TOOLS_CACHE"

# 1. Fetch linuxdeploy and GTK plugin if not cached
LINUXDEPLOY="$TOOLS_CACHE/linuxdeploy-x86_64.AppImage"
GTK_PLUGIN="$TOOLS_CACHE/linuxdeploy-plugin-gtk.sh"
if [[ ! -x "$LINUXDEPLOY" ]]; then
  curl -fL --retry 3 -o "$LINUXDEPLOY" \
    "https://github.com/linuxdeploy/linuxdeploy/releases/download/continuous/linuxdeploy-x86_64.AppImage"
  chmod +x "$LINUXDEPLOY"
fi
if [[ ! -x "$GTK_PLUGIN" ]]; then
  curl -fL --retry 3 -o "$GTK_PLUGIN" \
    "https://raw.githubusercontent.com/linuxdeploy/linuxdeploy-plugin-gtk/master/linuxdeploy-plugin-gtk.sh"
  chmod +x "$GTK_PLUGIN"
fi

# 2. Fetch portable static FFmpeg/FFprobe (BtbN/FFmpeg-Builds targeting RHEL8/glibc >= 2.28)
FFMPEG_TAR="$TOOLS_CACHE/ffmpeg-linux64-gpl.tar.xz"
FFMPEG_SRC_REF="https://github.com/BtbN/FFmpeg-Builds/releases/download/latest/ffmpeg-n8.0-latest-linux64-gpl.tar.xz"
if [[ ! -f "$FFMPEG_TAR" ]]; then
  if ! curl -fL --retry 3 -o "$FFMPEG_TAR" "$FFMPEG_SRC_REF"; then
    FFMPEG_SRC_REF="https://github.com/BtbN/FFmpeg-Builds/releases/download/latest/ffmpeg-master-latest-linux64-gpl.tar.xz"
    curl -fL --retry 3 -o "$FFMPEG_TAR" "$FFMPEG_SRC_REF"
  fi
fi

FFMPEG_EXTRACT="$WORK_DIR/ffmpeg-extract"
mkdir -p "$FFMPEG_EXTRACT"
tar -xf "$FFMPEG_TAR" -C "$FFMPEG_EXTRACT" --strip-components=1

if [[ ! -x "$FFMPEG_EXTRACT/bin/ffmpeg" || ! -x "$FFMPEG_EXTRACT/bin/ffprobe" ]]; then
  echo "ERROR: Extracted FFmpeg archive missing bin/ffmpeg or bin/ffprobe" >&2
  exit 1
fi

# 3. Audit FFmpeg component licenses before bundling
APPDIR="$WORK_DIR/AppDir"
LIC_DIR="$APPDIR/usr/share/licenses/opendub-video-studio"
bash "$ROOT_DIR/packaging/scripts/audit-ffmpeg-licenses.sh" \
  "$FFMPEG_EXTRACT/bin/ffmpeg" \
  "$LIC_DIR" \
  "$FFMPEG_SRC_REF"

if [[ -f "$FFMPEG_EXTRACT/LICENSE.txt" ]]; then
  install -m 0644 "$FFMPEG_EXTRACT/LICENSE.txt" "$LIC_DIR/FFMPEG_UPSTREAM_LICENSE.txt"
fi
install -m 0644 "$ROOT_DIR/LICENSE" "$LIC_DIR/LICENSE"
if [[ -f "$ROOT_DIR/THIRD_PARTY_LICENSES.md" ]]; then
  install -m 0644 "$ROOT_DIR/THIRD_PARTY_LICENSES.md" "$LIC_DIR/THIRD_PARTY_LICENSES.md"
fi

# 4. Populate AppDir base layout
mkdir -p \
  "$APPDIR/usr/bin" \
  "$APPDIR/usr/share/applications" \
  "$APPDIR/usr/share/metainfo" \
  "$APPDIR/usr/share/icons/hicolor/256x256/apps" \
  "$APPDIR/usr/share/icons/hicolor/scalable/apps" \
  "$APPDIR/usr/share/fonts/opendub" \
  "$APPDIR/apprun-hooks"

install -m 0755 "$GUI_BIN" "$APPDIR/usr/bin/opendub-studio"
install -m 0755 "$CLI_BIN" "$APPDIR/usr/bin/opendub-cli"
install -m 0644 "$ROOT_DIR/assets/opendub-video-studio.desktop" "$APPDIR/usr/share/applications/opendub-video-studio.desktop"
install -m 0644 "$ROOT_DIR/assets/io.github.opendub_studio.OpenDubVideoStudio.metainfo.xml" "$APPDIR/usr/share/metainfo/io.github.opendub_studio.OpenDubVideoStudio.metainfo.xml"
install -m 0644 "$ROOT_DIR/assets/icons/opendub-video-studio-256.png" "$APPDIR/usr/share/icons/hicolor/256x256/apps/opendub-video-studio.png"
install -m 0644 "$ROOT_DIR/assets/icons/opendub-video-studio.svg" "$APPDIR/usr/share/icons/hicolor/scalable/apps/opendub-video-studio.svg"

# Bundle Persian fonts if installed on builder host (Vazirmatn / Noto Naskh Arabic)
for f in /usr/share/fonts/truetype/vazirmatn/*.ttf /usr/share/fonts/truetype/noto/NotoNaskhArabic*.ttf; do
  if [[ -f "$f" ]]; then
    install -m 0644 "$f" "$APPDIR/usr/share/fonts/opendub/"
  fi
done

# Custom AppRun hook prioritizing bundled FFmpeg/FFprobe and fonts while allowing fallback
cat > "$APPDIR/apprun-hooks/opendub-env.sh" <<'EOF'
#!/bin/sh
export PATH="${APPDIR}/usr/bin:${PATH}"
if [ -x "${APPDIR}/usr/bin/ffmpeg" ]; then
  export OPENDUB_FFMPEG_PATH="${APPDIR}/usr/bin/ffmpeg"
fi
if [ -x "${APPDIR}/usr/bin/ffprobe" ]; then
  export OPENDUB_FFPROBE_PATH="${APPDIR}/usr/bin/ffprobe"
fi
if [ -d "${APPDIR}/usr/share/fonts/opendub" ]; then
  export XDG_DATA_DIRS="${APPDIR}/usr/share:${XDG_DATA_DIRS:-/usr/local/share:/usr/share}"
fi
EOF
chmod 0755 "$APPDIR/apprun-hooks/opendub-env.sh"

# 5. Deploy GTK4 runtime libraries via linuxdeploy + gtk plugin (without FUSE requirement)
export APPIMAGE_EXTRACT_AND_RUN=1
export DEPLOY_GTK_VERSION=4
export PATH="$TOOLS_CACHE:$PATH"

"$LINUXDEPLOY" \
  --appdir "$APPDIR" \
  --executable "$APPDIR/usr/bin/opendub-studio" \
  --executable "$APPDIR/usr/bin/opendub-cli" \
  --desktop-file "$APPDIR/usr/share/applications/opendub-video-studio.desktop" \
  --icon-file "$APPDIR/usr/share/icons/hicolor/256x256/apps/opendub-video-studio.png" \
  --plugin gtk

# Ensure AppImage root has the PNG icon expected by appimagetool.
install -m 0644 "$ROOT_DIR/assets/icons/opendub-video-studio-256.png" "$APPDIR/opendub-video-studio.png"

# 6. Install static FFmpeg and FFprobe AFTER linuxdeploy library scan to preserve static purity
install -m 0755 "$FFMPEG_EXTRACT/bin/ffmpeg" "$APPDIR/usr/bin/ffmpeg"
install -m 0755 "$FFMPEG_EXTRACT/bin/ffprobe" "$APPDIR/usr/bin/ffprobe"

# linuxdeploy blacklists libgpg-error on Ubuntu builders, but libgcrypt inside
# the AppDir needs it at runtime on minimal systems. Bundle it explicitly.
GPG_ERROR_LIB="$(ldconfig -p | grep -m1 'libgpg-error.so.0 ' | awk '{print $NF}')"
if [[ -z "$GPG_ERROR_LIB" || ! -f "$GPG_ERROR_LIB" ]]; then
  echo "ERROR: libgpg-error.so.0 is required by bundled GTK runtime but was not found." >&2
  exit 1
fi
cp -L "$GPG_ERROR_LIB" "$APPDIR/usr/lib/libgpg-error.so.0"

# linuxdeploy deliberately skips several common desktop libraries as if they
# were guaranteed to exist on the target system. Minimal Ubuntu/Fedora images
# do not provide all of them, so include this portable GTK/font/X11 dependency
# set explicitly. Keep glibc and the dynamic loader supplied by the host.
PORTABLE_LIBS=(
  libharfbuzz.so.0
  libfribidi.so.0
  libfontconfig.so.1
  libX11.so.6
  libwayland-client.so.0
  libz.so.1
  libfreetype.so.6
  libxcb.so.1
  libexpat.so.1
  libuuid.so.1
  libcom_err.so.2
  libgmp.so.10
  libstdc++.so.6
)
for SONAME in "${PORTABLE_LIBS[@]}"; do
  SOURCE_LIB="$(ldconfig -p | awk -v soname="$SONAME" '$1 == soname { print $NF; exit }')"
  if [[ -z "$SOURCE_LIB" || ! -f "$SOURCE_LIB" ]]; then
    echo "ERROR: Required portable runtime library not found on builder: $SONAME" >&2
    exit 1
  fi
  install -m 0644 "$SOURCE_LIB" "$APPDIR/usr/lib/$SONAME"
  patchelf --set-rpath '$ORIGIN' "$APPDIR/usr/lib/$SONAME"
done

# AppImage tooling expects the desktop icon at the AppDir root to create .DirIcon.
install -m 0644 "$ROOT_DIR/assets/icons/opendub-video-studio-256.png" "$APPDIR/opendub-video-studio.png"

# 7. Package final AppImage
OUT_APPIMAGE="$DIST_DIR/OpenDub-Video-Studio-${APP_VERSION}-x86_64.AppImage"
export LDAI_OUTPUT="$OUT_APPIMAGE"
export OUTPUT="$OUT_APPIMAGE"

pushd "$WORK_DIR" >/dev/null
"$LINUXDEPLOY" --appdir "$APPDIR" --output appimage
if [[ ! -f "$OUT_APPIMAGE" ]]; then
  GEN_AI="$(find "$WORK_DIR" -maxdepth 1 -name '*.AppImage' | head -n 1)"
  if [[ -z "$GEN_AI" ]]; then
    echo "ERROR: linuxdeploy did not produce an AppImage" >&2
    exit 1
  fi
  mv "$GEN_AI" "$OUT_APPIMAGE"
fi
popd >/dev/null

chmod 0755 "$OUT_APPIMAGE"
ls -lh "$OUT_APPIMAGE"
echo "Built AppImage package: $OUT_APPIMAGE"
