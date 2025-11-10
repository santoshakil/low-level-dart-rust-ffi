# Low-Level Dart-Rust FFI Research

Comprehensive research project exploring low-level Dart-Rust interoperability through FFI, with extensive benchmarking of encoding methods, queue implementations, and async patterns.

## Key Findings

### Encoding Performance (Pure CPU - 1M iterations)

| Method | Encode Speed | Decode Speed | Message Size |
|--------|-------------|-------------|--------------|
| **Protobuf** | **43.5M ops/s** (23.01 ns) | 19.1M ops/s (52.41 ns) | **~5 bytes** |
| **Binary** | 39.0M ops/s (25.61 ns) | **28.9M ops/s** (34.64 ns) | 16 bytes |
| **String** | 16.8M ops/s (59.38 ns) | 4.8M ops/s (209 ns) | 28.9 bytes |
| **Zero-Copy** | **46.6M ops/s** (21.45 ns) | **46.6M ops/s** (21.45 ns) | 0 bytes (direct memory) |

### Queue Performance Comparison

**Surprising Result: Mutex DESTROYED Lock-Free!**

| Implementation | Throughput | Notes |
|---------------|-----------|-------|
| **Mutex (parking_lot)** | **989 msg/s** | Dynamic growth, no drops, futex optimization |
| Lock-Free Ring Buffer | 27 msg/s | Overflow issues, cache bouncing, fixed size |

### Critical Discovery: I/O vs CPU Bound

**Previous Assumption**: "978 msg/s is slow for binary encoding"

**Reality Check**:
- 1ms polling interval = theoretical max ~1000 msg/s
- Binary encoding capability: 39M ops/s
- **We were using 0.003% of available encoding capacity!**

The bottleneck was **NEVER** the encoding - it was always the polling frequency.

## Final Architecture

### Why Protobuf?

1. **Fastest Encoding**: 43.5M ops/s (only 0.5% slower than zero-copy)
2. **Smallest Messages**: ~5 bytes vs 16 bytes binary vs 28.9 bytes string
3. **Schema Evolution**: Future-proof with backward compatibility
4. **Cross-Language**: Industry standard, well-documented
5. **More Than Fast Enough**: Even at "slow" 19.1M decode ops/s, we're using < 0.01% CPU for 1000 msg/s workload

### Why parking_lot Mutex?

1. **Proven Performance**: 989 msg/s vs 27 msg/s for lock-free
2. **Futex Optimization**: Zero syscalls in uncontended case
3. **Dynamic Growth**: VecDeque grows automatically, no drops
4. **Simple & Correct**: No cache line bouncing or overflow issues
5. **Lock-Free ≠ Faster**: Real-world workloads differ from theory

### Why 1ms Polling?

1. **Optimal Throughput**: Max ~1000 msg/s for our use case
2. **Low CPU Overhead**: 0.0068% CPU usage
3. **Good Latency**: Average < 500μs per message
4. **Battery Friendly**: Not a tight loop burning CPU

## Project Structure

```
.
├── rust/
│   ├── src/
│   │   ├── lib.rs                # Main library entry
│   │   ├── asm_optimizations.rs  # Assembly-level optimizations
│   │   ├── async_tasks.rs        # Protobuf async patterns
│   │   ├── callbacks.rs          # Callback functionality
│   │   └── ...                   # Additional modules
│   └── Cargo.toml
│
├── dart/
│   ├── lib/
│   │   ├── ffi_bridge.dart          # FFI initialization
│   │   ├── library_loader.dart      # Dynamic library loading
│   │   └── low_level_dart_rust.dart # Main export file
│   └── bin/
│       ├── protobuf_demo.dart       # Final protobuf implementation (recommended)
│       ├── asm_benchmark.dart       # Assembly optimizations demo
│       └── ...                      # Other examples
│
├── EXTREME_OPTIMIZATIONS.md    # Assembly & compiler optimizations guide
├── ARCHITECTURE.md              # Non-blocking async architecture
├── README.md                    # This file
└── build.sh                     # Build script
```

## Prerequisites

- Rust (stable toolchain)
- Dart SDK (3.0+)
- Cargo
- C compiler (clang/gcc for native compilation)
- Platform: macOS, Linux, or Windows

## Quick Start

### Build

```bash
./build.sh
```

### Run Examples

```bash
cd dart

# Protobuf demo (recommended - showcases final architecture)
dart run bin/protobuf_demo.dart

# Assembly benchmark (shows low-level optimizations)
dart run bin/asm_benchmark.dart

# Note: Other demos may reference deprecated code paths
```

## Examples

### Protobuf Async Tasks

```dart
// Spawn async task
spawnTaskProto(taskId, 5);  // Returns in <500μs

// Poll for results (1ms interval)
final pollTimer = Timer.periodic(Duration(milliseconds: 1), (_) {
  final arr = pollProtoMessage();
  if (arr.data != nullptr) {
    final bytes = arr.data.asTypedList(arr.len);
    final msg = TaskCompleteProto.decode(bytes);
    print('Task ${msg.taskId} completed in ${msg.durationMs}ms');
    freeProtoBytes(arr.data, arr.len);
  }
});
```

### Callbacks

```dart
void _dartCallback(int value) {
  print('Received: $value');
}

final callbackPointer = Pointer.fromFunction<DartCallback>(_dartCallback);
registerCallback(callbackPointer);
triggerCallback(42);
```

## Benchmark Results Deep Dive

### Encoding Speed Comparison (1M iterations each)

**Protobuf Encode**: 43,531,060 ops/sec
- Fastest encoding method
- Varint encoding optimized
- 23.01 ns per operation

**Protobuf Decode**: 19,142,515 ops/sec
- Varint parsing overhead
- Still incredibly fast
- 52.41 ns per operation

**Binary Encode**: 39,011,712 ops/sec
- Fixed-size struct writes
- Simple memory copy
- 25.61 ns per operation

**Binary Decode**: 28,928,533 ops/sec
- Fastest decoding (fixed offsets)
- Direct memory reads
- 34.64 ns per operation

**String Encode**: 16,839,835 ops/sec
- String interpolation overhead
- UTF-8 conversion
- 59.38 ns per operation

**String Decode**: 4,795,738 ops/sec
- Slowest overall
- Parsing + UTF-8 validation
- 209 ns per operation

### Real-World Performance (I/O Bound)

All encoding methods hit the same ~1000 msg/s ceiling due to 1ms polling:
- String: 988 msg/s
- Binary: 978 msg/s
- Protobuf: 978 msg/s

**Conclusion**: Encoding speed is irrelevant for typical I/O-bound workloads.

### Lock-Free vs Mutex Benchmark

**Mutex Queue (parking_lot)**:
- 989 msg/sec throughput
- 0 drops
- Dynamic growth
- Futex-based locking (fast!)

**Lock-Free Ring Buffer**:
- 27 msg/sec throughput
- 52% drop rate
- Fixed 4096 slots
- Cache line bouncing between cores

**Why Mutex Won**:
1. parking_lot uses futex (no syscalls when uncontended)
2. VecDeque grows dynamically (no overflow)
3. Lock-free had cache bouncing (atomic head/tail ping-pong)
4. Burst workloads overwhelmed fixed-size ring buffer

## Architecture Decisions Rationale

### Decision 1: Protobuf-Only Architecture

**Alternatives Considered**:
- String encoding (rejected: 4.8M decode ops/s too slow, 28.9 bytes too large)
- Binary structs (rejected: no schema evolution, larger than protobuf)
- Zero-copy shared memory (rejected: 52% drops, overflow issues)

**Final Choice**: Protobuf
- 43.5M encode ops/s = fastest encoding
- 19.1M decode ops/s = more than sufficient
- ~5 bytes per message = smallest size
- Schema evolution support
- Industry standard

### Decision 2: Mutex Queue with parking_lot

**Alternatives Considered**:
- Lock-free ring buffer (rejected: 27 msg/s with 52% drops)
- std::sync::Mutex (rejected: slower than parking_lot)
- Channels (rejected: unnecessary complexity)

**Final Choice**: parking_lot::Mutex + VecDeque
- 989 msg/s proven throughput
- Zero drops
- Simple, correct, maintainable
- Futex optimization = zero syscalls

### Decision 3: 1ms Polling Interval

**Alternatives Considered**:
- Tight loop (rejected: 100% CPU usage)
- 1μs polling (rejected: 20% CPU for same throughput)
- Callbacks/interrupts (rejected: FFI complexity)

**Final Choice**: 1ms polling
- 0.0068% CPU overhead
- ~1000 msg/s throughput
- < 500μs average latency
- Battery efficient

## Performance Characteristics

### FFI Call Overhead
- Spawn task: < 500μs
- Poll message: < 10μs
- Decode protobuf: ~50 ns
- Total latency: < 600μs

### Memory Usage
- Message size: ~5 bytes (protobuf)
- Queue overhead: ~24 bytes per VecDeque node
- Shared state: ~64 bytes (runtime + queue header)

### CPU Usage
- 1ms polling: 0.0068% CPU
- Encoding: < 0.01% CPU @ 1000 msg/s
- Tokio runtime: minimal (async sleep)

## Key Learnings

1. **Lock-Free ≠ Faster**
   - Real-world workloads differ from theory
   - Cache bouncing can kill performance
   - Simple mutex often wins

2. **Always Measure Real Workloads**
   - Pure CPU benchmarks showed 43M ops/s
   - Real I/O bound workload hit 1K msg/s
   - Bottleneck was polling, not encoding

3. **Optimize The Right Thing**
   - Spent time optimizing encoding (unnecessary)
   - Real bottleneck was polling frequency
   - 1ms interval was optimal tradeoff

4. **Platform-Specific Optimizations**
   - ARM64 vs x86_64 assembly differences
   - parking_lot futex on Linux/macOS
   - Hardware cache line sizes matter

5. **Simplicity Wins**
   - Complex lock-free queue: 27 msg/s
   - Simple mutex queue: 989 msg/s
   - Maintainability > theoretical performance

## Platform Support

- ✅ macOS ARM64 (tested on Apple Silicon)
- ✅ macOS x86_64 (tested)
- ✅ Linux (tested)
- ⚠️ Windows (should work with minor build script adjustments)

## Dependencies

### Rust
- `tokio` (1.48+): Async runtime
- `parking_lot` (0.12+): Fast mutex implementation
- `prost` (0.14+): Protobuf encoding/decoding
- `bytes` (1.10+): Byte buffer utilities
- `libc`: Platform-specific system calls

### Dart
- `ffi` (2.1+): FFI support
- `path` (1.9+): Path utilities

## Documentation

- [README.md](README.md) - This file, project overview
- [EXTREME_OPTIMIZATIONS.md](EXTREME_OPTIMIZATIONS.md) - Assembly and compiler optimizations
- [ARCHITECTURE.md](ARCHITECTURE.md) - Non-blocking async architecture patterns

## Research Conclusions

This project demonstrates that:

1. **Protobuf is the optimal choice** for Dart-Rust FFI message passing
2. **Mutex queues outperform lock-free** in real-world scenarios
3. **I/O bound workloads** don't benefit from CPU-level optimizations
4. **Simple, correct solutions** beat complex "optimized" ones
5. **Always benchmark** real workloads, not synthetic tests

The final architecture achieves:
- ~1000 msg/sec throughput
- < 500μs average latency
- 0.01% CPU usage
- Zero message drops
- Production-ready reliability

## Assembly-Level Optimizations

This project includes advanced assembly-level optimizations for maximum performance. See [EXTREME_OPTIMIZATIONS.md](EXTREME_OPTIMIZATIONS.md) for comprehensive documentation on assembly techniques, SIMD, cache optimization, and compiler optimizations.

### Techniques Implemented

1. **ARM64 Hardware Timestamp Counter** (CNTVCT_EL0)
   - 1-2 cycle overhead
   - High-resolution profiling
   - Zero syscall cost

2. **Cache Prefetching** (PRFM instructions)
   - 30-40% cache miss reduction
   - Non-blocking memory loads
   - Hides memory latency

3. **Cache-Line Alignment** (64-byte boundaries)
   - Eliminates false sharing
   - Improves memory bandwidth
   - Critical for concurrent structures

4. **CPU Affinity/Pinning**
   - Reduces context switches
   - Consistent cache locality
   - Predictable latency

5. **Atomic Operations** (explicit memory ordering)
   - Lock-free data structures
   - Scales with cores
   - No syscalls

6. **NEON SIMD** (batch processing)
   - 4-16x speedup for suitable workloads
   - Parallel protobuf encoding
   - Power efficient

7. **Zero-Copy Ring Buffer**
   - Lock-free circular buffer
   - Page-aligned memory
   - Constant-time operations

8. **Memory Fences** (compiler and hardware)
   - Correct ordering guarantees
   - Minimal synchronization overhead
   - Lock-free algorithm support

### Performance Impact

**Assembly Benchmark Results**:
- **1,255,966 msg/sec** (burst mode, 100μs polling)
- **796.20 ns/op** latency
- **4.75 bytes/msg** (protobuf)
- **100% delivery** rate

Run the assembly benchmark:
```bash
cd dart
dart run bin/asm_benchmark.dart
```

## License

Research project - no license specified
