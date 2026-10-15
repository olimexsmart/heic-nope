# HEIC-Nope

A desktop converter for HEIC/HEIF to JPEG and MOV to MP4, using Tauri, libheif and FFmpeg.

## Run and compile

Install Node.js, Rust, and the native build tools required by Tauri for your platform. From the project directory, use the platform script to install the vcpkg dependencies and start the desktop app in development mode:

### Windows
```powershell
.\build_dev_windows.ps1 dev
```

### Linux
```bash
./build_dev_linux.sh dev
```

### macOS (Apple Silicon by default; use x86_64-apple-darwin for Intel)
```

./build_dev_macos.sh dev
```

To compile a production build, run the same command with `build` instead of `dev` (for example, `./build_dev_linux.sh build`). The scripts build the required native dependencies with vcpkg and invoke the Tauri build. On macOS, you can pass `aarch64-apple-darwin` or `x86_64-apple-darwin` as a second argument to select the target.

## Motivations
- People send me HEIF and MOV files and I have troubles working with them
- This started as a Rust and React excercise, ended up as an experiment on what is possible with pure vibe coding.
- The implementation is very boring, it is just a wrapper to C libraries
