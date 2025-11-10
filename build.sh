#!/usr/bin/env bash

set -e

echo "🦀 Building Rust library..."
cd rust
cargo build --release

# Determine actual cargo target directory (may be overridden by CARGO_TARGET_DIR)
if [ -n "$CARGO_TARGET_DIR" ]; then
    ACTUAL_TARGET_DIR="$CARGO_TARGET_DIR"
else
    ACTUAL_TARGET_DIR="target"
fi

# Determine library extension based on OS
if [[ "$OSTYPE" == "darwin"* ]]; then
    LIB_EXT="dylib"
elif [[ "$OSTYPE" == "linux-gnu"* ]]; then
    LIB_EXT="so"
else
    LIB_EXT="dll"
fi

SOURCE_LIB="$ACTUAL_TARGET_DIR/release/liblow_level_dart_rust.$LIB_EXT"
DEST_LIB="target/release/liblow_level_dart_rust.$LIB_EXT"

# Create target directory if it doesn't exist
mkdir -p target/release

# Copy dylib to project's target folder if using external CARGO_TARGET_DIR
if [ "$ACTUAL_TARGET_DIR" != "target" ]; then
    echo "📋 Copying library from $SOURCE_LIB to $DEST_LIB"
    cp "$SOURCE_LIB" "$DEST_LIB"
fi

cd ..

echo ""
echo "🎯 Dart library is ready (no build needed)"
echo ""
echo "📦 Build artifacts:"
echo "   Rust library: rust/target/release/liblow_level_dart_rust.$LIB_EXT"

echo ""
echo "✅ Build complete!"
echo ""
echo "To run examples:"
echo "  cd dart"
echo "  dart pub get"
echo "  dart run bin/main.dart"
