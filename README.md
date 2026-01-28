# HEIC-NOPE
This projects aims to be a simple converter from HEIC to JPEG. It is basically a GUI for [libheif](https://github.com/strukturag/libheif).

### Linux
Run the `build_install_libheif_linux.sh` script to build and install the correct version of libheif (in the ditribution repos usually there are older versions.)

### macOS
Install libheif using Brew: `brew install libheif`.

### Windows and Vcpkg
On windows, libheif is handled by vcpkg. Clone this repository including submodules, or run `git submodule update --init` after cloning. Then to build or run in dev mode use the script `windows_build_run.ps1` from PowerShell with `build` or `dev` as arguments. 

