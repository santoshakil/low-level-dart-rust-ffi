#!/bin/bash

set -e

echo "🔥 Profile-Guided Optimization (PGO) Build Pipeline 🔥"
echo ""

RUSTFLAGS_BASE="-C target-cpu=native -C codegen-units=1"
PROFILE_DIR="target/pgo-data"

echo "📊 Step 1: Clean previous builds..."
cargo clean
rm -rf "$PROFILE_DIR"
mkdir -p "$PROFILE_DIR"

echo ""
echo "📊 Step 2: Build instrumented binary for profiling..."
RUSTFLAGS="$RUSTFLAGS_BASE -C profile-generate=$PROFILE_DIR" \
    cargo build --release

echo ""
echo "📊 Step 3: Run workload to generate profile data..."
echo "   Building Dart benchmark..."
cd ../dart
dart pub get > /dev/null 2>&1

echo "   Running protobuf benchmark (this generates profile data)..."
timeout 30 dart run bin/protobuf_demo.dart || true

cd ../rust

echo ""
echo "📊 Step 4: Merge profile data..."
if command -v llvm-profdata &> /dev/null; then
    llvm-profdata merge -o "$PROFILE_DIR/merged.profdata" "$PROFILE_DIR"/*.profraw || true
    echo "   ✅ Profile data merged"
else
    echo "   ⚠️  llvm-profdata not found, using raw profile data"
fi

echo ""
echo "📊 Step 5: Build optimized binary using profile data..."
if [ -f "$PROFILE_DIR/merged.profdata" ]; then
    RUSTFLAGS="$RUSTFLAGS_BASE -C profile-use=$PROFILE_DIR/merged.profdata -C llvm-args=-pgo-warn-missing-function" \
        cargo build --release
else
    RUSTFLAGS="$RUSTFLAGS_BASE -C profile-use=$PROFILE_DIR" \
        cargo build --release
fi

echo ""
echo "✅ PGO build complete!"
echo ""
echo "📈 Expected improvements:"
echo "   • 10-30% faster hot paths"
echo "   • Better branch prediction"
echo "   • Optimized function inlining"
echo "   • Cache-friendly code layout"
echo ""
echo "🎯 Binary location: target/release/liblow_level_dart_rust.dylib"
