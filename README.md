# HEIC-Nope

A desktop converter for HEIC/HEIF to JPEG and MOV to MP4, using Tauri, libheif and FFmpeg.

## Installation and offline use

Conversion takes place locally. The packaged application loads its own frontend,
blocks external navigation and remote frontend requests, and restricts FFmpeg and
ffprobe input protocols to local files. Release builds use only the bundled media
tools; they do not search the system PATH or honor development tool overrides.
There is no application updater, telemetry, or runtime dependency downloader.
Windows WebView2 background networking features are disabled for the app.
These restrictions are application controls, not an operating-system firewall;
OS services, including runtime updates and signature checks, are outside the app's control.

- **Windows x64:** use the NSIS `-setup.exe`. It includes the WebView2 offline
  installer, so installation does not require downloading a runtime. The package
  is larger as a result. Media libraries and the application C runtime are linked
  statically; FFmpeg and ffprobe are included as resources.
- **macOS Intel / Apple Silicon:** choose the DMG for your architecture and copy
  the app into Applications. Media libraries are linked statically and both media
  executables are included and signed ad hoc. Homebrew is not required by users.
- **Linux x64:** use the AppImage for bundled GUI dependencies. Make it executable
  before launching. Ubuntu 22.04 is the build baseline; older glibc versions are
  unsupported. AppImages still rely on the host kernel, graphics stack and basic
  runtime compatibility, and may need FUSE or `--appimage-extract-and-run`.
  The alternative `.deb` uses distribution GTK/WebKit packages and is **not** a
  fully self-contained offline installer; installing missing packages can require
  a package repository connection.

The project currently has no publisher signing certificates. Windows can show
SmartScreen warnings, and macOS Gatekeeper can require an explicit approval in
System Settings > Privacy & Security after an attempted launch. Ad hoc signing
ensures executable integrity but does not provide Developer ID trust or notarization.

## Building

Build machines require network access to fetch build tools and dependencies.
This is separate from installation and application use. Clone with submodules:

```sh
git clone --recurse-submodules <repository-url>
npm ci
```

Install Node.js 24, Rust stable and the platform's Tauri build prerequisites.
The scripts install the required native libraries and tools through the pinned
vcpkg submodule, then stage the platform's FFmpeg and ffprobe into `src-tauri/bin`.

- Windows: install Visual Studio C++ build tools, then run
  `./build_dev_windows.ps1 build` from PowerShell.
- Linux: install the development packages listed in the release workflow, then run
  `bash build_dev_linux.sh build`.
- macOS: install Xcode command line tools, CMake, pkg-config and NASM, then run
  `bash build_dev_macos.sh build aarch64-apple-darwin` or
  `bash build_dev_macos.sh build x86_64-apple-darwin` on matching hardware.
  `APPLE_SIGNING_IDENTITY` defaults to `-` for ad hoc signing; an explicitly supplied
  identity is preserved.

Use `dev` instead of `build` for development. The development frontend uses a local
Vite server. Production builds use the committed Cargo lockfile. Unix builds request
static libheif linking through `SYSTEM_DEPS_LIBHEIF_LINK=static`. Windows uses the
`x64-windows-static-release` triplet to avoid building native dependencies twice
(for Release and Debug). Development mode also uses these optimized native libraries.

## Release checks

The GitHub Actions workflow builds Windows, Linux and both macOS architectures.
It uses `npm ci`, requires release tags to match `src-tauri/Cargo.toml`, and publishes
only tagged builds after every platform passes package inspection. Manual runs
produce downloadable CI artifacts without creating a release.

Before uploading, CI installs the Windows package, extracts both Linux formats,
and mounts each macOS DMG. `scripts/verify-package.py` checks bundled tool locations,
permissions, execution, and native dependencies; macOS signatures are verified too.
A missing artifact or unexpected media dependency fails the release.

These inspections do not replace testing the GUI and representative iPhone HEIC/MOV
conversions on clean supported machines with networking disabled. In particular,
CI's Windows machine already has WebView2, so it does not exercise installation on
a machine missing that runtime.
