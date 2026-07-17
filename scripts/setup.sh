#!/bin/bash
# SwiftEdit Video — Development environment setup
# Run this once after cloning the repository.

set -e

echo "=== SwiftEdit Video Setup ==="

# Initialize vcpkg submodule
echo ">> Initializing vcpkg..."
git submodule update --init --recursive

# Bootstrap vcpkg
echo ">> Bootstrapping vcpkg..."
if [[ "$OSTYPE" == "msys" || "$OSTYPE" == "win32" ]]; then
    ./vcpkg/bootstrap-vcpkg.bat
else
    ./vcpkg/bootstrap-vcpkg.sh
fi

echo ""
echo "=== Setup complete ==="
echo ""
echo "Make sure Qt 6.7+ is installed via the Qt Online Installer."
echo "  https://www.qt.io/download-qt-installer"
echo ""
echo "To build:"
echo "  cmake --preset default"
echo "  cmake --build --preset default"
