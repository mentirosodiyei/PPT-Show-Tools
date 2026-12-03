#!/bin/zsh
# Prepares a release for GitHub: the two macOS disk images, the Windows
# installer and portable zip, the Linux packages (.deb, .rpm, AppImage and
# .tar.gz for x86_64 and aarch64), SHA256SUMS.txt and its signature
# (SHA256SUMS.txt.sig). The apps install an update only if that signature
# is valid, so every release must be made with this script.
#
#   ./build.sh && windows/build-windows.sh
#   gh run download RUN_ID -R mentirosodiyei/PPT-Show-Tools -p 'linux-*' -D dist/linux-run
#     (RUN_ID: the "Linux" workflow run for the release commit, on GitHub Actions)
#   tools/make-release.sh
#   gh release create vVERSION dist/release-VERSION/*
set -eu
cd "${0:A:h}/.."
VERSION=$(sed -n 's/^VERSION=\(.*\)/\1/p' build.sh | head -1)
WINDOWS=$(sed -n 's/^version = "\(.*\)"/\1/p' windows/Cargo.toml | head -1)
[[ "$VERSION" == "$WINDOWS" ]] || { echo "build.sh says $VERSION but windows/Cargo.toml says $WINDOWS." >&2; exit 1; }
OUT="dist/release-$VERSION"
FILES=("dist/PPTShowTools-$VERSION-AppleSilicon.dmg" "dist/PPTShowTools-$VERSION-Intel.dmg" "dist/windows/PPTShowTools-Setup-$VERSION.exe" "dist/windows/PPTShowTools-$VERSION-Windows-portable.zip")
for arch in x86_64 aarch64; do
  deb=$([[ $arch == x86_64 ]] && echo amd64 || echo arm64)
  for name in "pptshowtools_${VERSION}_$deb.deb" "pptshowtools-$VERSION-1.$arch.rpm" "PPTShowTools-$VERSION-$arch.AppImage" "PPTShowTools-$VERSION-Linux-$arch.tar.gz"; do
    FILES+=("dist/linux-run/linux-$arch/$name")
  done
done
for f in "${FILES[@]}"; do [[ -f "$f" ]] || { echo "Missing $f: build the apps first (Linux: download the GitHub Actions run)." >&2; exit 1; }; done
rm -rf -- "${OUT:?}"; mkdir -p "$OUT"
cp "${FILES[@]}" "$OUT/"
(cd "$OUT" && shasum -a 256 PPTShowTools-* pptshowtools[-_]* > SHA256SUMS.txt)
swift tools/release-sign.swift sign "$OUT/SHA256SUMS.txt"
swift tools/release-sign.swift verify "$OUT/SHA256SUMS.txt"
echo "Ready in $OUT:"; ls -1 "$OUT"
