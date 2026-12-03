#!/bin/bash
# Builds PPT Show Tools for Linux on this machine's processor (x86_64 or
# aarch64) and packages it as .deb, .rpm, AppImage and a portable .tar.gz in
# dist/linux. Runs in GitHub Actions (.github/workflows/linux.yml) inside
# Debian 11, so the app also runs on older distributions (glibc 2.31).
#
# FFmpeg (LGPL build) and PDFium ship with the app; each download is checked
# against a published checksum, and the app accepts its own copies only if
# they are exactly these files.
set -euo pipefail
cd "$(dirname "$0")/.."
ROOT=$PWD
VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' windows/Cargo.toml | head -1)
ARCH=$(uname -m)
case "$ARCH" in
  x86_64) DEB_ARCH=amd64; FFMPEG_ARCH=linux64; PDFIUM_ARCH=linux-x64 ;;
  aarch64) DEB_ARCH=arm64; FFMPEG_ARCH=linuxarm64; PDFIUM_ARCH=linux-arm64 ;;
  *) echo "Unsupported processor: $ARCH" >&2; exit 1 ;;
esac
OUT="$ROOT/dist/linux"
WORK=$(mktemp -d)
trap 'rm -rf -- "$WORK"' EXIT
mkdir -p "$OUT"

# PDFium: one pinned release, checked against the SHA-256 GitHub publishes for it.
PDFIUM_RELEASE="chromium/8193"
fetch_checked() { # url file sha256
  curl -fsSL --retry 3 -o "$2" "$1"
  echo "$3  $2" | sha256sum -c --quiet - || { echo "$2 does not match its checksum." >&2; exit 1; }
}
PDFIUM_TGZ="pdfium-$PDFIUM_ARCH.tgz"
PDFIUM_SHA256=$(grep "^$PDFIUM_TGZ " linux/pdfium-sha256.txt | cut -d' ' -f2)
fetch_checked "https://github.com/bblanchon/pdfium-binaries/releases/download/$PDFIUM_RELEASE/$PDFIUM_TGZ" "$WORK/$PDFIUM_TGZ" "$PDFIUM_SHA256"
mkdir -p "$WORK/pdfium" && tar -xzf "$WORK/$PDFIUM_TGZ" -C "$WORK/pdfium"

# FFmpeg: the current LGPL build of the newest release branch, checked against
# the checksums published with it.
# In GitHub Actions the workflow's read-only token avoids the API's limit for anonymous requests.
API_AUTH=()
[[ -n "${GITHUB_TOKEN:-}" ]] && API_AUTH=(-H "Authorization: Bearer $GITHUB_TOKEN")
FFMPEG_TAG=$(curl -fsSL --retry 3 "${API_AUTH[@]}" https://api.github.com/repos/BtbN/FFmpeg-Builds/releases/latest | sed -n 's/.*"name": *"Latest Auto-Build (\([0-9-]*\) \([0-9]*\):\([0-9]*\))".*/autobuild-\1-\2-\3/p' | head -1)
[[ -n "$FFMPEG_TAG" ]] || { echo "Cannot find the FFmpeg build." >&2; exit 1; }
curl -fsSL --retry 3 -o "$WORK/checksums.sha256" "https://github.com/BtbN/FFmpeg-Builds/releases/download/$FFMPEG_TAG/checksums.sha256"
FFMPEG_TAR=$(awk '{print $2}' "$WORK/checksums.sha256" | tr -d '*' | grep -E "^ffmpeg-n[0-9.]+-[0-9]+-g[0-9a-f]+-$FFMPEG_ARCH-lgpl-[0-9.]+\.tar\.xz$" | sort -V | tail -1)
[[ -n "$FFMPEG_TAR" ]] || { echo "No LGPL FFmpeg build for $FFMPEG_ARCH in $FFMPEG_TAG." >&2; exit 1; }
FFMPEG_SHA256=$(awk -v f="$FFMPEG_TAR" '$2 == f || $2 == "*" f {print $1}' "$WORK/checksums.sha256")
fetch_checked "https://github.com/BtbN/FFmpeg-Builds/releases/download/$FFMPEG_TAG/$FFMPEG_TAR" "$WORK/$FFMPEG_TAR" "$FFMPEG_SHA256"
tar -xJf "$WORK/$FFMPEG_TAR" -C "$WORK"
FFMPEG_DIR="$WORK/${FFMPEG_TAR%.tar.xz}"

# The app, built with the checksums of the two files it ships with.
export PPTSHOWTOOLS_BUNDLED_FFMPEG_SHA256=$(sha256sum "$FFMPEG_DIR/bin/ffmpeg" | cut -d' ' -f1)
export PPTSHOWTOOLS_BUNDLED_PDFIUM_SHA256=$(sha256sum "$WORK/pdfium/lib/libpdfium.so" | cut -d' ' -f1)
(cd windows && cargo build --release --locked)
EXE="$ROOT/windows/target/release/PPTShowTools"
[[ -n "${CARGO_TARGET_DIR:-}" ]] && EXE="$CARGO_TARGET_DIR/release/PPTShowTools"

# The app's folder, the same in every package.
APP="$WORK/app"
mkdir -p "$APP"
install -m 755 "$EXE" "$APP/PPTShowTools"
install -m 755 "$FFMPEG_DIR/bin/ffmpeg" "$APP/ffmpeg"
install -m 644 "$WORK/pdfium/lib/libpdfium.so" "$APP/libpdfium.so"
install -m 644 "$FFMPEG_DIR/LICENSE.txt" "$APP/FFMPEG-LICENSE.txt"
install -m 644 "$WORK/pdfium/LICENSE" "$APP/PDFIUM-LICENSE.txt"
FFMPEG_COMMIT=$(echo "$FFMPEG_TAR" | sed -n 's/.*-g\([0-9a-f]*\)-.*/\1/p')
FFMPEG_VERSION=$(echo "$FFMPEG_TAR" | sed -n 's/^ffmpeg-n\([0-9.]*\)-.*/\1/p')
cat > "$APP/FFMPEG-NOTICE.txt" <<NOTICE
PPT Show Tools for Linux includes FFmpeg (ffmpeg), used only to make the
blurred background copy of a video when slides are resized, and PDFium
(libpdfium.so), used to turn PDF pages into slides.

FFmpeg is free software licensed under the GNU Lesser General Public License
(LGPL) version 2.1 or later; its licence is in FFMPEG-LICENSE.txt. It is a
separate program: PPT Show Tools runs it, it is not linked into the app, and it
can be replaced by any other FFmpeg build. (The app uses its own copy only if it
is the exact file shipped; otherwise it uses one installed on the computer.)

Build: ${FFMPEG_TAR%.tar.xz} (FFmpeg $FFMPEG_VERSION, LGPL build),
from https://github.com/BtbN/FFmpeg-Builds/releases/tag/$FFMPEG_TAG

Source code:
- FFmpeg: https://github.com/FFmpeg/FFmpeg/tree/$FFMPEG_COMMIT
  and https://ffmpeg.org/download.html
- Build scripts used to make this binary: https://github.com/BtbN/FFmpeg-Builds

FFmpeg is a trademark of Fabrice Bellard, originator of the FFmpeg project.

PDFium ($PDFIUM_RELEASE) is licensed under the BSD 3-Clause and Apache 2.0
licences; see PDFIUM-LICENSE.txt. Build: https://github.com/bblanchon/pdfium-binaries
NOTICE

# Desktop integration shared by .deb, .rpm and AppImage.
desktop_files() { # destination root
  install -Dm 644 linux/pptshowtools.desktop "$1/usr/share/applications/pptshowtools.desktop"
  install -Dm 644 windows/assets/icon-256.png "$1/usr/share/icons/hicolor/256x256/apps/pptshowtools.png"
}
installed_tree() { # destination root, marker
  mkdir -p "$1/opt/pptshowtools" "$1/usr/bin"
  cp -p "$APP"/* "$1/opt/pptshowtools/"
  printf '%s\n' "$2" > "$1/opt/pptshowtools/PPTShowTools.installed"
  ln -s /opt/pptshowtools/PPTShowTools "$1/usr/bin/pptshowtools"
  desktop_files "$1"
}
SUMMARY="Merge presentations, PDF to PowerPoint, resize slides, notes, images and media"
DESCRIPTION="PPT Show Tools merges PowerPoint presentations keeping masters, themes, animations, transitions, media and fonts; converts PDFs to slides; resizes slides without changing the design; extracts speaker notes and media; and makes presentations from pictures."

# 1. Portable .tar.gz: settings, reports and logs are never written.
TARBALL="PPTShowTools-$VERSION-Linux-$ARCH.tar.gz"
mkdir -p "$WORK/tar/PPT Show Tools"
cp -p "$APP"/* "$WORK/tar/PPT Show Tools/"
tar --owner=0 --group=0 -czf "$OUT/$TARBALL" -C "$WORK/tar" "PPT Show Tools"

# 2. .deb (Debian, Ubuntu, Linux Mint, Pop!_OS, elementary OS…)
DEB="$WORK/deb"
installed_tree "$DEB" deb
mkdir -p "$DEB/DEBIAN"
cat > "$DEB/DEBIAN/control" <<CONTROL
Package: pptshowtools
Version: $VERSION
Architecture: $DEB_ARCH
Maintainer: PPT Show Tools <https://github.com/mentirosodiyei/PPT-Show-Tools>
Homepage: https://github.com/mentirosodiyei/PPT-Show-Tools
Section: office
Priority: optional
Depends: libc6 (>= 2.31), libgtk-3-0 | libgtk-3-0t64, libgl1, libegl1, libxkbcommon0, libxkbcommon-x11-0
Installed-Size: $(du -sk "$DEB" | cut -f1)
Description: $SUMMARY
 $DESCRIPTION
CONTROL
dpkg-deb --root-owner-group -Zxz --build "$DEB" "$OUT/pptshowtools_${VERSION}_${DEB_ARCH}.deb" >/dev/null

# 3. .rpm (Fedora, RHEL 9 and compatible, openSUSE…). Files are copied as
# they are: no stripping or other changes, so the checksums stay valid.
RPM="$WORK/rpm"
mkdir -p "$RPM"/{BUILD,RPMS,SOURCES,SPECS,SRPMS}
installed_tree "$RPM/root" rpm
cat > "$RPM/SPECS/pptshowtools.spec" <<SPEC
%global debug_package %{nil}
%global __os_install_post %{nil}
%global __provides_exclude_from ^/opt/pptshowtools/.*\$
%global __requires_exclude_from ^/opt/pptshowtools/(ffmpeg|libpdfium\\.so)\$
%global __requires_exclude ^(libpdfium\\.so.*|libc\\.so\\.6\\(GLIBC_PRIVATE\\).*)\$
Name: pptshowtools
Version: $VERSION
Release: 1
Summary: $SUMMARY
License: Proprietary and LGPL-2.1-or-later (FFmpeg) and BSD-3-Clause (PDFium)
URL: https://github.com/mentirosodiyei/PPT-Show-Tools
Requires: (libGL.so.1()(64bit) or libGL.so.1), (libEGL.so.1()(64bit) or libEGL.so.1), (libxkbcommon.so.0()(64bit) or libxkbcommon.so.0), (libxkbcommon-x11.so.0()(64bit) or libxkbcommon-x11.so.0)
%description
$DESCRIPTION
%install
cp -a "$RPM/root/." %{buildroot}/
%files
/opt/pptshowtools
/usr/bin/pptshowtools
/usr/share/applications/pptshowtools.desktop
/usr/share/icons/hicolor/256x256/apps/pptshowtools.png
SPEC
rpmbuild --quiet --define "_topdir $RPM" --target "$ARCH" -bb "$RPM/SPECS/pptshowtools.spec"
cp "$RPM/RPMS/$ARCH/pptshowtools-$VERSION-1.$ARCH.rpm" "$OUT/"

# 4. AppImage (any distribution): one file, runs without installing.
APPDIR="$WORK/AppDir"
mkdir -p "$APPDIR/usr/lib/pptshowtools"
cp -p "$APP"/* "$APPDIR/usr/lib/pptshowtools/"
printf 'appimage\n' > "$APPDIR/usr/lib/pptshowtools/PPTShowTools.installed"
desktop_files "$APPDIR"
cp linux/pptshowtools.desktop "$APPDIR/pptshowtools.desktop"
cp windows/assets/icon-256.png "$APPDIR/pptshowtools.png"
cat > "$APPDIR/AppRun" <<'APPRUN'
#!/bin/sh
exec "${APPDIR:-$(dirname "$(readlink -f "$0")")}/usr/lib/pptshowtools/PPTShowTools" "$@"
APPRUN
chmod 755 "$APPDIR/AppRun"
APPIMAGETOOL_RELEASE="1.9.1"
APPIMAGETOOL="appimagetool-$ARCH.AppImage"
fetch_checked "https://github.com/AppImage/appimagetool/releases/download/$APPIMAGETOOL_RELEASE/$APPIMAGETOOL" "$WORK/$APPIMAGETOOL" "$(grep "^$APPIMAGETOOL " linux/appimagetool-sha256.txt | cut -d' ' -f2)"
chmod 755 "$WORK/$APPIMAGETOOL"
RUNTIME="runtime-$ARCH"
fetch_checked "https://github.com/AppImage/type2-runtime/releases/download/$(grep '^release ' linux/appimage-runtime-sha256.txt | cut -d' ' -f2)/$RUNTIME" "$WORK/$RUNTIME" "$(grep "^$RUNTIME " linux/appimage-runtime-sha256.txt | cut -d' ' -f2)"
ARCH="$ARCH" APPIMAGE_EXTRACT_AND_RUN=1 "$WORK/$APPIMAGETOOL" --no-appstream --runtime-file "$WORK/$RUNTIME" "$APPDIR" "$OUT/PPTShowTools-$VERSION-$ARCH.AppImage" >/dev/null
chmod 755 "$OUT/PPTShowTools-$VERSION-$ARCH.AppImage"

(cd "$OUT" && sha256sum ./*"$VERSION"* | sed 's| \./| |')
