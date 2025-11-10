use bytes::BytesMut;
use parking_lot::Mutex;
use prost::Message as ProstMessage;
use std::collections::VecDeque;
use std::sync::OnceLock;
use tokio::runtime::Runtime;

static RUNTIME: OnceLock<Runtime> = OnceLock::new();

#[derive(Clone, PartialEq, prost::Message)]
pub struct TaskCompleteProto {
    #[prost(int32, tag = "1")]
    pub task_id: i32,
    #[prost(uint64, tag = "2")]
    pub duration_ms: u64,
}

static PROTO_QUEUE: Mutex<VecDeque<Vec<u8>>> = Mutex::new(VecDeque::new());

pub fn get_runtime() -> &'static Runtime {
    RUNTIME.get_or_init(|| Runtime::new().expect("Failed to create Tokio runtime"))
}

#[no_mangle]
#[inline(never)]
pub extern "C" fn init_async_runtime() {
    let _ = get_runtime();
}

#[no_mangle]
#[inline(never)]
pub extern "C" fn spawn_task_proto(task_id: i32, duration_ms: u64) {
    get_runtime().spawn(async move {
        let start = std::time::Instant::now();
        tokio::time::sleep(tokio::time::Duration::from_millis(duration_ms)).await;
        let elapsed = start.elapsed().as_millis() as u64;

        let msg = TaskCompleteProto {
            task_id,
            duration_ms: elapsed,
        };

        let mut buf = BytesMut::with_capacity(msg.encoded_len());
        msg.encode(&mut buf).unwrap();
        PROTO_QUEUE.lock().push_back(buf.to_vec());
    });
}

#[repr(C)]
pub struct ByteArray {
    pub data: *mut u8,
    pub len: usize,
}

#[no_mangle]
#[inline(never)]
pub extern "C" fn poll_proto_message() -> ByteArray {
    if let Some(bytes) = PROTO_QUEUE.lock().pop_front() {
        let len = bytes.len();
        let data = Box::into_raw(bytes.into_boxed_slice()) as *mut u8;
        ByteArray { data, len }
    } else {
        ByteArray {
            data: std::ptr::null_mut(),
            len: 0,
        }
    }
}

#[no_mangle]
#[inline(never)]
pub extern "C" fn free_proto_bytes(ptr: *mut u8, len: usize) {
    if !ptr.is_null() && len > 0 {
        unsafe {
            let _ = Vec::from_raw_parts(ptr, len, len);
        }
    }
}

#[no_mangle]
#[inline(never)]
pub extern "C" fn get_proto_queue_size() -> usize {
    PROTO_QUEUE.lock().len()
}
