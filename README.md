# PPT Show Tools

PPT Show Tools is a desktop app for macOS, Windows and Linux that works on PowerPoint files without opening PowerPoint. Every operation creates a new file, never changes the original, and checks the result against the source before reporting success.

Author: David Redondo García & Claude.

## Download

Get the latest version from **[Releases](https://github.com/mentirosodiyei/PPT-Show-Tools/releases)**:

| System | File |
|---|---|
| Mac with Apple Silicon (M1 and later), macOS 14 or later | `PPTShowTools-<version>-AppleSilicon.dmg` |
| Mac with Intel, macOS 14 to 26 | `PPTShowTools-<version>-Intel.dmg` |
| Windows 10/11, 64-bit | `PPTShowTools-Setup-<version>.exe` (installer) or `…-Windows-portable.zip` (no installation) |
| Debian, Ubuntu, Linux Mint, Pop!_OS, elementary OS… | `pptshowtools_<version>_amd64.deb` (`_arm64.deb` on ARM) |
| Fedora, RHEL 9 / Rocky / Alma, openSUSE… | `pptshowtools-<version>-1.x86_64.rpm` (`.aarch64.rpm` on ARM) |
| Any Linux (Arch, Manjaro, others), no installation | `PPTShowTools-<version>-x86_64.AppImage` (`-aarch64` on ARM) or `…-Linux-x86_64.tar.gz` (portable folder) |

- **macOS:** open the DMG and drag PPT Show Tools to Applications. The app is not notarised, so the first time macOS says it cannot be opened: click **Done**, then go to **System Settings → Privacy & Security**, scroll down and click **Open Anyway** next to PPT Show Tools. This is needed only once.
- **Windows:** the installer is not signed. If SmartScreen warns, click **More info → Run anyway**. It installs for your user only and needs no administrator rights.

- **Linux:** install the package with your software centre, or with `sudo apt install ./pptshowtools_<version>_amd64.deb` / `sudo dnf install ./pptshowtools-<version>-1.x86_64.rpm`; it appears among your applications and as `pptshowtools` on the command line. For the AppImage, make it executable (`chmod +x PPTShowTools-*.AppImage`, or Properties → Allow executing) and open it. Needs glibc 2.31 or later (2020 onwards) and GTK 3, which desktop distributions include.

Not sure which Mac you have? Apple menu → About This Mac: "Chip: Apple M…" is Apple Silicon, "Processor: Intel" is Intel.

## Screenshots

The macOS and Windows apps look and work the same; these are from the Windows version.

<p align="center">
  <a href="docs/screenshots/merge.png"><img src="docs/screenshots/merge.png" width="420" alt="Merge: the presentations to combine, in order"></a>
  <a href="docs/screenshots/images.png"><img src="docs/screenshots/images.png" width="420" alt="Images to PowerPoint: pictures, layout, transition and background colour"></a>
</p>
<p align="center">
  <a href="docs/screenshots/media.png"><img src="docs/screenshots/media.png" width="420" alt="Extract media: which kinds and which slides"></a>
  <a href="docs/screenshots/settings.png"><img src="docs/screenshots/settings.png" width="420" alt="Settings: the slide size used by every function"></a>
</p>

*Merge · Images to PowerPoint · Extract media · Settings*

## Functions

Everything is on one screen: choose a **Function** and follow the controls below it.

| Function | What it does |
|---|---|
| **Merge** | Combines presentations in the order shown. Each one keeps its own masters, themes, animations, transitions, media and embedded fonts. **Merge and save with PowerPoint…** also has Microsoft PowerPoint open and save the result (AppleScript on macOS, COM on Windows; not on Linux, which has no PowerPoint), without using your keyboard or mouse. |
| **PDF to PowerPoint** | One slide per PDF page, as an image. Slides take the size set in Settings (with *Automatic*, the first page's proportion); text is not editable. |
| **Resize slides** | Changes the slides to the size set in Settings (with *Automatic*, to 16:9) without changing the design; only the background grows (see *How slides are resized*). |
| **Extract notes** | One black 16:9 slide per original slide, with its speaker notes as editable white text. Slides without notes show “No Notes on this slide”. |
| **Images to PowerPoint** | Pictures or folders (dropped or chosen) become a presentation: one per slide, four per slide, or a random mix of one to four. Pictures are never cropped or stretched; JPEG, PNG and GIF go in byte for byte, HEIC/HEIF, WebP, AVIF, TIFF and BMP are converted (JPEG, or PNG with transparency) and sideways photos are turned upright. "Random order" shuffles the pictures instead of keeping the order shown. Optional transition (fade, push, wipe, split, cover, dissolve, zoom, random) and automatic advance. One per slide uses a black background; with four per slide or random you choose the background colour. |
| **Extract media** | Copies the pictures, sounds and videos placed on all slides, or on the slides you list (for example `1-3, 5, 8`), into a new folder named after the presentation, byte for byte, as `slide-03-image-1.png`. Choose which kinds to extract. A file used on several slides is extracted once; poster frames of videos and sounds, pictures from layouts and masters, and media only linked outside the file are not extracted (the report lists the links). |

## Settings: slide size

- **Automatic** (default): if every presentation has the same proportion (for example all 4800 × 1344 px), the largest of their sizes is used. With mixed proportions the largest 16:9 input is used (1920 × 1080 px if none is 16:9).
- **Fixed size**: 16:9 at 1280 × 720, 1920 × 1080 or 3840 × 2160 px, 4:3 at 1024 × 768 px, or a **Custom** size such as 4800 × 1344 px. Typing a custom width or height selects *Custom*. Merge, PDF to PowerPoint and Resize slides all use it.

### How slides are resized

When a merge combines presentations of different sizes, each one is resized to the output size on its own before they are joined. Resizing never changes the design:

- The whole slide is scaled as one block, by the factor that fits it in the new size, and centred. Nothing moves relative to anything else, nothing is stretched and nothing is cropped; text keeps its proportions and fonts scale with everything else.
- Only the background grows into the new margins. Plain and gradient backgrounds cover them by themselves. Picture backgrounds, and pictures that fill the slide, are extended with the colours of their own edges, fading into a soft wash, so the join does not show (PNG and JPEG; other formats keep their margins in the background colour).
- Videos are never modified. A video that filled the slide keeps its own proportion, centred; behind it, a copy covers the whole slide without distortion (cropped only outside the slide), heavily blurred and silent, and plays and pauses with it. macOS makes the copy itself (AVFoundation). Windows uses [FFmpeg](https://ffmpeg.org), which ships with the installer and the portable zip (LGPL build; see `FFMPEG-NOTICE.txt`). The app uses that copy only if it is exactly the file it was built with; otherwise it looks for an FFmpeg installed on the computer, and without one the background is a blurred still of the video's first frame (the report says so).
- Animations and motion paths are mapped into the centred content (PowerPoint measures them as fractions of the slide), so every movement covers the same part of the design; transitions are unchanged.

Pixels are measured as in PowerPoint, at 96 per inch (1 px = 9525 EMU). PowerPoint allows 96–5376 px per side. On macOS the setting is stored in the app's preferences; on Windows in `%APPDATA%\PPT Show Tools\settings.json` (the portable version keeps it only while it is open).

## Updates

The app checks GitHub for a newer version a few seconds after it starts and then every 12 hours. When there is one, it shows what is new and lets you choose:

- **Install:** the update is downloaded, checked and installed, and the app opens again.
  - On macOS it replaces itself in its folder (usually Applications).
  - The installed Windows app runs the new installer silently.
  - The portable Windows app replaces its files in its own folder.
  - On Linux, the .deb or .rpm is installed with the system's package tool after you authorise it (your password, through pkexec); the AppImage replaces its own file; the portable folder replaces its files.
- **Not now:** the app asks again at the next check.
- **Skip this version:** the app doesn't ask about this version again.

Settings has **Check for updates automatically** (on by default) and **Check now**. While automatic checks are off, the app sends nothing to GitHub.

The only request is to GitHub's public release list. It carries the app's version (as the user agent) and, as with any web request, your IP address. Nothing else is sent.

**Security:** an update is installed only if both checks pass:

- the release's `SHA256SUMS.txt` carries a valid Ed25519 signature from the author's release key;
- the download matches its SHA-256 checksum.

A file replaced on GitHub, or along the way, is refused; on macOS, so is a disk image that doesn't contain the expected version. Versions up to 0.9.0 have no updater: install 0.10.0 by hand once.

## Checks and reports

Nothing is written next to the files you convert. Reports and error logs go to a logs folder and are deleted after 30 days:

| Version | Reports and logs |
|---|---|
| macOS | `~/Library/Logs/PPT Show Tools` |
| Windows, installed | `%LOCALAPPDATA%\PPT Show Tools\Logs` (removed by the uninstaller) |
| Windows, portable zip | None: it writes no reports, logs or settings file |
| Linux, .deb, .rpm or AppImage | `~/.cache/PPT Show Tools/Logs` (settings in `~/.config/PPT Show Tools/settings.json`) |
| Linux, portable .tar.gz | None: it writes no reports, logs or settings file |

**Open report** in the app opens the report of the last conversion. Each report holds slide order and count, text, animation and timing trees, transitions, notes, SHA-256 of media/fonts/embedded objects, content types, unique IDs and internal relationships. Packages are treated as untrusted input: ZIP paths, symbolic links, duplicate entries and oversized archives are refused.

A merge keeps only the first presentation's document properties and macros (macros only in a PPTM output); the others' are removed. Linked files or addresses outside the presentation are kept and listed in the report. See [docs/security-review-2026-11.md](docs/security-review-2026-11.md).

For scripts, `PPTSHOWTOOLS_REPORTS_NEXT_TO_OUTPUT=1` writes `<output>.report.json` beside the output instead, and `PPTSHOWTOOLS_LOG_DIR` changes the logs folder.

The checks are structural. They do not certify visual fidelity, playback, fonts or SmartArt/OLE rendering; review the result in PowerPoint.

## Building

**macOS** (Swift/SwiftUI, macOS 14+), as two separate apps:

```sh
./build.sh   # → dist/PPTShowTools-<version>-AppleSilicon.dmg (arm64) and dist/PPTShowTools-<version>-Intel.dmg (x86_64)
```

The Apple Silicon app contains no Intel code, so it never runs through Rosetta, which macOS 28 removes. Intel Macs are supported up to macOS 26. Each DMG holds the app and a link to Applications: open it and drag PPT Show Tools onto Applications.

**Windows** (Rust, built on the Mac with `cargo-xwin` and NSIS):

```sh
windows/build-windows.sh   # → dist/windows/PPTShowTools-Setup-<version>.exe and a portable zip
# The first build downloads the pinned FFmpeg LGPL build (168 MB) into ~/Library/Caches/PPTShowTools-ffmpeg
# and checks it against the checksum published with that release.
```

**Linux** (the same Rust app, built by GitHub Actions: [.github/workflows/linux.yml](.github/workflows/linux.yml)): every push builds the .deb, .rpm, AppImage and portable .tar.gz for x86_64 and aarch64 in Debian 11 (`linux/package-linux.sh`), runs the test suite against them, installs each package on Debian, Ubuntu, Fedora, Rocky Linux, openSUSE and Arch Linux and uses it, and takes screenshots of the window. Linux uses PDFium to draw PDF pages and the LGPL FFmpeg build for video backgrounds; both ship with the app and are accepted only if they are exactly the files it was built with. The window uses OpenGL on X11 or Wayland, and GTK file dialogs.

Build caches live in `~/Library/Caches/PPTShowTools-*`, outside synced folders.

**Publishing a release** (the updater only installs signed releases):

```sh
./build.sh && windows/build-windows.sh
gh run download <run-id> -p 'linux-*' -D dist/linux-run   # the "Linux" Actions run of the release commit
tools/make-release.sh                      # → dist/release-<version>/: both DMGs, both Windows files, the 8 Linux files, SHA256SUMS.txt and SHA256SUMS.txt.sig
gh release create v<version> dist/release-<version>/*
```

The signing key is created once with `swift tools/release-sign.swift keygen`. It lives in `~/Library/Application Support/PPT Show Tools Release/`, readable only by its owner and never in this repository. Keep a backup of it: without it, new versions cannot be installed by the updater, only by hand.

## Command line

Both builds accept the same commands (used by the test suite):

```sh
PPTShowTools --merge [--size WxH] output.pptx input1.pptx input2.pptx […]
PPTShowTools --merge-powerpoint [--size WxH] output.pptx input1.pptx input2.pptx […]
PPTShowTools --resize [--size WxH] output.pptx input.pptx
PPTShowTools --pdf-to-ppt [--size WxH] output.pptx input.pdf
PPTShowTools --extract-notes output.pptx input.pptx
PPTShowTools --check-update                       # JSON: current and latest version
PPTShowTools --download-update                    # downloads and checks the newer version, prints its path
PPTShowTools --extract-media [--kinds images,audio,video] [--slides all|1-3,5] destination-folder input.pptx
PPTShowTools --images-to-ppt [--size WxH] [--layout one|four|random] [--transition NAME] [--advance SECONDS] [--background RRGGBB] [--order shown|random] output.pptx image-or-folder […]
```

`--size` takes pixels (`4800x1344`) or `auto`. `--fit-non169` is still accepted by older scripts and ignored.

## Tests

```sh
cd tests && python3 -m unittest test_guards test_conversion_tools test_scaler_fit test_office_text test_native_checkpoint test_work_kit_audit test_hardening test_slide_size test_audit_fixes test_adaptive_resize test_reports test_security test_video_resize test_images test_media test_updater test_audit_2026_11b test_images_shuffle
```

`PPTSHOWTOOLS_BIN=<path>` runs the same suite against another build, such as the Windows engine compiled for macOS. On macOS all 51 tests pass. The Windows engine passes all except the two PDF tests, which need the Windows PDF renderer. On Linux the whole suite runs in GitHub Actions against the packaged app. `cargo test` in `windows/` runs the Rust unit tests.

## Status

Both apps have been tried on real Macs and PCs. Still to be checked on Windows: the Windows-only security changes, the blurred video copies (FFmpeg's Windows encoder) and HEIC/AVIF pictures. Still to be checked in PowerPoint: resized backgrounds and the playback of video backgrounds. The Linux version is built and checked automatically on GitHub Actions (tests, installation on six distributions, screenshots) but has not yet been tried on a real Linux desktop. The apps are not signed or notarised, so macOS and Windows show a warning the first time.
