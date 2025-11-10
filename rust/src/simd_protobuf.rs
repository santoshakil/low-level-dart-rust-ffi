#[repr(C, align(64))]
pub struct ProtobufBatch {
    pub task_ids: [i32; 16],
    pub durations: [u64; 16],
    pub count: usize,
}

impl ProtobufBatch {
    pub const fn new() -> Self {
        Self {
            task_ids: [0; 16],
            durations: [0; 16],
            count: 0,
        }
    }

    #[inline(always)]
    pub fn add(&mut self, task_id: i32, duration: u64) -> bool {
        if self.count >= 16 {
            return false;
        }
        self.task_ids[self.count] = task_id;
        self.durations[self.count] = duration;
        self.count += 1;
        true
    }

    pub fn is_full(&self) -> bool {
        self.count >= 16
    }

    pub fn clear(&mut self) {
        self.count = 0;
    }
}

#[inline(always)]
pub unsafe fn varint_encode_asm(mut value: u64, buffer: *mut u8) -> usize {
    let mut offset = 0;

    #[cfg(target_arch = "aarch64")]
    {
        while value >= 0x80 {
            let byte = ((value & 0x7F) | 0x80) as u8;
            *buffer.add(offset) = byte;
            offset += 1;
            value >>= 7;
        }
        *buffer.add(offset) = (value & 0x7F) as u8;
        offset += 1;
    }

    #[cfg(not(target_arch = "aarch64"))]
    {
        while value >= 0x80 {
            *buffer.add(offset) = ((value & 0x7F) | 0x80) as u8;
            offset += 1;
            value >>= 7;
        }
        *buffer.add(offset) = (value & 0x7F) as u8;
        offset += 1;
    }

    offset
}

#[inline(always)]
pub unsafe fn varint_decode_asm(buffer: *const u8, max_len: usize) -> (u64, usize) {
    let mut result: u64 = 0;
    let mut shift = 0;
    let mut offset = 0;

    #[cfg(target_arch = "aarch64")]
    {
        while offset < max_len {
            let byte = *buffer.add(offset);
            result |= ((byte & 0x7F) as u64) << shift;
            offset += 1;
            if (byte & 0x80) == 0 {
                break;
            }
            shift += 7;
        }
    }

    #[cfg(not(target_arch = "aarch64"))]
    {
        while offset < max_len {
            let byte = *buffer.add(offset);
            result |= ((byte & 0x7F) as u64) << shift;
            offset += 1;
            if (byte & 0x80) == 0 {
                break;
            }
            shift += 7;
        }
    }

    (result, offset)
}

#[cfg(target_arch = "aarch64")]
#[inline(always)]
pub unsafe fn encode_protobuf_batch_simd(batch: &ProtobufBatch, output: *mut u8) -> usize {
    let mut offset = 0;

    for i in 0..batch.count.min(16) {
        *output.add(offset) = (1 << 3) | 0;
        offset += 1;

        offset += varint_encode_asm(batch.task_ids[i] as u64, output.add(offset));

        *output.add(offset) = (2 << 3) | 0;
        offset += 1;

        offset += varint_encode_asm(batch.durations[i], output.add(offset));
    }

    offset
}

#[cfg(not(target_arch = "aarch64"))]
#[inline(always)]
pub unsafe fn encode_protobuf_batch_simd(batch: &ProtobufBatch, output: *mut u8) -> usize {
    let mut offset = 0;

    for i in 0..batch.count.min(16) {
        *output.add(offset) = (1 << 3) | 0;
        offset += 1;

        offset += varint_encode_asm(batch.task_ids[i] as u64, output.add(offset));

        *output.add(offset) = (2 << 3) | 0;
        offset += 1;

        offset += varint_encode_asm(batch.durations[i], output.add(offset));
    }

    offset
}

#[cfg(target_arch = "aarch64")]
#[inline(always)]
pub unsafe fn decode_protobuf_batch_simd(
    input: *const u8,
    input_len: usize,
    batch: &mut ProtobufBatch,
) -> bool {
    let mut offset = 0;
    let mut count = 0;

    while offset < input_len && count < 16 {
        if offset >= input_len {
            break;
        }

        let tag = *input.add(offset);
        offset += 1;

        let field_num = tag >> 3;

        match field_num {
            1 => {
                let (value, len) = varint_decode_asm(input.add(offset), input_len - offset);
                batch.task_ids[count] = value as i32;
                offset += len;
            }
            2 => {
                let (value, len) = varint_decode_asm(input.add(offset), input_len - offset);
                batch.durations[count] = value;
                offset += len;
                count += 1;
            }
            _ => break,
        }
    }

    batch.count = count;
    count > 0
}

#[cfg(not(target_arch = "aarch64"))]
#[inline(always)]
pub unsafe fn decode_protobuf_batch_simd(
    input: *const u8,
    input_len: usize,
    batch: &mut ProtobufBatch,
) -> bool {
    let mut offset = 0;
    let mut count = 0;

    while offset < input_len && count < 16 {
        if offset >= input_len {
            break;
        }

        let tag = *input.add(offset);
        offset += 1;

        let field_num = tag >> 3;

        match field_num {
            1 => {
                let (value, len) = varint_decode_asm(input.add(offset), input_len - offset);
                batch.task_ids[count] = value as i32;
                offset += len;
            }
            2 => {
                let (value, len) = varint_decode_asm(input.add(offset), input_len - offset);
                batch.durations[count] = value;
                offset += len;
                count += 1;
            }
            _ => break,
        }
    }

    batch.count = count;
    count > 0
}

#[repr(C)]
pub struct EncodedBatch {
    pub data: *mut u8,
    pub len: usize,
    pub capacity: usize,
}

#[no_mangle]
pub extern "C" fn protobuf_batch_encode(batch: *const ProtobufBatch) -> EncodedBatch {
    unsafe {
        if batch.is_null() {
            return EncodedBatch {
                data: std::ptr::null_mut(),
                len: 0,
                capacity: 0,
            };
        }

        let batch_ref = &*batch;
        let mut buffer = vec![0u8; batch_ref.count * 20];

        let len = encode_protobuf_batch_simd(batch_ref, buffer.as_mut_ptr());

        buffer.truncate(len);

        let data = buffer.as_mut_ptr();
        let capacity = buffer.capacity();
        std::mem::forget(buffer);

        EncodedBatch {
            data,
            len,
            capacity,
        }
    }
}

#[no_mangle]
pub extern "C" fn protobuf_batch_decode(
    data: *const u8,
    len: usize,
    batch: *mut ProtobufBatch,
) -> bool {
    unsafe {
        if data.is_null() || batch.is_null() || len == 0 {
            return false;
        }

        decode_protobuf_batch_simd(data, len, &mut *batch)
    }
}

#[no_mangle]
pub extern "C" fn protobuf_batch_free(encoded: EncodedBatch) {
    if !encoded.data.is_null() && encoded.capacity > 0 {
        unsafe {
            let _ = Vec::from_raw_parts(encoded.data, encoded.len, encoded.capacity);
        }
    }
}

#[no_mangle]
pub extern "C" fn protobuf_batch_create() -> *mut ProtobufBatch {
    Box::into_raw(Box::new(ProtobufBatch::new()))
}

#[no_mangle]
pub extern "C" fn protobuf_batch_destroy(batch: *mut ProtobufBatch) {
    if !batch.is_null() {
        unsafe {
            let _ = Box::from_raw(batch);
        }
    }
}

#[no_mangle]
pub extern "C" fn protobuf_batch_add(
    batch: *mut ProtobufBatch,
    task_id: i32,
    duration: u64,
) -> bool {
    unsafe {
        if batch.is_null() {
            return false;
        }
        (*batch).add(task_id, duration)
    }
}

#[no_mangle]
pub extern "C" fn protobuf_batch_clear(batch: *mut ProtobufBatch) {
    unsafe {
        if !batch.is_null() {
            (*batch).clear();
        }
    }
}

#[no_mangle]
pub extern "C" fn protobuf_batch_is_full(batch: *const ProtobufBatch) -> bool {
    unsafe {
        if batch.is_null() {
            return true;
        }
        (*batch).is_full()
    }
}

#[no_mangle]
pub extern "C" fn protobuf_batch_count(batch: *const ProtobufBatch) -> usize {
    unsafe {
        if batch.is_null() {
            return 0;
        }
        (*batch).count
    }
}

#[repr(C)]
#[derive(Copy, Clone)]
pub struct SimdBenchmarkStats {
    pub total_encoded: u64,
    pub total_decoded: u64,
    pub total_bytes: u64,
    pub encode_cycles: u64,
    pub decode_cycles: u64,
}

static mut SIMD_STATS: SimdBenchmarkStats = SimdBenchmarkStats {
    total_encoded: 0,
    total_decoded: 0,
    total_bytes: 0,
    encode_cycles: 0,
    decode_cycles: 0,
};

#[no_mangle]
pub extern "C" fn simd_protobuf_get_stats() -> SimdBenchmarkStats {
    unsafe { SIMD_STATS }
}

#[no_mangle]
pub extern "C" fn simd_protobuf_reset_stats() {
    unsafe {
        SIMD_STATS = SimdBenchmarkStats {
            total_encoded: 0,
            total_decoded: 0,
            total_bytes: 0,
            encode_cycles: 0,
            decode_cycles: 0,
        };
    }
}
