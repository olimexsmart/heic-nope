# HEIC-Nope

A lightweight, offline desktop converter for HEIC/HEIF to JPEG and MOV to MP4,
written in Rust with egui, libheif, and FFmpeg. No browser runtime or Node.js is required.

## Use

Add files, review their metadata, then select **Continue** to choose JPEG quality,
concurrent jobs, and an output directory. By default, outputs are written beside
their inputs. Existing outputs with the same name are overwritten. JPEG quality
defaults to 75; video uses the existing MP4 conversion profile. Settings are kept
for the current session. Hover over a failed file's status for error details.

## Run and build

Install stable Rust, Python 3.11+, Git (including submodules), and native build tools.
Initialize dependencies with `git submodule update --init --recursive`.
The platform scripts build static media dependencies through vcpkg and stage FFmpeg
and ffprobe in `bin/`. The first build can take considerable time.

On Windows, install Visual Studio C++ build tools and the Windows SDK; use a
Developer PowerShell so the resource compiler and `dumpbin` are available:

```powershell
.\build_dev_windows.ps1 dev
.\build_dev_windows.ps1 build
```

On Linux (Ubuntu 22.04 or newer), install build dependencies:

```bash
sudo apt-get install build-essential pkg-config cmake nasm libx11-dev libxi-dev libxcursor-dev libxrandr-dev libxinerama-dev libxkbcommon-dev libwayland-dev libegl1-mesa-dev libdbus-1-dev
bash build_dev_linux.sh dev
bash build_dev_linux.sh build
```

On macOS 15 or newer, install Xcode command-line tools and `brew install nasm pkg-config`:

```bash
bash build_dev_macos.sh dev
bash build_dev_macos.sh build
# Intel:
bash build_dev_macos.sh build x86_64-apple-darwin
```

Once native dependencies are configured, standard `cargo check --all-targets`,
`cargo test --locked`, `cargo clippy --all-targets --locked -- -D warnings`, and
`cargo fmt --all -- --check` apply. Use the same vcpkg and static-linking environment
as the platform script; Windows also needs `RUSTFLAGS="-C target-feature=+crt-static"`.
On macOS, also set `MACOSX_DEPLOYMENT_TARGET=15.0`. The Cargo configuration enables
Clang's default runtime libraries for Intel builds, which libheif's CPU detection needs.

## Portable releases

`build` creates a versioned archive in `dist/` for Windows x64, Linux x64,
macOS Apple Silicon, or macOS Intel. Extract Windows/Linux archives and run
`HEIC-Nope`; on macOS extract the ZIP and move `HEIC-Nope.app` to Applications.
Keep the complete directory or app bundle together, including its media tools.

Media libraries are statically linked. Linux requires host glibc, desktop graphics
libraries, OpenGL drivers, and a supported XDG desktop portal backend (GNOME, GTK,
or KDE) for native dialogs; install Zenity for the dialog fallback. The archive
does not install these system dependencies. Windows/macOS releases may show OS
security prompts unless signed with a trusted publisher certificate. macOS builds
are ad-hoc signed by default; `APPLE_SIGNING_IDENTITY` selects another identity.
Notarization is not performed by these scripts.

Release builds locate FFmpeg and ffprobe only inside the package, independent of
the working directory. Development builds also support `HEIC_NOPE_FFMPEG` and
`HEIC_NOPE_FFPROBE` path overrides and local vcpkg tools.

## Motivations

- People send me HEIF and MOV files and I have trouble working with them.
- This started as a Rust and React exercise and evolved into a native Rust app.
- The conversion engine wraps libheif and FFmpeg.
