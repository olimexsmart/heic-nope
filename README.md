# HEIC-NOPE
This projects aims to be a simple converter from HEIC to JPEG and MOV to MP4. It is basically a GUI for [libheif](https://github.com/strukturag/libheif) and ffmpeg.

### Linux
Run the `build_install_libheif_linux.sh` script to build and install the correct version of libheif (in the ditribution repos usually there are older versions.) The `build_dev_linux.sh` script also installs ffmpeg through vcpkg and copies the bundled binary into `src-tauri/bin`.

### macOS
Install libheif using Brew: `brew install libheif`. The macOS build script also bundles ffmpeg from vcpkg into `src-tauri/bin`.

### Windows and Vcpkg
On windows, libheif is handled by vcpkg. Clone this repository including submodules, or run `git submodule update --init` after cloning. The Windows build script also installs ffmpeg through vcpkg and stages `ffmpeg.exe` into `src-tauri/bin`. Then to build or run in dev mode use the script `windows_build_run.ps1` from PowerShell with `build` or `dev` as arguments.
