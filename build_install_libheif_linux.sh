#!/bin/bash

set -e  # Exit on any error

echo "Installing libheif 1.21.2 from source..."

# Navigate to temp directory
#cd /tmp

# Download libheif
echo "Downloading libheif..."
wget https://github.com/strukturag/libheif/releases/download/v1.21.2/libheif-1.21.2.tar.gz

# Extract
echo "Extracting..."
tar -xzf libheif-1.21.2.tar.gz
cd libheif-1.21.2

# Build
echo "Building libheif..."
mkdir build
cd build
cmake --preset=release ..
make -j$(nproc)

# Install
echo "Installing libheif..."
sudo make install
sudo ldconfig

# Verify installation
echo "Verifying installation..."
pkg-config --modversion libheif

echo "libheif installation complete!"
