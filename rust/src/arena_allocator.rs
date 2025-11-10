use std::alloc::{alloc, dealloc, Layout};
use std::cell::UnsafeCell;
use std::marker::PhantomData;
use std::ptr::NonNull;

const ARENA_SIZE: usize = 1024 * 1024;

#[repr(C, align(4096))]
pub struct Arena {
    buffer: UnsafeCell<[u8; ARENA_SIZE]>,
    offset: UnsafeCell<usize>,
    high_water_mark: UnsafeCell<usize>,
}

impl Arena {
    pub const fn new() -> Self {
        Self {
            buffer: UnsafeCell::new([0; ARENA_SIZE]),
            offset: UnsafeCell::new(0),
            high_water_mark: UnsafeCell::new(0),
        }
    }

    #[inline(always)]
    pub unsafe fn alloc<T>(&self, val: T) -> &'static mut T {
        let layout = Layout::new::<T>();
        let aligned_offset = (*self.offset.get()).next_multiple_of(layout.align());

        if aligned_offset + layout.size() > ARENA_SIZE {
            panic!("Arena overflow");
        }

        let ptr = (*self.buffer.get()).as_mut_ptr().add(aligned_offset) as *mut T;
        ptr.write(val);

        *self.offset.get() = aligned_offset + layout.size();

        if *self.offset.get() > *self.high_water_mark.get() {
            *self.high_water_mark.get() = *self.offset.get();
        }

        &mut *ptr
    }

    #[inline(always)]
    pub unsafe fn alloc_slice<T>(&self, count: usize) -> &'static mut [T] {
        let layout = Layout::array::<T>(count).unwrap();
        let aligned_offset = (*self.offset.get()).next_multiple_of(layout.align());

        if aligned_offset + layout.size() > ARENA_SIZE {
            panic!("Arena overflow");
        }

        let ptr = (*self.buffer.get()).as_mut_ptr().add(aligned_offset) as *mut T;

        *self.offset.get() = aligned_offset + layout.size();

        if *self.offset.get() > *self.high_water_mark.get() {
            *self.high_water_mark.get() = *self.offset.get();
        }

        std::slice::from_raw_parts_mut(ptr, count)
    }

    #[inline(always)]
    pub unsafe fn reset(&self) {
        *self.offset.get() = 0;
    }

    #[inline(always)]
    pub fn bytes_used(&self) -> usize {
        unsafe { *self.offset.get() }
    }

    #[inline(always)]
    pub fn bytes_available(&self) -> usize {
        ARENA_SIZE - self.bytes_used()
    }

    #[inline(always)]
    pub fn high_water_mark(&self) -> usize {
        unsafe { *self.high_water_mark.get() }
    }
}

unsafe impl Send for Arena {}
unsafe impl Sync for Arena {}

#[repr(C, align(64))]
pub struct PoolAllocator<T, const N: usize> {
    slots: UnsafeCell<[Option<T>; N]>,
    free_list: UnsafeCell<Vec<usize>>,
    allocated: UnsafeCell<usize>,
    _marker: PhantomData<T>,
}

impl<T: Default + Copy, const N: usize> PoolAllocator<T, N> {
    pub const fn new() -> Self {
        Self {
            slots: UnsafeCell::new([None; N]),
            free_list: UnsafeCell::new(Vec::new()),
            allocated: UnsafeCell::new(0),
            _marker: PhantomData,
        }
    }

    pub fn init(&self) {
        unsafe {
            *self.free_list.get() = (0..N).collect();
        }
    }

    #[inline(always)]
    pub unsafe fn alloc(&self, val: T) -> Option<&'static mut T> {
        let free_list = &mut *self.free_list.get();

        if let Some(idx) = free_list.pop() {
            let slots = &mut *self.slots.get();
            slots[idx] = Some(val);
            *self.allocated.get() += 1;

            if let Some(ref mut slot) = slots[idx] {
                return Some(slot);
            }
        }

        None
    }

    #[inline(always)]
    pub unsafe fn free(&self, ptr: *mut T) {
        let slots = &mut *self.slots.get();
        let base = slots.as_mut_ptr() as usize;
        let offset = (ptr as usize - base) / std::mem::size_of::<Option<T>>();

        if offset < N {
            slots[offset] = None;
            (*self.free_list.get()).push(offset);
            *self.allocated.get() -= 1;
        }
    }

    pub fn allocated(&self) -> usize {
        unsafe { *self.allocated.get() }
    }

    pub fn available(&self) -> usize {
        unsafe { (*self.free_list.get()).len() }
    }
}

unsafe impl<T, const N: usize> Send for PoolAllocator<T, N> {}
unsafe impl<T, const N: usize> Sync for PoolAllocator<T, N> {}

thread_local! {
    static THREAD_ARENA: Arena = Arena::new();
}

#[inline(always)]
pub fn with_thread_arena<F, R>(f: F) -> R
where
    F: FnOnce(&Arena) -> R,
{
    THREAD_ARENA.with(|arena| f(arena))
}

#[repr(C)]
pub struct ArenaStats {
    pub bytes_used: usize,
    pub bytes_available: usize,
    pub high_water_mark: usize,
}

#[no_mangle]
pub extern "C" fn arena_alloc_bytes(size: usize) -> *mut u8 {
    with_thread_arena(|arena| unsafe { arena.alloc_slice::<u8>(size).as_mut_ptr() })
}

#[no_mangle]
pub extern "C" fn arena_reset() {
    with_thread_arena(|arena| unsafe {
        arena.reset();
    });
}

#[no_mangle]
pub extern "C" fn arena_stats() -> ArenaStats {
    with_thread_arena(|arena| ArenaStats {
        bytes_used: arena.bytes_used(),
        bytes_available: arena.bytes_available(),
        high_water_mark: arena.high_water_mark(),
    })
}

#[repr(C)]
pub struct StackAllocator<const SIZE: usize> {
    memory: [u8; SIZE],
    offset: usize,
}

impl<const SIZE: usize> StackAllocator<SIZE> {
    pub const fn new() -> Self {
        Self {
            memory: [0; SIZE],
            offset: 0,
        }
    }

    #[inline(always)]
    pub unsafe fn alloc<T>(&mut self, val: T) -> &'static mut T {
        let layout = Layout::new::<T>();
        let aligned_offset = self.offset.next_multiple_of(layout.align());

        if aligned_offset + layout.size() > SIZE {
            panic!("Stack allocator overflow");
        }

        let ptr = self.memory.as_mut_ptr().add(aligned_offset) as *mut T;
        ptr.write(val);

        self.offset = aligned_offset + layout.size();

        &mut *ptr
    }

    #[inline(always)]
    pub fn reset(&mut self) {
        self.offset = 0;
    }

    #[inline(always)]
    pub fn bytes_used(&self) -> usize {
        self.offset
    }
}

#[repr(C, align(64))]
pub struct BumpAllocator {
    ptr: NonNull<u8>,
    capacity: usize,
    offset: usize,
}

impl BumpAllocator {
    pub fn new(capacity: usize) -> Self {
        unsafe {
            let layout = Layout::from_size_align_unchecked(capacity, 64);
            let ptr = NonNull::new(alloc(layout)).expect("Allocation failed");

            Self {
                ptr,
                capacity,
                offset: 0,
            }
        }
    }

    #[inline(always)]
    pub unsafe fn alloc<T>(&mut self, val: T) -> &'static mut T {
        let layout = Layout::new::<T>();
        let aligned_offset = self.offset.next_multiple_of(layout.align());

        if aligned_offset + layout.size() > self.capacity {
            panic!("Bump allocator overflow");
        }

        let ptr = self.ptr.as_ptr().add(aligned_offset) as *mut T;
        ptr.write(val);

        self.offset = aligned_offset + layout.size();

        &mut *ptr
    }

    #[inline(always)]
    pub fn reset(&mut self) {
        self.offset = 0;
    }

    pub fn bytes_used(&self) -> usize {
        self.offset
    }

    pub fn bytes_available(&self) -> usize {
        self.capacity - self.offset
    }
}

impl Drop for BumpAllocator {
    fn drop(&mut self) {
        unsafe {
            let layout = Layout::from_size_align_unchecked(self.capacity, 64);
            dealloc(self.ptr.as_ptr(), layout);
        }
    }
}

unsafe impl Send for BumpAllocator {}
unsafe impl Sync for BumpAllocator {}
