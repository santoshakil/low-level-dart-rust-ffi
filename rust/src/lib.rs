mod arena_allocator;
mod asm_optimizations;
mod async_tasks;
mod callbacks;
mod mmap_shared;
mod neon_varint;
mod simd_protobuf;

pub use arena_allocator::*;
pub use asm_optimizations::*;
pub use async_tasks::*;
pub use callbacks::*;
pub use mmap_shared::*;
pub use neon_varint::*;
pub use simd_protobuf::*;

use std::sync::Once;

static INIT: Once = Once::new();

pub fn initialize() {
    INIT.call_once(|| {
        async_tasks::init_async_runtime();
    });
}

#[no_mangle]
pub extern "C" fn init_library() {
    initialize();
}

#[no_mangle]
#[inline(never)]
pub extern "C" fn _keep_exports_alive() {
    use std::hint::black_box;

    black_box(mmap_shared_create as *const ());
    black_box(mmap_shared_open as *const ());
    black_box(mmap_shared_write as *const ());
    black_box(mmap_shared_read as *const ());
    black_box(mmap_shared_free as *const ());
    black_box(mmap_shared_stats as *const ());
    black_box(mmap_shared_get_ptr as *const ());

    black_box(protobuf_batch_create as *const ());
    black_box(protobuf_batch_destroy as *const ());
    black_box(protobuf_batch_add as *const ());
    black_box(protobuf_batch_encode as *const ());
    black_box(protobuf_batch_free as *const ());
    black_box(protobuf_batch_clear as *const ());
    black_box(protobuf_batch_is_full as *const ());
    black_box(protobuf_batch_count as *const ());

    black_box(arena_alloc_bytes as *const ());
    black_box(arena_reset as *const ());
    black_box(arena_stats as *const ());

    black_box(neon_memcpy as *const ());
    black_box(neon_memset as *const ());
    black_box(neon_benchmark_memcpy as *const ());
    black_box(neon_benchmark_memset as *const ());
}
