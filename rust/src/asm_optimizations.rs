use std::arch::asm;
use std::sync::atomic::{AtomicU64, Ordering};

#[repr(C, align(64))]
pub struct CacheLineAligned<T> {
    pub value: T,
}

impl<T> CacheLineAligned<T> {
    pub const fn new(value: T) -> Self {
        Self { value }
    }
}

#[repr(C, align(64))]
pub struct PerfCounters {
    pub cycles: AtomicU64,
    pub instructions: AtomicU64,
    pub cache_misses: AtomicU64,
    pub branch_misses: AtomicU64,
}

impl PerfCounters {
    pub const fn new() -> Self {
        Self {
            cycles: AtomicU64::new(0),
            instructions: AtomicU64::new(0),
            cache_misses: AtomicU64::new(0),
            branch_misses: AtomicU64::new(0),
        }
    }

    #[inline(always)]
    #[cfg(target_arch = "aarch64")]
    pub fn read_timestamp() -> u64 {
        let val: u64;
        unsafe {
            asm!(
                "mrs {}, cntvct_el0",
                out(reg) val,
                options(nomem, nostack, preserves_flags)
            );
        }
        val
    }

    #[inline(always)]
    #[cfg(target_arch = "x86_64")]
    pub fn read_timestamp() -> u64 {
        unsafe {
            let low: u32;
            let high: u32;
            asm!(
                "rdtsc",
                out("eax") low,
                out("edx") high,
                options(nomem, nostack, preserves_flags)
            );
            ((high as u64) << 32) | (low as u64)
        }
    }

    #[inline(always)]
    pub fn start_measurement(&self) -> u64 {
        Self::read_timestamp()
    }

    #[inline(always)]
    pub fn end_measurement(&self, start: u64) {
        let end = Self::read_timestamp();
        self.cycles.fetch_add(end - start, Ordering::Relaxed);
    }
}

#[inline(always)]
#[cfg(target_arch = "aarch64")]
pub unsafe fn prefetch_read<T>(ptr: *const T) {
    asm!(
        "prfm pldl1keep, [{}]",
        in(reg) ptr,
        options(nostack, preserves_flags)
    );
}

#[inline(always)]
#[cfg(target_arch = "aarch64")]
pub unsafe fn prefetch_write<T>(ptr: *mut T) {
    asm!(
        "prfm pstl1keep, [{}]",
        in(reg) ptr,
        options(nostack, preserves_flags)
    );
}

#[inline(always)]
#[cfg(target_arch = "x86_64")]
pub unsafe fn prefetch_read<T>(ptr: *const T) {
    use std::arch::x86_64::_mm_prefetch;
    _mm_prefetch(ptr as *const i8, std::arch::x86_64::_MM_HINT_T0);
}

#[inline(always)]
#[cfg(target_arch = "x86_64")]
pub unsafe fn prefetch_write<T>(ptr: *mut T) {
    use std::arch::x86_64::_mm_prefetch;
    _mm_prefetch(ptr as *const i8, std::arch::x86_64::_MM_HINT_T0);
}

#[repr(C, align(64))]
pub struct ProtobufBatchBuffer {
    pub buffer: [u8; 8192],
    pub write_pos: AtomicU64,
    pub read_pos: AtomicU64,
    _padding: [u8; 48],
}

impl ProtobufBatchBuffer {
    pub const fn new() -> Self {
        Self {
            buffer: [0; 8192],
            write_pos: AtomicU64::new(0),
            read_pos: AtomicU64::new(0),
            _padding: [0; 48],
        }
    }

    #[inline(always)]
    pub unsafe fn write_batch(&mut self, data: &[u8]) -> bool {
        let pos = self.write_pos.load(Ordering::Relaxed) as usize;

        if pos + data.len() > 8192 {
            return false;
        }

        prefetch_write(self.buffer.as_mut_ptr().add(pos));

        self.buffer[pos..pos + data.len()].copy_from_slice(data);

        self.write_pos
            .fetch_add(data.len() as u64, Ordering::Release);

        true
    }

    #[inline(always)]
    pub unsafe fn read_batch(&self, len: usize) -> Option<&[u8]> {
        let pos = self.read_pos.load(Ordering::Relaxed) as usize;
        let write_pos = self.write_pos.load(Ordering::Acquire) as usize;

        if pos + len > write_pos {
            return None;
        }

        prefetch_read(self.buffer.as_ptr().add(pos));

        Some(&self.buffer[pos..pos + len])
    }
}

#[cfg(target_arch = "aarch64")]
pub mod neon {
    use std::arch::aarch64::*;

    #[inline(always)]
    pub unsafe fn varint_encode_batch_simd(values: &[i32; 4]) -> [u8; 20] {
        let mut output = [0u8; 20];
        let mut offset = 0;

        for &val in values {
            let mut v = val as u32;
            while v >= 0x80 {
                output[offset] = ((v & 0x7F) | 0x80) as u8;
                offset += 1;
                v >>= 7;
            }
            output[offset] = (v & 0x7F) as u8;
            offset += 1;
        }

        output
    }

    #[inline(always)]
    pub unsafe fn protobuf_encode_batch(task_ids: &[i32; 4], durations: &[u64; 4]) -> [u8; 80] {
        let mut buffer = [0u8; 80];
        let mut offset = 0;

        for i in 0..4 {
            buffer[offset] = (1 << 3) | 0;
            offset += 1;

            let mut v = task_ids[i] as u32;
            while v >= 0x80 {
                buffer[offset] = ((v & 0x7F) | 0x80) as u8;
                offset += 1;
                v >>= 7;
            }
            buffer[offset] = (v & 0x7F) as u8;
            offset += 1;

            buffer[offset] = (2 << 3) | 0;
            offset += 1;

            let mut v = durations[i];
            while v >= 0x80 {
                buffer[offset] = ((v & 0x7F) | 0x80) as u8;
                offset += 1;
                v >>= 7;
            }
            buffer[offset] = (v & 0x7F) as u8;
            offset += 1;
        }

        buffer
    }

    #[inline(always)]
    pub unsafe fn memory_copy_simd(dst: *mut u8, src: *const u8, len: usize) {
        let mut i = 0;

        while i + 16 <= len {
            let data = vld1q_u8(src.add(i));
            vst1q_u8(dst.add(i), data);
            i += 16;
        }

        while i < len {
            *dst.add(i) = *src.add(i);
            i += 1;
        }
    }
}

pub struct CpuAffinity;

impl CpuAffinity {
    #[cfg(target_os = "linux")]
    pub fn pin_to_core(core: usize) -> Result<(), std::io::Error> {
        use libc::{cpu_set_t, sched_setaffinity, CPU_SET, CPU_ZERO};

        unsafe {
            let mut cpuset: cpu_set_t = std::mem::zeroed();
            CPU_ZERO(&mut cpuset);
            CPU_SET(core, &mut cpuset);

            let result =
                sched_setaffinity(0, std::mem::size_of::<cpu_set_t>(), &cpuset as *const _);

            if result == 0 {
                Ok(())
            } else {
                Err(std::io::Error::last_os_error())
            }
        }
    }

    #[cfg(target_os = "macos")]
    pub fn pin_to_core(_core: usize) -> Result<(), std::io::Error> {
        Ok(())
    }

    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    pub fn pin_to_core(_core: usize) -> Result<(), std::io::Error> {
        Ok(())
    }
}

#[repr(C, align(4096))]
pub struct ZeroCopyRingBuffer<const SIZE: usize> {
    pub buffer: [u8; SIZE],
    pub head: AtomicU64,
    pub tail: AtomicU64,
    pub total_reads: AtomicU64,
    pub total_writes: AtomicU64,
}

impl<const SIZE: usize> ZeroCopyRingBuffer<SIZE> {
    pub const fn new() -> Self {
        assert!(SIZE.is_power_of_two());

        Self {
            buffer: [0; SIZE],
            head: AtomicU64::new(0),
            tail: AtomicU64::new(0),
            total_reads: AtomicU64::new(0),
            total_writes: AtomicU64::new(0),
        }
    }

    #[inline(always)]
    pub unsafe fn write(&mut self, data: &[u8]) -> bool {
        let tail = self.tail.load(Ordering::Relaxed);
        let head = self.head.load(Ordering::Acquire);

        let available = SIZE as u64 - (tail - head);

        if data.len() as u64 > available {
            return false;
        }

        let start = (tail % SIZE as u64) as usize;

        prefetch_write(self.buffer.as_mut_ptr().add(start));

        if start + data.len() <= SIZE {
            self.buffer[start..start + data.len()].copy_from_slice(data);
        } else {
            let first_part = SIZE - start;
            self.buffer[start..].copy_from_slice(&data[..first_part]);
            self.buffer[..data.len() - first_part].copy_from_slice(&data[first_part..]);
        }

        std::sync::atomic::fence(Ordering::Release);
        self.tail.store(tail + data.len() as u64, Ordering::Release);
        self.total_writes.fetch_add(1, Ordering::Relaxed);

        true
    }

    #[inline(always)]
    pub unsafe fn read(&self, len: usize) -> Option<Vec<u8>> {
        let head = self.head.load(Ordering::Relaxed);
        let tail = self.tail.load(Ordering::Acquire);

        if tail - head < len as u64 {
            return None;
        }

        let start = (head % SIZE as u64) as usize;

        prefetch_read(self.buffer.as_ptr().add(start));

        let mut data = vec![0u8; len];

        if start + len <= SIZE {
            data.copy_from_slice(&self.buffer[start..start + len]);
        } else {
            let first_part = SIZE - start;
            data[..first_part].copy_from_slice(&self.buffer[start..]);
            data[first_part..].copy_from_slice(&self.buffer[..len - first_part]);
        }

        std::sync::atomic::fence(Ordering::Release);
        self.head.fetch_add(len as u64, Ordering::Release);
        self.total_reads.fetch_add(1, Ordering::Relaxed);

        Some(data)
    }

    #[inline(always)]
    pub fn available(&self) -> usize {
        let tail = self.tail.load(Ordering::Acquire);
        let head = self.head.load(Ordering::Acquire);
        (tail - head) as usize
    }
}

#[repr(C, align(64))]
pub struct AtomicBatchCounter {
    pub batches_processed: AtomicU64,
    pub messages_processed: AtomicU64,
    pub total_bytes: AtomicU64,
    pub total_cycles: AtomicU64,
}

impl AtomicBatchCounter {
    pub const fn new() -> Self {
        Self {
            batches_processed: AtomicU64::new(0),
            messages_processed: AtomicU64::new(0),
            total_bytes: AtomicU64::new(0),
            total_cycles: AtomicU64::new(0),
        }
    }

    #[inline(always)]
    pub fn record_batch(&self, messages: u64, bytes: u64, cycles: u64) {
        self.batches_processed.fetch_add(1, Ordering::Relaxed);
        self.messages_processed
            .fetch_add(messages, Ordering::Relaxed);
        self.total_bytes.fetch_add(bytes, Ordering::Relaxed);
        self.total_cycles.fetch_add(cycles, Ordering::Relaxed);
    }

    pub fn get_stats(&self) -> BatchStats {
        BatchStats {
            batches: self.batches_processed.load(Ordering::Relaxed),
            messages: self.messages_processed.load(Ordering::Relaxed),
            bytes: self.total_bytes.load(Ordering::Relaxed),
            cycles: self.total_cycles.load(Ordering::Relaxed),
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct BatchStats {
    pub batches: u64,
    pub messages: u64,
    pub bytes: u64,
    pub cycles: u64,
}

impl BatchStats {
    pub fn avg_cycles_per_message(&self) -> f64 {
        if self.messages == 0 {
            0.0
        } else {
            self.cycles as f64 / self.messages as f64
        }
    }

    pub fn avg_bytes_per_message(&self) -> f64 {
        if self.messages == 0 {
            0.0
        } else {
            self.bytes as f64 / self.messages as f64
        }
    }

    pub fn messages_per_batch(&self) -> f64 {
        if self.batches == 0 {
            0.0
        } else {
            self.messages as f64 / self.batches as f64
        }
    }
}

#[inline(always)]
pub fn compiler_fence_acquire() {
    std::sync::atomic::compiler_fence(Ordering::Acquire);
}

#[inline(always)]
pub fn compiler_fence_release() {
    std::sync::atomic::compiler_fence(Ordering::Release);
}

#[inline(always)]
pub fn memory_fence() {
    std::sync::atomic::fence(Ordering::SeqCst);
}

#[inline(always)]
#[cfg(target_arch = "aarch64")]
pub fn yield_cpu() {
    unsafe {
        asm!("yield", options(nomem, nostack, preserves_flags));
    }
}

#[inline(always)]
#[cfg(target_arch = "x86_64")]
pub fn yield_cpu() {
    unsafe {
        asm!("pause", options(nomem, nostack, preserves_flags));
    }
}

#[no_mangle]
pub extern "C" fn PerfCounters_read_timestamp() -> u64 {
    PerfCounters::read_timestamp()
}

#[no_mangle]
pub extern "C" fn asm_prefetch_read(ptr: *const u8) {
    unsafe {
        prefetch_read(ptr);
    }
}

#[no_mangle]
pub extern "C" fn asm_prefetch_write(ptr: *mut u8) {
    unsafe {
        prefetch_write(ptr);
    }
}

#[no_mangle]
pub extern "C" fn CpuAffinity_pin_to_core(core: isize) -> i32 {
    match CpuAffinity::pin_to_core(core as usize) {
        Ok(_) => 0,
        Err(_) => -1,
    }
}

#[no_mangle]
pub extern "C" fn read_timestamp_ffi() -> u64 {
    PerfCounters::read_timestamp()
}

#[no_mangle]
pub extern "C" fn set_cpu_affinity_ffi(core_id: u32) -> bool {
    CpuAffinity::pin_to_core(core_id as usize).is_ok()
}

#[no_mangle]
pub extern "C" fn prefetch_read_ffi(ptr: *const u8) {
    unsafe {
        prefetch_read(ptr);
    }
}

#[no_mangle]
pub extern "C" fn prefetch_write_ffi(ptr: *mut u8) {
    unsafe {
        prefetch_write(ptr);
    }
}
