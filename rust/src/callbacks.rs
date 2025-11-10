use parking_lot::Mutex;
use std::os::raw::c_int;
use std::sync::Arc;

type DartCallback = extern "C" fn(c_int);
type DartCallbackWithData = extern "C" fn(*const u8, usize);

static DART_CALLBACK: Mutex<Option<DartCallback>> = Mutex::new(None);
static DART_CALLBACK_WITH_DATA: Mutex<Option<DartCallbackWithData>> = Mutex::new(None);

#[no_mangle]
pub extern "C" fn register_dart_callback(callback: DartCallback) {
    *DART_CALLBACK.lock() = Some(callback);
}

#[no_mangle]
pub extern "C" fn register_dart_callback_with_data(callback: DartCallbackWithData) {
    *DART_CALLBACK_WITH_DATA.lock() = Some(callback);
}

#[no_mangle]
pub extern "C" fn trigger_callback(value: c_int) {
    if let Some(callback) = *DART_CALLBACK.lock() {
        callback(value);
    }
}

#[no_mangle]
pub extern "C" fn trigger_callback_with_data(data: *const u8, len: usize) {
    if let Some(callback) = *DART_CALLBACK_WITH_DATA.lock() {
        callback(data, len);
    }
}

pub struct CallbackQueue {
    queue: Arc<Mutex<Vec<c_int>>>,
}

#[no_mangle]
pub extern "C" fn create_callback_queue() -> *mut CallbackQueue {
    let queue = CallbackQueue {
        queue: Arc::new(Mutex::new(Vec::new())),
    };
    Box::into_raw(Box::new(queue))
}

#[no_mangle]
pub extern "C" fn enqueue_callback(queue: *mut CallbackQueue, value: c_int) -> bool {
    if queue.is_null() {
        return false;
    }

    unsafe {
        let queue = &*queue;
        queue.queue.lock().push(value);
        true
    }
}

#[no_mangle]
pub extern "C" fn dequeue_callback(queue: *mut CallbackQueue, out_value: *mut c_int) -> bool {
    if queue.is_null() || out_value.is_null() {
        return false;
    }

    unsafe {
        let queue = &*queue;
        if let Some(value) = queue.queue.lock().pop() {
            *out_value = value;
            true
        } else {
            false
        }
    }
}

#[no_mangle]
pub extern "C" fn free_callback_queue(queue: *mut CallbackQueue) {
    if !queue.is_null() {
        unsafe {
            let _ = Box::from_raw(queue);
        }
    }
}

#[no_mangle]
pub extern "C" fn trigger_callback_after_delay(value: c_int, delay_ms: u64) {
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(delay_ms));
        if let Some(callback) = *DART_CALLBACK.lock() {
            callback(value);
        }
    });
}

#[no_mangle]
pub extern "C" fn trigger_multiple_callbacks(start: c_int, count: c_int) {
    if let Some(callback) = *DART_CALLBACK.lock() {
        for i in 0..count {
            callback(start + i);
        }
    }
}
