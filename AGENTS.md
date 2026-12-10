# Project Purpose
Provide a cross-platform, lightweight and easy-to-use utility that converts HEIF into JPEG and MOV into MPEG.
The idea is to handle easily media produced by iPhones and other Apple devices.

# Frontend
Native Rust egui UI, hosted by eframe. Use rfd for native file dialogs.

# Backed
Rust conversion core independent of the UI runtime. The application links against `libheif` and bundles FFmpeg/ffprobe. Keep blocking media work off the UI thread.
