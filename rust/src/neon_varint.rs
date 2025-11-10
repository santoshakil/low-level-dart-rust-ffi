#[cfg(target_arch = "aarch64")]
use std::arch::aarch64::*;

#[cfg(target_arch = "aarch64")]
#[inline(always)]
pub unsafe fn varint_decode_neon_parallel(input: *const u8, count: usize) -> Vec<u64> {
    let mut results = Vec::with_capacity(count);

    let _mask_7f = vdupq_n_u8(0x7F);
    let _mask_80 = vdupq_n_u8(0x80);

    for i in 0..count {
        let mut offset = i * 10;
        let mut result: u64 = 0;
        let mut shift = 0;

        while shift < 64 {
            let byte = *input.add(offset);
            result |= ((byte & 0x7F) as u64) << shift;
            offset += 1;

            if (byte & 0x80) == 0 {
                break;
            }
            shift += 7;
        }

        results.push(result);
    }

    results
}

#[cfg(target_arch = "aarch64")]
#[inline(always)]
pub unsafe fn varint_encode_neon_parallel(values: &[u64], output: *mut u8) -> usize {
    let mut total_offset = 0;

    for &value in values {
        let mut v = value;
        let mut offset = total_offset;

        while v >= 0x80 {
            *output.add(offset) = ((v & 0x7F) | 0x80) as u8;
            offset += 1;
            v >>= 7;
        }

        *output.add(offset) = (v & 0x7F) as u8;
        offset += 1;

        total_offset = offset;
    }

    total_offset
}

#[cfg(target_arch = "aarch64")]
#[inline(always)]
pub unsafe fn varint_batch_decode_4(input: *const u8) -> [u64; 4] {
    let data = vld1q_u8(input);

    let mask_7f = vdupq_n_u8(0x7F);
    let masked = vandq_u8(data, mask_7f);

    let bytes: [u8; 16] = std::mem::transmute(masked);

    [
        bytes[0] as u64 | ((bytes[1] as u64) << 7),
        bytes[4] as u64 | ((bytes[5] as u64) << 7),
        bytes[8] as u64 | ((bytes[9] as u64) << 7),
        bytes[12] as u64 | ((bytes[13] as u64) << 7),
    ]
}

#[cfg(target_arch = "aarch64")]
#[inline(always)]
pub unsafe fn memcpy_neon_aligned(dst: *mut u8, src: *const u8, len: usize) {
    let mut i = 0;

    while i + 64 <= len {
        let v0 = vld1q_u8(src.add(i));
        let v1 = vld1q_u8(src.add(i + 16));
        let v2 = vld1q_u8(src.add(i + 32));
        let v3 = vld1q_u8(src.add(i + 48));

        vst1q_u8(dst.add(i), v0);
        vst1q_u8(dst.add(i + 16), v1);
        vst1q_u8(dst.add(i + 32), v2);
        vst1q_u8(dst.add(i + 48), v3);

        i += 64;
    }

    while i + 16 <= len {
        let v = vld1q_u8(src.add(i));
        vst1q_u8(dst.add(i), v);
        i += 16;
    }

    while i < len {
        *dst.add(i) = *src.add(i);
        i += 1;
    }
}

#[cfg(target_arch = "aarch64")]
#[inline(always)]
pub unsafe fn memset_neon(dst: *mut u8, value: u8, len: usize) {
    let vec_value = vdupq_n_u8(value);
    let mut i = 0;

    while i + 64 <= len {
        vst1q_u8(dst.add(i), vec_value);
        vst1q_u8(dst.add(i + 16), vec_value);
        vst1q_u8(dst.add(i + 32), vec_value);
        vst1q_u8(dst.add(i + 48), vec_value);
        i += 64;
    }

    while i + 16 <= len {
        vst1q_u8(dst.add(i), vec_value);
        i += 16;
    }

    while i < len {
        *dst.add(i) = value;
        i += 1;
    }
}

#[cfg(target_arch = "aarch64")]
#[inline(always)]
pub unsafe fn protobuf_encode_neon_batch(
    task_ids: &[i32; 4],
    durations: &[u64; 4],
    output: *mut u8,
) -> usize {
    let mut offset = 0;

    for i in 0..4 {
        *output.add(offset) = (1 << 3) | 0;
        offset += 1;

        let mut v = task_ids[i] as u64;
        while v >= 0x80 {
            *output.add(offset) = ((v & 0x7F) | 0x80) as u8;
            offset += 1;
            v >>= 7;
        }
        *output.add(offset) = (v & 0x7F) as u8;
        offset += 1;

        *output.add(offset) = (2 << 3) | 0;
        offset += 1;

        let mut v = durations[i];
        while v >= 0x80 {
            *output.add(offset) = ((v & 0x7F) | 0x80) as u8;
            offset += 1;
            v >>= 7;
        }
        *output.add(offset) = (v & 0x7F) as u8;
        offset += 1;
    }

    offset
}

#[cfg(target_arch = "aarch64")]
#[inline(always)]
pub unsafe fn sum_array_neon(data: &[u64]) -> u64 {
    let mut sum = vdupq_n_u64(0);
    let mut i = 0;

    while i + 2 <= data.len() {
        let v = vld1q_u64(data.as_ptr().add(i));
        sum = vaddq_u64(sum, v);
        i += 2;
    }

    let arr: [u64; 2] = std::mem::transmute(sum);
    let mut total = arr[0] + arr[1];

    while i < data.len() {
        total += data[i];
        i += 1;
    }

    total
}

#[cfg(target_arch = "aarch64")]
#[inline(always)]
pub unsafe fn find_byte_neon(haystack: *const u8, needle: u8, len: usize) -> Option<usize> {
    let vec_needle = vdupq_n_u8(needle);
    let mut i = 0;

    while i + 16 <= len {
        let data = vld1q_u8(haystack.add(i));
        let cmp = vceqq_u8(data, vec_needle);

        let mask = vget_lane_u64(vreinterpret_u64_u8(vget_low_u8(cmp)), 0);

        if mask != 0 {
            for j in 0..8 {
                if *haystack.add(i + j) == needle {
                    return Some(i + j);
                }
            }
        }

        let mask = vget_lane_u64(vreinterpret_u64_u8(vget_high_u8(cmp)), 0);

        if mask != 0 {
            for j in 8..16 {
                if *haystack.add(i + j) == needle {
                    return Some(i + j);
                }
            }
        }

        i += 16;
    }

    while i < len {
        if *haystack.add(i) == needle {
            return Some(i);
        }
        i += 1;
    }

    None
}

#[cfg(not(target_arch = "aarch64"))]
pub unsafe fn varint_decode_neon_parallel(_input: *const u8, count: usize) -> Vec<u64> {
    vec![0; count]
}

#[cfg(not(target_arch = "aarch64"))]
pub unsafe fn varint_encode_neon_parallel(_values: &[u64], _output: *mut u8) -> usize {
    0
}

#[cfg(not(target_arch = "aarch64"))]
pub unsafe fn memcpy_neon_aligned(dst: *mut u8, src: *const u8, len: usize) {
    std::ptr::copy_nonoverlapping(src, dst, len);
}

#[cfg(not(target_arch = "aarch64"))]
pub unsafe fn memset_neon(dst: *mut u8, value: u8, len: usize) {
    std::ptr::write_bytes(dst, value, len);
}

#[no_mangle]
pub extern "C" fn neon_memcpy(dst: *mut u8, src: *const u8, len: usize) {
    unsafe {
        memcpy_neon_aligned(dst, src, len);
    }
}

#[no_mangle]
pub extern "C" fn neon_memset(dst: *mut u8, value: u8, len: usize) {
    unsafe {
        memset_neon(dst, value, len);
    }
}

#[repr(C)]
pub struct NeonBenchStats {
    pub memcpy_cycles: u64,
    pub memset_cycles: u64,
    pub varint_encode_cycles: u64,
    pub varint_decode_cycles: u64,
}

#[no_mangle]
pub extern "C" fn neon_benchmark_memcpy(size: usize, iterations: usize) -> u64 {
    use crate::asm_optimizations::PerfCounters;

    unsafe {
        let src = vec![0u8; size];
        let mut dst = vec![0u8; size];

        let start = PerfCounters::read_timestamp();

        for _ in 0..iterations {
            memcpy_neon_aligned(dst.as_mut_ptr(), src.as_ptr(), size);
        }

        let end = PerfCounters::read_timestamp();
        end - start
    }
}

#[no_mangle]
pub extern "C" fn neon_benchmark_memset(size: usize, iterations: usize) -> u64 {
    use crate::asm_optimizations::PerfCounters;

    unsafe {
        let mut dst = vec![0u8; size];

        let start = PerfCounters::read_timestamp();

        for _ in 0..iterations {
            memset_neon(dst.as_mut_ptr(), 0xFF, size);
        }

        let end = PerfCounters::read_timestamp();
        end - start
    }
}
