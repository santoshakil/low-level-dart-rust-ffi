use std::ptr::NonNull;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

#[cfg(unix)]
use libc::{close, ftruncate, mmap, munmap, shm_open, shm_unlink};
#[cfg(unix)]
use libc::{MAP_SHARED, O_CREAT, O_RDWR, PROT_READ, PROT_WRITE, S_IRUSR, S_IWUSR};

const SHARED_MEM_SIZE: usize = 1024 * 1024;
const MESSAGE_SIZE: usize = 64;
const SLOT_COUNT: usize = SHARED_MEM_SIZE / MESSAGE_SIZE;

#[repr(C, align(64))]
pub struct MmapHeader {
    pub magic: u64,
    pub version: u64,
    pub head: AtomicUsize,
    pub tail: AtomicUsize,
    pub total_messages: AtomicU64,
    pub dropped_messages: AtomicU64,
    pub slot_count: usize,
    pub message_size: usize,
    _padding: [u8; 16],
}

#[repr(C, align(64))]
#[derive(Copy, Clone)]
pub struct MmapMessage {
    pub timestamp: u64,
    pub task_id: i32,
    pub payload_len: u32,
    pub payload: [u8; 48],
}

#[repr(C, align(4096))]
pub struct MmapSharedRegion {
    header: MmapHeader,
    messages: [MmapMessage; SLOT_COUNT],
}

pub struct MmapSharedMemory {
    ptr: NonNull<MmapSharedRegion>,
    size: usize,
    #[cfg(unix)]
    fd: i32,
    name: String,
}

impl MmapSharedMemory {
    #[cfg(unix)]
    pub fn create(name: &str) -> Result<Self, std::io::Error> {
        unsafe {
            let c_name = std::ffi::CString::new(name).unwrap();

            shm_unlink(c_name.as_ptr());

            let fd = shm_open(
                c_name.as_ptr(),
                O_CREAT | O_RDWR,
                (S_IRUSR | S_IWUSR) as libc::c_uint,
            );

            if fd == -1 {
                return Err(std::io::Error::last_os_error());
            }

            if ftruncate(fd, SHARED_MEM_SIZE as i64) == -1 {
                close(fd);
                return Err(std::io::Error::last_os_error());
            }

            let addr = mmap(
                std::ptr::null_mut(),
                SHARED_MEM_SIZE,
                PROT_READ | PROT_WRITE,
                MAP_SHARED,
                fd,
                0,
            );

            if addr == libc::MAP_FAILED {
                close(fd);
                return Err(std::io::Error::last_os_error());
            }

            let ptr: NonNull<MmapSharedRegion> = NonNull::new(addr as *mut MmapSharedRegion)
                .ok_or_else(|| {
                    std::io::Error::new(std::io::ErrorKind::Other, "mmap returned null")
                })?;

            ptr.as_ptr().write(MmapSharedRegion {
                header: MmapHeader {
                    magic: 0xDEADBEEFCAFEBABE,
                    version: 1,
                    head: AtomicUsize::new(0),
                    tail: AtomicUsize::new(0),
                    total_messages: AtomicU64::new(0),
                    dropped_messages: AtomicU64::new(0),
                    slot_count: SLOT_COUNT,
                    message_size: MESSAGE_SIZE,
                    _padding: [0; 16],
                },
                messages: [MmapMessage {
                    timestamp: 0,
                    task_id: 0,
                    payload_len: 0,
                    payload: [0; 48],
                }; SLOT_COUNT],
            });

            Ok(Self {
                ptr,
                size: SHARED_MEM_SIZE,
                fd,
                name: name.to_string(),
            })
        }
    }

    #[cfg(unix)]
    pub fn open(name: &str) -> Result<Self, std::io::Error> {
        unsafe {
            let c_name = std::ffi::CString::new(name).unwrap();

            let fd = shm_open(c_name.as_ptr(), O_RDWR, 0);

            if fd == -1 {
                return Err(std::io::Error::last_os_error());
            }

            let addr = mmap(
                std::ptr::null_mut(),
                SHARED_MEM_SIZE,
                PROT_READ | PROT_WRITE,
                MAP_SHARED,
                fd,
                0,
            );

            if addr == libc::MAP_FAILED {
                close(fd);
                return Err(std::io::Error::last_os_error());
            }

            let ptr: NonNull<MmapSharedRegion> = NonNull::new(addr as *mut MmapSharedRegion)
                .ok_or_else(|| {
                    std::io::Error::new(std::io::ErrorKind::Other, "mmap returned null")
                })?;

            let header = &(*ptr.as_ptr()).header;
            if header.magic != 0xDEADBEEFCAFEBABE {
                munmap(addr, SHARED_MEM_SIZE);
                close(fd);
                return Err(std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    "Invalid magic number in shared memory",
                ));
            }

            Ok(Self {
                ptr,
                size: SHARED_MEM_SIZE,
                fd,
                name: name.to_string(),
            })
        }
    }

    #[inline(always)]
    pub unsafe fn write_message(&mut self, msg: MmapMessage) -> bool {
        let region = self.ptr.as_mut();
        let tail = region.header.tail.load(Ordering::Relaxed);
        let next_tail = (tail + 1) % SLOT_COUNT;
        let head = region.header.head.load(Ordering::Acquire);

        if next_tail == head {
            region
                .header
                .dropped_messages
                .fetch_add(1, Ordering::Relaxed);
            return false;
        }

        use crate::asm_optimizations::prefetch_write;
        prefetch_write(&region.messages[tail] as *const _ as *mut MmapMessage);

        region.messages[tail] = msg;

        std::sync::atomic::fence(Ordering::Release);
        region.header.tail.store(next_tail, Ordering::Release);
        region.header.total_messages.fetch_add(1, Ordering::Relaxed);

        true
    }

    #[inline(always)]
    pub unsafe fn read_message(&self) -> Option<MmapMessage> {
        let region = self.ptr.as_ref();
        let head = region.header.head.load(Ordering::Relaxed);
        let tail = region.header.tail.load(Ordering::Acquire);

        if head == tail {
            return None;
        }

        use crate::asm_optimizations::prefetch_read;
        prefetch_read(&region.messages[head] as *const MmapMessage);

        let msg = region.messages[head];
        let next_head = (head + 1) % SLOT_COUNT;

        std::sync::atomic::fence(Ordering::Release);
        region.header.head.store(next_head, Ordering::Release);

        Some(msg)
    }

    #[inline(always)]
    pub fn len(&self) -> usize {
        unsafe {
            let region = self.ptr.as_ref();
            let tail = region.header.tail.load(Ordering::Acquire);
            let head = region.header.head.load(Ordering::Acquire);

            if tail >= head {
                tail - head
            } else {
                SLOT_COUNT - head + tail
            }
        }
    }

    #[inline(always)]
    pub fn stats(&self) -> MmapStats {
        unsafe {
            let region = self.ptr.as_ref();
            MmapStats {
                total_messages: region.header.total_messages.load(Ordering::Relaxed),
                dropped_messages: region.header.dropped_messages.load(Ordering::Relaxed),
                current_size: self.len() as u64,
                slot_count: SLOT_COUNT as u64,
            }
        }
    }

    pub fn as_ptr(&self) -> *mut u8 {
        self.ptr.as_ptr() as *mut u8
    }
}

impl Drop for MmapSharedMemory {
    fn drop(&mut self) {
        #[cfg(unix)]
        unsafe {
            munmap(self.ptr.as_ptr() as *mut libc::c_void, self.size);
            close(self.fd);
            let c_name = std::ffi::CString::new(self.name.as_str()).unwrap();
            shm_unlink(c_name.as_ptr());
        }
    }
}

unsafe impl Send for MmapSharedMemory {}
unsafe impl Sync for MmapSharedMemory {}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct MmapStats {
    pub total_messages: u64,
    pub dropped_messages: u64,
    pub current_size: u64,
    pub slot_count: u64,
}

static mut MMAP_INSTANCE: Option<MmapSharedMemory> = None;

#[no_mangle]
pub extern "C" fn mmap_shared_create(name: *const libc::c_char) -> bool {
    unsafe {
        let c_str = std::ffi::CStr::from_ptr(name);
        let name_str = c_str.to_str().unwrap_or("dart_rust_shared");

        match MmapSharedMemory::create(name_str) {
            Ok(mem) => {
                MMAP_INSTANCE = Some(mem);
                true
            }
            Err(_) => false,
        }
    }
}

#[no_mangle]
pub extern "C" fn mmap_shared_open(name: *const libc::c_char) -> bool {
    unsafe {
        let c_str = std::ffi::CStr::from_ptr(name);
        let name_str = c_str.to_str().unwrap_or("dart_rust_shared");

        match MmapSharedMemory::open(name_str) {
            Ok(mem) => {
                MMAP_INSTANCE = Some(mem);
                true
            }
            Err(_) => false,
        }
    }
}

#[no_mangle]
pub extern "C" fn mmap_shared_write(
    timestamp: u64,
    task_id: i32,
    payload: *const u8,
    payload_len: u32,
) -> bool {
    unsafe {
        if let Some(ref mut mmap) = MMAP_INSTANCE {
            let mut msg = MmapMessage {
                timestamp,
                task_id,
                payload_len: payload_len.min(48),
                payload: [0; 48],
            };

            if !payload.is_null() && payload_len > 0 {
                let copy_len = (payload_len as usize).min(48);
                std::ptr::copy_nonoverlapping(payload, msg.payload.as_mut_ptr(), copy_len);
            }

            mmap.write_message(msg)
        } else {
            false
        }
    }
}

#[no_mangle]
pub extern "C" fn mmap_shared_read() -> *mut MmapMessage {
    unsafe {
        if let Some(ref mmap) = MMAP_INSTANCE {
            if let Some(msg) = mmap.read_message() {
                return Box::into_raw(Box::new(msg));
            }
        }
        std::ptr::null_mut()
    }
}

#[no_mangle]
pub extern "C" fn mmap_shared_free(ptr: *mut MmapMessage) {
    if !ptr.is_null() {
        unsafe {
            let _ = Box::from_raw(ptr);
        }
    }
}

#[no_mangle]
pub extern "C" fn mmap_shared_get_ptr() -> *mut u8 {
    unsafe {
        if let Some(ref mmap) = MMAP_INSTANCE {
            mmap.as_ptr()
        } else {
            std::ptr::null_mut()
        }
    }
}

#[no_mangle]
pub extern "C" fn mmap_shared_stats() -> MmapStats {
    unsafe {
        if let Some(ref mmap) = MMAP_INSTANCE {
            mmap.stats()
        } else {
            MmapStats {
                total_messages: 0,
                dropped_messages: 0,
                current_size: 0,
                slot_count: 0,
            }
        }
    }
}
