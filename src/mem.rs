/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Types related to the virtual memory of the emulated application, or the
//! "guest memory".
//!
//! The virtual address space is 32-bit, as is the pointer size.
//!
//! No attempt is made to do endianness conversion for reads and writes to
//! memory, because all supported emulated and host platforms are little-endian.
//!
//! Relevant Apple documentation:
//! * [Memory Usage Performance Guidelines](https://developer.apple.com/library/archive/documentation/Performance/Conceptual/ManagingMemory/ManagingMemory.html)

mod allocator;
mod host;
#[allow(dead_code)]
mod sparse;

pub use allocator::{HeapAllocator, VMAllocError};

use crate::libc::wchar::wchar_t;
use crate::mem::allocator::VMAllocator;
use crate::mem::sparse::SparsePageStore;

/// Equivalent of `usize` for guest memory.
pub type GuestUSize = u32;

/// Equivalent of `isize` for guest memory.
pub type GuestISize = i32;

/// [std::mem::size_of], but returning a [GuestUSize].
pub const fn guest_size_of<T: Sized>() -> GuestUSize {
    assert!(std::mem::size_of::<T>() <= u32::MAX as usize);
    std::mem::size_of::<T>() as u32
}

/// Internal type for representing an untyped virtual address.
type VAddr = GuestUSize;

/// Pointer type for guest memory, or the "guest pointer" type.
///
/// The `MUT` type parameter determines whether this is mutable or not.
/// Don't write it out explicitly, use [ConstPtr], [MutPtr], [ConstVoidPtr] or
/// [MutVoidPtr] instead instead.
///
/// The implemented methods try to mirror the Rust [pointer] type's methods,
/// where possible.
#[repr(transparent)]
pub struct Ptr<T, const MUT: bool>(VAddr, std::marker::PhantomData<T>);

// #[derive(...)] doesn't work for this type because it expects T to have the
// trait we want implemented
impl<T, const MUT: bool> Clone for Ptr<T, MUT> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<T, const MUT: bool> Copy for Ptr<T, MUT> {}
impl<T, const MUT: bool> PartialEq for Ptr<T, MUT> {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0
    }
}
impl<T, const MUT: bool> Eq for Ptr<T, MUT> {}
impl<T, const MUT: bool> std::hash::Hash for Ptr<T, MUT> {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.0.hash(state);
    }
}

/// Constant guest pointer type (like Rust's `*const T`).
pub type ConstPtr<T> = Ptr<T, false>;
/// Mutable guest pointer type (like Rust's `*mut T`).
pub type MutPtr<T> = Ptr<T, true>;
#[allow(dead_code)]
/// Constant guest pointer-to-void type (like C's `const void *`)
pub type ConstVoidPtr = ConstPtr<std::ffi::c_void>;
/// Mutable guest pointer-to-void type (like C's `void *`)
pub type MutVoidPtr = MutPtr<std::ffi::c_void>;

impl<T, const MUT: bool> Ptr<T, MUT> {
    pub const fn null() -> Self {
        Ptr(0, std::marker::PhantomData)
    }

    pub fn to_bits(self) -> VAddr {
        self.0
    }
    pub const fn from_bits(bits: VAddr) -> Self {
        Ptr(bits, std::marker::PhantomData)
    }

    pub fn cast<U>(self) -> Ptr<U, MUT> {
        Ptr::<U, MUT>::from_bits(self.to_bits())
    }

    pub fn cast_void(self) -> Ptr<std::ffi::c_void, MUT> {
        self.cast()
    }

    pub fn is_null(self) -> bool {
        self.to_bits() == 0
    }
}

impl<T> ConstPtr<T> {
    #[allow(dead_code)]
    pub fn cast_mut(self) -> MutPtr<T> {
        Ptr::from_bits(self.to_bits())
    }
}
impl<T> MutPtr<T> {
    pub fn cast_const(self) -> ConstPtr<T> {
        Ptr::from_bits(self.to_bits())
    }
}

impl<T, const MUT: bool> Default for Ptr<T, MUT> {
    fn default() -> Self {
        Self::null()
    }
}

impl<T, const MUT: bool> std::fmt::Debug for Ptr<T, MUT> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.is_null() {
            write!(f, "(null)")
        } else {
            write!(f, "{:#x}", self.to_bits())
        }
    }
}

// C-like pointer arithmetic
impl<T, const MUT: bool> std::ops::Add<GuestUSize> for Ptr<T, MUT> {
    type Output = Self;

    fn add(self, other: GuestUSize) -> Self {
        let size: GuestUSize = guest_size_of::<T>();
        assert_ne!(size, 0);
        Self::from_bits(
            self.to_bits()
                .checked_add(other.checked_mul(size).unwrap())
                .unwrap(),
        )
    }
}
impl<T, const MUT: bool> std::ops::AddAssign<GuestUSize> for Ptr<T, MUT> {
    fn add_assign(&mut self, rhs: GuestUSize) {
        *self = *self + rhs;
    }
}
impl<T, const MUT: bool> std::ops::Sub<GuestUSize> for Ptr<T, MUT> {
    type Output = Self;

    fn sub(self, other: GuestUSize) -> Self {
        let size: GuestUSize = guest_size_of::<T>();
        assert_ne!(size, 0);
        Self::from_bits(
            self.to_bits()
                .checked_sub(other.checked_mul(size).unwrap())
                .unwrap(),
        )
    }
}
impl<T, const MUT: bool> std::ops::SubAssign<GuestUSize> for Ptr<T, MUT> {
    fn sub_assign(&mut self, rhs: GuestUSize) {
        *self = *self - rhs;
    }
}

/// Marker trait for types that can be safely read from guest memory.
///
/// See also [SafeWrite] and [crate::abi].
///
/// # Safety
/// Implementations must decode arbitrary guest bytes without creating an
/// invalid Rust value. The default decoder performs a bitwise copy and is
/// therefore suitable only for types for which every bit pattern is valid
/// (e.g. integers, floats, and guest pointers). Types with restricted bit
/// validity must override the decoder and normalize or reject invalid values.
pub unsafe trait SafeRead: Sized {
    /// Decode bytes copied from guest memory into a valid host value.
    ///
    /// # Safety
    /// `bytes` must point to at least `size_of::<Self>()` initialized bytes.
    /// Implementations must ensure the returned value is valid for `Self`.
    unsafe fn read_from_guest_bytes(bytes: *const u8) -> Self {
        let mut value = std::mem::MaybeUninit::<Self>::uninit();
        unsafe {
            std::ptr::copy_nonoverlapping(
                bytes,
                value.as_mut_ptr().cast::<u8>(),
                std::mem::size_of::<Self>(),
            );
            value.assume_init()
        }
    }
}
// Rust bool only permits the bit patterns 0 and 1. Guest memory is untrusted,
// so normalize every non-zero guest byte instead of constructing an invalid bool.
unsafe impl SafeRead for bool {
    unsafe fn read_from_guest_bytes(bytes: *const u8) -> Self {
        unsafe { bytes.read() != 0 }
    }
}
unsafe impl SafeRead for i8 {}
unsafe impl SafeRead for u8 {}
unsafe impl SafeRead for i16 {}
unsafe impl SafeRead for u16 {}
unsafe impl SafeRead for i32 {}
unsafe impl SafeRead for u32 {}
unsafe impl SafeRead for i64 {}
unsafe impl SafeRead for u64 {}
unsafe impl SafeRead for f32 {}
unsafe impl SafeRead for f64 {}
unsafe impl<T, const MUT: bool> SafeRead for Ptr<T, MUT> {}

/// Marker trait for types whose complete object representation can be
/// copied into guest memory without reading uninitialized padding.
///
/// # Safety
/// Implementations must have no uninitialized padding bytes and must have a
/// representation suitable for the guest ABI. In particular, do not implement
/// this trait for ordinary structs unless every byte, including explicit
/// padding, is initialized before writing.
pub unsafe trait SafeWrite: Sized {}

// These scalar types and guest pointers have fully initialized object
// representations. Keep this list explicit: SafeRead alone does not imply
// that a type has no padding and is therefore safe to copy out byte-for-byte.
unsafe impl SafeWrite for bool {}
unsafe impl SafeWrite for i8 {}
unsafe impl SafeWrite for u8 {}
unsafe impl SafeWrite for i16 {}
unsafe impl SafeWrite for u16 {}
unsafe impl SafeWrite for i32 {}
unsafe impl SafeWrite for u32 {}
unsafe impl SafeWrite for i64 {}
unsafe impl SafeWrite for u64 {}
unsafe impl SafeWrite for f32 {}
unsafe impl SafeWrite for f64 {}
unsafe impl<T, const MUT: bool> SafeWrite for Ptr<T, MUT> {}

type Bytes = [u8; 1 << 32];

/// Readable memory reserved after the guest's 4 GiB. The main thread's stack
/// is at the very top, so host OpenGL ES can read past it, e.g. a stale
/// vertex array pointing at an old stack frame. On a device that memory is
/// mapped and the values go unused, so here it reads as zeros.
const HOST_SLACK_SIZE: usize = 1024 * 1024;

pub const PAGE_SIZE: GuestUSize = 4096;
pub const PAGE_SIZE_ALIGN_MASK: GuestUSize = 0xfff;

/// The type that owns the guest memory and provides accessors for it.
pub struct Mem {
    /// Guest memory backing. The runtime prefers contiguous memory when the
    /// host can reserve it and falls back to sparse pages otherwise.
    backing: MemoryBacking,

    /// The size of the __PAGE_ZERO segment, where pointer accesses are trapped
    /// to prevent null pointer derefrences.
    ///
    /// We don't have full memory protection, but we can check accesses in that
    /// range.
    null_segment_size: VAddr,

    heap_allocator: Option<HeapAllocator>,
    vm_allocator: VMAllocator,

    /// The flag to control if memory is zeroed out on free (`true`, default)
    /// or on alloc (`false`).
    ///
    /// A few games set this to `false` via a game-specific hack. See
    /// [crate::Environment] for more info.
    pub(super) zero_memory_on_free: bool,
}

enum MemoryBacking {
    /// Fast contiguous mapping for hosts that can reserve the full guest range.
    Contiguous(*mut Bytes),
    /// Lazily allocated 4 KiB guest pages. No contiguous 4 GiB mapping.
    Sparse(SparsePageStore),
}

impl Drop for Mem {
    fn drop(&mut self) {
        if let MemoryBacking::Contiguous(bytes) = &self.backing {
            unsafe {
                crate::mem::host::free_memory(
                    (*bytes).cast(),
                    std::mem::size_of::<Bytes>() + HOST_SLACK_SIZE,
                )
                .unwrap();
            }
        }
    }
}

impl Mem {
    /// [According to Apple](https://developer.apple.com/library/archive/documentation/Cocoa/Conceptual/Multithreading/CreatingThreads/CreatingThreads.html)
    /// among others, the iPhone OS main thread stack size is 1MiB.
    pub const MAIN_THREAD_STACK_SIZE: GuestUSize = 1024 * 1024;

    /// Address of the lowest byte (not the base) of the main thread's stack.
    ///
    /// We are arbitrarily putting the stack at the top of the virtual address
    /// space (see also: stack.rs), I have no idea if this matches iPhone OS.
    pub const MAIN_THREAD_STACK_LOW_END: VAddr = 0u32.wrapping_sub(Self::MAIN_THREAD_STACK_SIZE);

    /// iPhone OS secondary thread stack size.
    pub const SECONDARY_THREAD_DEFAULT_STACK_SIZE: GuestUSize = 512 * 1024;

    /// Create a fresh instance of guest memory.
    ///
    /// The guest always sees the complete 32-bit address space. Prefer a
    /// contiguous fast path when the host can reserve it; otherwise fall back
    /// to lazily allocated pages without requiring a 4 GiB host mapping.
    pub fn new() -> Mem {
        let size = std::mem::size_of::<Bytes>() + HOST_SLACK_SIZE;
        let ptr = match unsafe { crate::mem::host::allocate_memory(size) } {
            Ok(ptr) if ptr as usize & PAGE_SIZE_ALIGN_MASK as usize == 0 => ptr,
            Ok(ptr) => {
                // Do not leak a mapping if a host allocator ever returns an
                // address that cannot preserve guest-page alignment.
                let _ = unsafe { crate::mem::host::free_memory(ptr, size) };
                log!("Host memory mapping was not guest-page aligned; using sparse guest memory");
                return Self::new_sparse();
            }
            Err(error) => {
                log!("Could not reserve contiguous guest memory; using sparse guest memory: {error}");
                return Self::new_sparse();
            }
        };

        let vm_allocator = VMAllocator::new(0, Self::MAIN_THREAD_STACK_LOW_END);

        Mem {
            backing: MemoryBacking::Contiguous(ptr as *mut Bytes),
            null_segment_size: 0,
            vm_allocator,
            heap_allocator: None,
            zero_memory_on_free: true,
        }
    }

    /// Construct sparse-backed guest memory directly. The runtime uses this
    /// backend automatically when a full contiguous mapping is unavailable.
    fn new_sparse() -> Mem {
        Mem {
            backing: MemoryBacking::Sparse(SparsePageStore::new()),
            null_segment_size: 0,
            vm_allocator: VMAllocator::new(0, Self::MAIN_THREAD_STACK_LOW_END),
            heap_allocator: None,
            zero_memory_on_free: true,
        }
    }

    pub fn create_heap(&mut self, size: GuestUSize) -> HeapAllocator {
        HeapAllocator::new(&mut self.vm_allocator, size)
    }

    pub fn destroy_heap(&mut self, heap: HeapAllocator) {
        for chunk in heap.into_vm_chunks() {
            self.vm_free(Ptr::from_bits(chunk.base), chunk.size.get());
        }
    }

    /// Sets up the null segment of the given size. There's no reason to call
    /// this outside of binary loading, and it won't be respected even if you
    /// do. The size must not have been set already, and must be page aligned.
    pub fn set_null_segment_size(&mut self, new_null_segment_size: VAddr) {
        // TODO?: Maybe this should be replaced with a per-page rwx/callback
        //        setting? Currently we don't properly follow segment
        //        protections, which means that applications can write into
        //        segments they shouldn't be able to. Adding that would fix
        //        this, along with removing this special case.
        assert!(self.null_segment_size == 0);
        assert!(new_null_segment_size.is_multiple_of(PAGE_SIZE));
        self.vm_allocator
            .allocate(Some(0), new_null_segment_size)
            .unwrap();
        self.null_segment_size = new_null_segment_size;
    }

    pub fn null_segment_size(&self) -> VAddr {
        self.null_segment_size
    }

    fn bytes(&self) -> &Bytes {
        match &self.backing {
            MemoryBacking::Contiguous(bytes) => unsafe { &**bytes },
            MemoryBacking::Sparse(_) => {
                panic!("Contiguous guest slice requested from sparse guest memory")
            }
        }
    }
    fn bytes_mut(&mut self) -> &mut Bytes {
        match &mut self.backing {
            MemoryBacking::Contiguous(bytes) => unsafe { &mut **bytes },
            MemoryBacking::Sparse(_) => {
                panic!("Contiguous mutable guest slice requested from sparse guest memory")
            }
        }
    }

    // the performance characteristics of this hasn't been profiled, but it
    // seems like a good idea to help the compiler optimise for the fast path
    #[cold]
    fn null_check_fail(at: VAddr, size: GuestUSize) {
        panic!("Attempted null-page access at {at:#x} ({size:#x} bytes)")
    }

    /// Copy bytes from guest memory into a host-owned buffer.
    ///
    /// This API deliberately does not expose a borrowed guest-memory slice,
    /// so it works with both contiguous and non-contiguous guest pages.
    pub fn copy_from_guest<const MUT: bool>(&self, addr: Ptr<std::ffi::c_void, MUT>, dest: &mut [u8]) -> Option<()> {
        if addr.to_bits() < self.null_segment_size {
            return None;
        }
        match &self.backing {
            MemoryBacking::Contiguous(bytes) => {
                let start = addr.to_bits() as usize;
                let end = start.checked_add(dest.len())?;
                let source = unsafe { &**bytes }.get(start..end)?;
                dest.copy_from_slice(source);
                Some(())
            }
            MemoryBacking::Sparse(store) => store.copy_from_guest(addr.to_bits(), dest),
        }
    }

    /// Copy bytes from a host buffer into guest memory.
    ///
    /// The operation returns `None` for null-page or out-of-range accesses.
    /// It does not expose a host pointer to the guest backing store.
    pub fn copy_to_guest(&mut self, addr: MutVoidPtr, source: &[u8]) -> Option<()> {
        if addr.to_bits() < self.null_segment_size {
            return None;
        }
        match &mut self.backing {
            MemoryBacking::Contiguous(bytes) => {
                let start = addr.to_bits() as usize;
                let end = start.checked_add(source.len())?;
                let dest = unsafe { &mut **bytes }.get_mut(start..end)?;
                dest.copy_from_slice(source);
                Some(())
            }
            MemoryBacking::Sparse(store) => store.copy_to_guest(addr.to_bits(), source),
        }
    }

    /// Fill a guest-memory range without exposing a borrowed guest slice.
    pub fn fill_guest(&mut self, addr: MutVoidPtr, count: GuestUSize, value: u8) -> Option<()> {
        if addr.to_bits() < self.null_segment_size {
            return None;
        }
        match &mut self.backing {
            MemoryBacking::Contiguous(bytes) => {
                let start = addr.to_bits() as usize;
                let end = start.checked_add(count as usize)?;
                unsafe { &mut **bytes }.get_mut(start..end)?.fill(value);
                Some(())
            }
            MemoryBacking::Sparse(store) => store.fill_guest(addr.to_bits(), count, value),
        }
    }

    /// Special version of [Self::bytes_at] that returns [None] rather than
    /// panicking on failure. Only for use by [crate::gdb::GdbServer].
    pub fn get_bytes_fallible(&self, addr: ConstVoidPtr, count: GuestUSize) -> Option<&[u8]> {
        if addr.to_bits() < self.null_segment_size {
            return None;
        }
        match &self.backing {
            MemoryBacking::Contiguous(bytes) => unsafe { &**bytes }
                .get(addr.to_bits() as usize..)?
                .get(..count as usize),
            MemoryBacking::Sparse(_) => None,
        }
    }
    /// Special version of [Self::bytes_at_mut] that returns [None] rather than
    /// panicking on failure. Only for use by [crate::gdb::GdbServer].
    pub fn get_bytes_fallible_mut(
        &mut self,
        addr: ConstVoidPtr,
        count: GuestUSize,
    ) -> Option<&mut [u8]> {
        if addr.to_bits() < self.null_segment_size {
            return None;
        }
        match &mut self.backing {
            MemoryBacking::Contiguous(bytes) => unsafe { &mut **bytes }
                .get_mut(addr.to_bits() as usize..)?
                .get_mut(..count as usize),
            MemoryBacking::Sparse(_) => None,
        }
    }

    /// Get a slice for reading `count` bytes. This is the basic primitive for
    /// safe read-only memory access.
    ///
    /// This will panic when `ptr` is within the null page, even if `count` is
    /// 0. This may be inconvenient in some cases, but it makes the behavior
    /// when deriving a pointer from the slice consistent (though you should use
    /// [Self::ptr_at] for that).
    pub fn bytes_at<const MUT: bool>(&self, ptr: Ptr<u8, MUT>, count: GuestUSize) -> &[u8] {
        if ptr.to_bits() < self.null_segment_size {
            Self::null_check_fail(ptr.to_bits(), count)
        }
        &self.bytes()[ptr.to_bits() as usize..][..count as usize]
    }
    /// Get a slice for reading `count` bytes without a null-page check.
    ///
    /// This **doesn't** panic at access within the null page.
    ///
    /// You shall have a good reason to use it instead of [Self::bytes_at]
    pub fn unchecked_bytes_at<const MUT: bool>(
        &self,
        ptr: Ptr<u8, MUT>,
        count: GuestUSize,
    ) -> &[u8] {
        &self.bytes()[ptr.to_bits() as usize..][..count as usize]
    }
    /// Get a slice for reading or writing `count` bytes. This is the basic
    /// primitive for safe read-write memory access.
    ///
    /// This will panic when `ptr` is within the null page, even if `count` is
    /// 0. This may be inconvenient in some cases, but it makes the behavior
    /// when deriving a pointer from the slice consistent (though you should use
    /// [Self::ptr_at_mut] for that).
    pub fn bytes_at_mut(&mut self, ptr: MutPtr<u8>, count: GuestUSize) -> &mut [u8] {
        if ptr.to_bits() < self.null_segment_size {
            Self::null_check_fail(ptr.to_bits(), count)
        }
        &mut self.bytes_mut()[ptr.to_bits() as usize..][..count as usize]
    }

    /// Get a pointer for reading an array of `count` elements of type `T`.
    /// Only use this for interfacing with unsafe C-like APIs and only with
    /// contiguous backing. Sparse-backed callers must stage data with
    /// `copy_from_guest` instead.
    ///
    /// The `count` argument is purely for bounds-checking and does not affect
    /// the result.
    ///
    /// No guarantee is made about the alignment of the resulting pointer!
    /// Pointers that are well-aligned for the guest are not necessarily
    /// well-aligned for the host. Rust strictly requires pointers to be
    /// well-aligned when dereferencing them, or when constructing references or
    /// slices from them, so **be very careful**.
    pub fn ptr_at<T, const MUT: bool>(&self, ptr: Ptr<T, MUT>, count: GuestUSize) -> *const T
    where
        T: SafeRead,
    {
        let size = count.checked_mul(guest_size_of::<T>()).unwrap();
        self.bytes_at(ptr.cast(), size).as_ptr().cast()
    }
    /// A variation of [Self::ptr_at] without a null-page check.
    ///
    /// This **doesn't** panic at access within the null page.
    ///
    /// You shall have a good reason to use it instead of [Self::ptr_at]
    pub fn unchecked_ptr_at<T, const MUT: bool>(
        &self,
        ptr: Ptr<T, MUT>,
        count: GuestUSize,
    ) -> *const T
    where
        T: SafeRead,
    {
        let size = count.checked_mul(guest_size_of::<T>()).unwrap();
        self.unchecked_bytes_at(ptr.cast(), size).as_ptr().cast()
    }
    /// Get a pointer for reading or writing to an array of `count` elements of
    /// type `T`. Only use this for interfacing with unsafe C-like APIs.
    ///
    /// The `count` argument is purely for bounds-checking and does not affect
    /// the result.
    ///
    /// No guarantee is made about the alignment of the resulting pointer!
    /// Pointers that are well-aligned for the guest are not necessarily
    /// well-aligned for the host. Rust strictly requires pointers to be
    /// well-aligned when dereferencing them, or when constructing references or
    /// slices from them, so **be very careful**.
    pub fn ptr_at_mut<T>(&mut self, ptr: MutPtr<T>, count: GuestUSize) -> *mut T
    where
        T: SafeRead + SafeWrite,
    {
        let size = count.checked_mul(guest_size_of::<T>()).unwrap();
        self.bytes_at_mut(ptr.cast(), size).as_mut_ptr().cast()
    }

    /// Check whether a complete byte range fits the 32-bit guest address
    /// space and does not overlap the protected null segment. This validates
    /// address arithmetic and the backing-store boundary; it is not a page
    /// protection or allocation-map check.
    pub fn is_valid_guest_range<const MUT: bool>(&self, addr: Ptr<std::ffi::c_void, MUT>, size: GuestUSize) -> bool {
        let start = addr.to_bits();
        if start < self.null_segment_size {
            return false;
        }
        u64::from(start) + u64::from(size) <= (1u64 << 32)
    }

    /// Fallible typed read for guest-controlled pointers. Returns None instead
    /// of panicking when the complete range is invalid.
    pub fn try_read<T, const MUT: bool>(&self, ptr: Ptr<T, MUT>) -> Option<T>
    where
        T: SafeRead,
    {
        let size = guest_size_of::<T>() as usize;
        let mut value = std::mem::MaybeUninit::<T>::uninit();
        let output =
            unsafe { std::slice::from_raw_parts_mut(value.as_mut_ptr().cast::<u8>(), size) };
        self.copy_from_guest(ConstVoidPtr::from_bits(ptr.to_bits()), output)?;
        Some(unsafe { T::read_from_guest_bytes(output.as_ptr()) })
    }

    /// Read a value for memory. This is the preferred way to read memory in
    /// most cases.
    pub fn read<T, const MUT: bool>(&self, ptr: Ptr<T, MUT>) -> T
    where
        T: SafeRead,
    {
        self.try_read(ptr).unwrap_or_else(|| {
            panic!(
                "Invalid guest read at {:#x} ({:#x} bytes)",
                ptr.to_bits(),
                guest_size_of::<T>()
            )
        })
    }

    /// Fallible typed write for guest-controlled pointers. The complete range
    /// is checked before any guest bytes are changed.
    pub fn try_write<T>(&mut self, ptr: MutPtr<T>, value: T) -> Option<()>
    where
        T: SafeWrite,
    {
        let size = guest_size_of::<T>();
        if size == 0 {
            return None;
        }
        let input = unsafe {
            std::slice::from_raw_parts((&value as *const T).cast::<u8>(), size as usize)
        };
        self.copy_to_guest(ptr.cast_void(), input)
    }

    /// Write a value to memory. This is the preferred way to write memory in
    /// most cases.
    pub fn write<T>(&mut self, ptr: MutPtr<T>, value: T)
    where
        T: SafeWrite,
    {
        self.try_write(ptr, value).unwrap_or_else(|| {
            panic!(
                "Invalid guest write at {:#x} ({:#x} bytes)",
                ptr.to_bits(),
                guest_size_of::<T>()
            )
        });
    }
    /// C-style `memmove`.
    pub fn memmove(&mut self, dest: MutVoidPtr, src: ConstVoidPtr, size: GuestUSize) {
        if size == 0 {
            return;
        }

        // Validate the complete ranges before touching memory. Besides
        // rejecting address-space wraparound, this preserves the null-page
        // guard when the sparse backend performs the operation internally.
        assert!(
            self.is_valid_guest_range(src, size),
            "Invalid guest memmove source at {:#x} ({size:#x} bytes)",
            src.to_bits()
        );
        assert!(
            self.is_valid_guest_range(dest, size),
            "Invalid guest memmove destination at {:#x} ({size:#x} bytes)",
            dest.to_bits()
        );

        // SparsePageStore has a two-phase implementation: it stages the
        // source and allocates every required destination page before the
        // first write. Do not route it through per-chunk copy_to_guest calls,
        // which could fail after partially modifying the destination.
        if let MemoryBacking::Sparse(store) = &mut self.backing {
            store
                .memmove(dest.to_bits(), src.to_bits(), size)
                .unwrap_or_else(|| {
                    panic!(
                        "Could not complete sparse guest memmove: {:#x} <- {:#x} ({size:#x} bytes)",
                        dest.to_bits(),
                        src.to_bits()
                    )
                });
            return;
        }

        // The contiguous backend can use bounded staging while retaining
        // memmove's overlap semantics.
        const CHUNK_SIZE: usize = PAGE_SIZE as usize;
        let src_start = src.to_bits() as usize;
        let dest_start = dest.to_bits() as usize;
        let size = size as usize;
        let src_end = src_start + size;
        let backwards = dest_start > src_start && dest_start < src_end;

        let mut staged = Vec::new();
        staged
            .try_reserve_exact(CHUNK_SIZE)
            .expect("Could not allocate temporary storage for guest memmove");
        staged.resize(CHUNK_SIZE, 0);

        if backwards {
            let mut remaining = size;
            while remaining != 0 {
                let count = remaining.min(CHUNK_SIZE);
                let offset = remaining - count;
                self.copy_from_guest(
                    ConstVoidPtr::from_bits((src_start + offset) as u32),
                    &mut staged[..count],
                )
                .unwrap_or_else(|| {
                    panic!("Invalid guest memmove source at {:#x}", src_start + offset)
                });
                self.copy_to_guest(
                    MutVoidPtr::from_bits((dest_start + offset) as u32),
                    &staged[..count],
                )
                .unwrap_or_else(|| {
                    panic!(
                        "Invalid guest memmove destination at {:#x}",
                        dest_start + offset
                    )
                });
                remaining = offset;
            }
        } else {
            let mut offset = 0usize;
            while offset < size {
                let count = (size - offset).min(CHUNK_SIZE);
                self.copy_from_guest(
                    ConstVoidPtr::from_bits((src_start + offset) as u32),
                    &mut staged[..count],
                )
                .unwrap_or_else(|| {
                    panic!("Invalid guest memmove source at {:#x}", src_start + offset)
                });
                self.copy_to_guest(
                    MutVoidPtr::from_bits((dest_start + offset) as u32),
                    &staged[..count],
                )
                .unwrap_or_else(|| {
                    panic!(
                        "Invalid guest memmove destination at {:#x}",
                        dest_start + offset
                    )
                });
                offset += count;
            }
        }
    }

    /// Allocate `size` bytes in the default heap.
    pub fn alloc(&mut self, size: GuestUSize) -> MutVoidPtr {
        self.alloc_in_heap(None, size)
    }

    /// Allocate `size` bytes in `heap`.
    pub fn alloc_in_heap(
        &mut self,
        heap: Option<&mut HeapAllocator>,
        size: GuestUSize,
    ) -> MutVoidPtr {
        let (vm, heap) = self.allocators_mut(heap);
        let Some(alloc) = heap.alloc(vm, size) else {
            log!("Allocation failed: could not allocate {size:#x} guest bytes.");
            return MutVoidPtr::null();
        };
        let ptr = Ptr::from_bits(alloc.base);

        if !self.zero_memory_on_free && alloc.size.get() <= HeapAllocator::HEAP_ALLOCATION_THRESHOLD
        {
            self.fill_guest(ptr.cast(), size, 0).unwrap();
        }
        log_dbg!("Allocated {:?} ({:#x} bytes)", ptr, size);
        ptr
    }

    /// Allocate `size` bytes using the virtual memory allocator.
    /// All allocations are page aligned, page sized and zeroed.
    pub fn vm_alloc(
        &mut self,
        address: Option<VAddr>,
        size: GuestUSize,
    ) -> Result<MutVoidPtr, VMAllocError> {
        let allocation = self.vm_allocator.allocate(address, size)?;

        let ptr = Ptr::from_bits(allocation.base);

        // VM allocations are always 0 initialized.
        // TODO: Can this be done with vm_advise/equivalents
        self.fill_guest(ptr.cast(), allocation.size.get(), 0).unwrap();

        Ok(ptr)
    }

    /// Allocate `size` bytes initialized to 0.
    pub fn calloc(&mut self, size: GuestUSize) -> MutVoidPtr {
        let ptr = self.alloc(size);
        if ptr.is_null() {
            return ptr;
        }
        self.fill_guest(ptr.cast(), size, 0).unwrap();
        ptr
    }

    pub fn valloc(&mut self, size: GuestUSize) -> MutVoidPtr {
        let (vm, heap) = self.allocators_mut(None);
        let Some(alloc) = heap.valloc(vm, size) else {
            log!("Vallocation failed: could not allocate {size:#x} guest bytes.");
            return MutVoidPtr::null();
        };
        assert!(alloc.base.is_multiple_of(PAGE_SIZE));
        let alloc_size = alloc.size.get();
        assert!(alloc_size.is_multiple_of(PAGE_SIZE));
        let ptr = Ptr::from_bits(alloc.base);
        self.fill_guest(ptr.cast(), alloc_size, 0).unwrap();
        log_dbg!(
            "Vallocated {:?} ({:#x} bytes requested, {:#x} bytes allocated)",
            ptr,
            size,
            alloc_size
        );
        ptr
    }

    /// Get size of allocation at `ptr` in the default heap.
    pub fn malloc_size(&mut self, ptr: ConstVoidPtr) -> GuestUSize {
        self.malloc_size_in_heap(None, ptr)
    }

    /// Get size of allocation at `ptr` in `heap`.
    pub fn malloc_size_in_heap(
        &mut self,
        heap: Option<&mut HeapAllocator>,
        ptr: ConstVoidPtr,
    ) -> GuestUSize {
        let (_, heap) = self.allocators_mut(heap);
        heap.find_allocated_size(ptr.to_bits())
    }

    /// Resize allocation at `old_ptr` to `size` bytes in the default heap.
    pub fn realloc(&mut self, old_ptr: MutVoidPtr, size: GuestUSize) -> MutVoidPtr {
        self.realloc_in_heap(None, old_ptr, size)
    }

    /// Resize allocation at `old_ptr` to `size` bytes in `heap`.
    pub fn realloc_in_heap(
        &mut self,
        mut heap: Option<&mut HeapAllocator>,
        old_ptr: MutVoidPtr,
        size: GuestUSize,
    ) -> MutVoidPtr {
        if old_ptr.is_null() {
            return self.alloc_in_heap(heap, size);
        }
        // TODO: for a moment we always assume that we do not have enough size
        //       to realloc inplace
        let old_size = self.malloc_size_in_heap(heap.as_deref_mut(), old_ptr.cast_const());
        if old_size >= size {
            return old_ptr;
        }
        let new_ptr = self.alloc_in_heap(heap.as_deref_mut(), size);
        if new_ptr.is_null() {
            return MutVoidPtr::null();
        }
        self.memmove(new_ptr, old_ptr.cast_const(), old_size);
        self.free_in_heap(heap, old_ptr);
        new_ptr
    }

    /// Free allocations made with non vm prefixed `alloc` methods on
    /// this type in the default heap.
    pub fn free(&mut self, ptr: MutVoidPtr) {
        self.free_in_heap(None, ptr);
    }

    /// Free an allocation made with one of the `alloc` methods in `heap`.
    pub fn free_in_heap(&mut self, heap: Option<&mut HeapAllocator>, ptr: MutVoidPtr) {
        let (vm, heap) = self.allocators_mut(heap);
        let size = heap.free(vm, ptr.to_bits());

        if size > HeapAllocator::HEAP_ALLOCATION_THRESHOLD {
            // VM allocations are always 0 initialized.
            // TODO: Can this be done with vm_advise/equivalents
            self.fill_guest(ptr.cast(), size, 0).unwrap();
        } else if self.zero_memory_on_free {
            self.fill_guest(ptr.cast(), size, 0).unwrap();
        }

        log_dbg!("Freed {:?} ({:#x} bytes)", ptr, size);
    }

    /// Free an allocation made with `vm_alloc` or `reserve`. All allocations
    /// within the provided range are freed.
    pub fn vm_free(&mut self, ptr: MutVoidPtr, size: GuestUSize) {
        let freed = self.vm_allocator.deallocate(ptr.to_bits(), size);
        // VM allocations are always 0 initialized.
        // TODO: Can this be done with vm_advise/equivalents
        self.fill_guest(MutVoidPtr::from_bits(freed.base), freed.size.get(), 0)
            .unwrap();
    }

    /// Allocate memory large enough for a value of type `T` and write the value
    /// to it. Equivalent to [Self::alloc] + [Self::write].
    pub fn alloc_and_write<T>(&mut self, value: T) -> MutPtr<T>
    where
        T: SafeWrite,
    {
        let ptr = self.alloc(guest_size_of::<T>()).cast();
        if ptr.is_null() {
            return ptr;
        }
        if self.try_write(ptr, value).is_none() {
            self.free(ptr.cast());
            return MutPtr::null();
        }
        ptr
    }

    /// Allocate and write a C string. This method will add a null terminator,
    /// so it is optimal if the input slice does not already contain one.
    ///
    /// Returns a null pointer if the length cannot be represented in the guest
    /// address space, allocation fails, or the guest range cannot be written.
    pub fn alloc_and_write_cstr(&mut self, str_bytes: &[u8]) -> MutPtr<u8> {
        let Ok(len) = GuestUSize::try_from(str_bytes.len()) else {
            return MutPtr::null();
        };
        let Some(allocation_size) = len.checked_add(1) else {
            return MutPtr::null();
        };
        let ptr = self.alloc(allocation_size).cast();
        if ptr.is_null() {
            return ptr;
        }
        if self.copy_to_guest(ptr.cast_void(), str_bytes).is_none() {
            self.free(ptr.cast());
            return MutPtr::null();
        }
        if self.try_write(ptr + len, b'\0').is_none() {
            self.free(ptr.cast());
            return MutPtr::null();
        }
        ptr
    }

    /// Copy a null-terminated guest C string into host-owned storage.
    ///
    /// Reads in bounded chunks so strings may cross guest-page boundaries
    /// without requiring a contiguous host mapping.
    pub fn cstr_at_owned<const MUT: bool>(&self, ptr: Ptr<u8, MUT>) -> Vec<u8> {
        const CHUNK_SIZE: usize = 256;
        let mut result = Vec::new();
        let mut cursor = ptr.to_bits();
        let mut chunk = [0u8; CHUNK_SIZE];

        loop {
            let remaining = (u32::MAX as u64 + 1 - u64::from(cursor)) as usize;
            assert!(remaining != 0, "Unterminated C string reaches end of guest address space");
            let count = remaining.min(CHUNK_SIZE);
            self.copy_from_guest(ConstVoidPtr::from_bits(cursor), &mut chunk[..count])
                .unwrap_or_else(|| Self::null_check_fail(cursor, count as GuestUSize));

            if let Some(end) = chunk[..count].iter().position(|byte| *byte == 0) {
                result.try_reserve(end).expect("C string allocation failed");
                result.extend_from_slice(&chunk[..end]);
                return result;
            }

            result.try_reserve(count).expect("C string allocation failed");
            result.extend_from_slice(&chunk[..count]);
            cursor = cursor.checked_add(count as GuestUSize).unwrap_or_else(|| {
                panic!("Unterminated C string reaches end of guest address space")
            });
        }
    }

    /// Fallibly copy a null-terminated guest C string into host-owned storage.
    /// Returns None for an invalid guest range, an unterminated address-space tail,
    /// or host allocation failure.
    pub fn try_cstr_at_owned<const MUT: bool>(&self, ptr: Ptr<u8, MUT>) -> Option<Vec<u8>> {
        const CHUNK_SIZE: usize = 256;
        if ptr.is_null() {
            return None;
        }
        let mut result = Vec::new();
        let mut cursor = ptr.to_bits();
        let mut chunk = [0u8; CHUNK_SIZE];

        loop {
            let remaining = (u32::MAX as u64 + 1 - u64::from(cursor)) as usize;
            if remaining == 0 {
                return None;
            }
            let count = remaining.min(CHUNK_SIZE);
            self.copy_from_guest(crate::mem::ConstVoidPtr::from_bits(cursor), &mut chunk[..count])?;
            if let Some(end) = chunk[..count].iter().position(|byte| *byte == 0) {
                result.try_reserve(end).ok()?;
                result.extend_from_slice(&chunk[..end]);
                return Some(result);
            }
            result.try_reserve(count).ok()?;
            result.extend_from_slice(&chunk[..count]);
            cursor = cursor.checked_add(count as GuestUSize)?;
        }
    }

    /// Fallibly copy and decode a null-terminated guest C string as UTF-8.
    pub fn try_cstr_at_utf8_owned<const MUT: bool>(
        &self,
        ptr: Ptr<u8, MUT>,
    ) -> Option<String> {
        String::from_utf8(self.try_cstr_at_owned(ptr)?).ok()
    }

    /// Decode an owned guest C string as UTF-8, retaining invalid bytes on
    /// failure just like the borrowed UTF-8 accessor.
    pub fn cstr_at_utf8_owned<const MUT: bool>(
        &self,
        ptr: Ptr<u8, MUT>,
    ) -> Result<String, Vec<u8>> {
        String::from_utf8(self.cstr_at_owned(ptr)).map_err(|error| error.into_bytes())
    }

    /// Get a C string (null-terminated) as a slice. The null terminator is not
    /// included in the slice.
    pub fn cstr_at<const MUT: bool>(&self, ptr: Ptr<u8, MUT>) -> &[u8] {
        let mut len = 0;
        while self.read(ptr + len) != b'\0' {
            len += 1;
        }
        self.bytes_at(ptr, len)
    }

    /// Get a C string (null-terminated) as a string slice, if it is valid
    /// UTF-8, otherwise returning a byte slice. The null terminator is not
    /// included in the slice.
    pub fn cstr_at_utf8<const MUT: bool>(&self, ptr: Ptr<u8, MUT>) -> Result<&str, &[u8]> {
        let bytes = self.cstr_at(ptr);
        std::str::from_utf8(bytes).map_err(|_| bytes)
    }

    /// Copy a null-terminated UTF-32 guest string into a host-owned String.
    pub fn wcstr_at_owned<const MUT: bool>(&self, ptr: Ptr<wchar_t, MUT>) -> String {
        const CHUNK_UNITS: usize = 64;
        let mut result = String::new();
        let mut cursor = ptr.to_bits();
        let mut chunk = [0u8; CHUNK_UNITS * 4];

        loop {
            let remaining_bytes = (u32::MAX as u64 + 1 - u64::from(cursor)) as usize;
            assert!(remaining_bytes >= 4, "Unterminated wide string reaches end of guest address space");
            let count = (remaining_bytes / 4).min(CHUNK_UNITS);
            let byte_count = count * 4;
            self.copy_from_guest(ConstVoidPtr::from_bits(cursor), &mut chunk[..byte_count])
                .unwrap_or_else(|| Self::null_check_fail(cursor, byte_count as GuestUSize));

            let mut terminated = false;
            for bytes in chunk[..byte_count].chunks_exact(4) {
                let codepoint = u32::from_le_bytes(bytes.try_into().unwrap());
                if codepoint == 0 {
                    terminated = true;
                    break;
                }
                result.push(char::from_u32(codepoint).expect("Invalid UTF-32 guest string"));
            }
            if terminated {
                return result;
            }
            cursor = cursor.checked_add(byte_count as GuestUSize).unwrap_or_else(|| {
                panic!("Unterminated wide string reaches end of guest address space")
            });
        }
    }

    pub fn wcstr_at<const MUT: bool>(&self, ptr: Ptr<wchar_t, MUT>) -> String {
        self.wcstr_at_owned(ptr)
    }

    /// Permanently mark a region of address space as being unusable to the
    /// memory allocator.
    pub fn reserve(&mut self, base: VAddr, size: GuestUSize) {
        self.vm_allocator.allocate(Some(base), size).unwrap();
    }

    /// Returns a mutable references to the vm allocator and either the
    /// provided heap or the default heap if no heap is provided.
    fn allocators_mut<'a>(
        &'a mut self,
        heap: Option<&'a mut HeapAllocator>,
    ) -> (&'a mut VMAllocator, &'a mut HeapAllocator) {
        let vm = &mut self.vm_allocator;
        let heap = heap.unwrap_or_else(|| {
            self.heap_allocator
                .get_or_insert_with(|| HeapAllocator::new(vm, HeapAllocator::HEAP_CHUNK_SIZE))
        });

        (vm, heap)
    }
}

#[cfg(test)]
mod safe_read_tests {
    use super::{ConstPtr, MutPtr, Ptr, SafeRead, SafeWrite};

    #[test]
    fn bool_decoder_normalizes_every_possible_guest_byte() {
        for byte in u8::MIN..=u8::MAX {
            let decoded = unsafe { bool::read_from_guest_bytes(&byte) };
            assert_eq!(decoded, byte != 0, "guest byte {byte:#04x}");
        }
    }

    #[test]
    fn integer_and_float_decoders_preserve_all_bit_patterns() {
        let integer_bits = u32::MAX;
        let integer = unsafe { u32::read_from_guest_bytes((&integer_bits as *const u32).cast()) };
        assert_eq!(integer, integer_bits);

        let float_bits = 0xffff_ffff_u32;
        let decoded_float =
            unsafe { f32::read_from_guest_bytes((&float_bits as *const u32).cast()) };
        assert_eq!(decoded_float.to_bits(), float_bits);

        let double_bits = 0xffff_ffff_ffff_ffff_u64;
        let decoded_double =
            unsafe { f64::read_from_guest_bytes((&double_bits as *const u64).cast()) };
        assert_eq!(decoded_double.to_bits(), double_bits);
    }

    #[test]
    fn guest_pointer_decoder_accepts_the_full_32_bit_address_range() {
        let bits = u32::MAX;
        let const_ptr =
            unsafe { ConstPtr::<u8>::read_from_guest_bytes((&bits as *const u32).cast()) };
        let mut_ptr =
            unsafe { MutPtr::<u8>::read_from_guest_bytes((&bits as *const u32).cast()) };

        assert_eq!(const_ptr.to_bits(), u32::MAX);
        assert_eq!(mut_ptr.to_bits(), u32::MAX);
        assert_eq!(std::mem::size_of::<ConstPtr<u8>>(), std::mem::size_of::<u32>());
        assert_eq!(std::mem::size_of::<MutPtr<u8>>(), std::mem::size_of::<u32>());
    }

    #[test]
    fn safe_write_types_have_no_padding_bytes() {
        fn assert_safe_write<T: SafeWrite>() {}
        assert_safe_write::<bool>();
        assert_safe_write::<u8>();
        assert_safe_write::<u16>();
        assert_safe_write::<u32>();
        assert_safe_write::<u64>();
        assert_safe_write::<f32>();
        assert_safe_write::<f64>();
        assert_safe_write::<ConstPtr<u8>>();
        assert_safe_write::<MutPtr<u8>>();
        assert_safe_write::<crate::abi::GuestFunction>();
        assert_safe_write::<crate::frameworks::core_audio_types::AudioStreamBasicDescription>();
        assert_safe_write::<crate::frameworks::core_audio_types::SMPTETime>();
        assert_safe_write::<crate::frameworks::core_audio_types::AudioTimeStamp>();
        assert_safe_write::<crate::frameworks::core_graphics::CGPoint>();
        assert_safe_write::<crate::frameworks::core_graphics::CGSize>();
        assert_safe_write::<crate::frameworks::core_graphics::CGRect>();
        assert_eq!(std::mem::size_of::<Ptr<u8, false>>(), 4);
        assert_eq!(std::mem::size_of::<Ptr<u8, true>>(), 4);
    }
}

#[cfg(test)]
mod sparse_backing_tests {
    use super::*;

    #[test]
    fn runtime_memory_supports_guest_reads_and_writes() {
        let mut memory = Mem::new();
        let address = MutPtr::<u32>::from_bits(PAGE_SIZE * 4 + 12);
        memory.write(address, 0x1234_abcd);
        assert_eq!(memory.read(address.cast_const()), 0x1234_abcd);
    }

    #[test]
    fn fallible_borrowed_slice_accessors_do_not_panic_in_sparse_mode() {
        let mut mem = Mem::new_sparse();
        let address = ConstVoidPtr::from_bits(PAGE_SIZE * 2);

        assert!(mem.get_bytes_fallible(address, 4).is_none());
        assert!(mem.get_bytes_fallible_mut(address, 4).is_none());
    }

    #[test]
    fn sparse_mem_normalizes_noncanonical_guest_bool_values() {
        let mut mem = Mem::new_sparse();
        let ptr = MutPtr::<u8>::from_bits(0x1200);
        mem.copy_to_guest(ptr.cast_void(), &[0xff]).unwrap();
        assert!(mem.read(ptr.cast()));
        mem.copy_to_guest(ptr.cast_void(), &[0]).unwrap();
        assert!(!mem.read(ptr.cast()));
    }

    #[test]
    fn sparse_mem_reads_and_writes_unaligned_scalars_across_pages() {
        let mut mem = Mem::new_sparse();
        let ptr: MutPtr<u32> = Ptr::from_bits(PAGE_SIZE - 2);

        mem.write(ptr, 0x1234_abcd);
        assert_eq!(mem.read(ptr), 0x1234_abcd);

        let mut bytes = [0; 4];
        mem.copy_from_guest(ptr.cast_const().cast(), &mut bytes).unwrap();
        assert_eq!(bytes, 0x1234_abcd_u32.to_ne_bytes());
    }

    #[test]
    fn sparse_mem_preserves_null_segment_checks() {
        let mut mem = Mem::new_sparse();
        mem.set_null_segment_size(PAGE_SIZE);

        assert!(mem
            .copy_from_guest(ConstVoidPtr::from_bits(0), &mut [0; 1])
            .is_none());
        assert!(mem
            .copy_to_guest(MutVoidPtr::from_bits(PAGE_SIZE - 1), &[1, 2])
            .is_none());
        assert!(mem
            .copy_to_guest(MutVoidPtr::from_bits(PAGE_SIZE), &[1, 2])
            .is_some());
    }

    #[test]
    fn fallible_typed_access_rejects_invalid_guest_ranges_without_panicking() {
        let mut mem = Mem::new_sparse();
        mem.set_null_segment_size(PAGE_SIZE);

        let null_page: MutPtr<u32> = Ptr::from_bits(PAGE_SIZE - 2);
        assert!(!mem.is_valid_guest_range(
            null_page.cast_const().cast_void(),
            guest_size_of::<u32>(),
        ));
        assert!(mem.try_read(null_page).is_none());
        assert!(mem.try_write(null_page, 0x1234_u32).is_none());

        let final_byte = MutPtr::<u8>::from_bits(u32::MAX);
        assert!(mem.is_valid_guest_range(final_byte.cast_const().cast_void(), 1));
        assert!(!mem.is_valid_guest_range(final_byte.cast_const().cast_void(), 2));

        let wrapping_value = MutPtr::<u16>::from_bits(u32::MAX);
        assert!(mem.try_write(wrapping_value, 0x1234_u16).is_none());
        assert!(mem.try_read(wrapping_value).is_none());

        let mut last = [0xff];
        mem.copy_from_guest(ConstVoidPtr::from_bits(u32::MAX), &mut last)
            .unwrap();
        assert_eq!(last, [0]);
    }

    #[test]
    fn sparse_mem_c_strings_can_cross_page_boundaries() {
        let mut mem = Mem::new_sparse();
        let ptr: MutPtr<u8> = Ptr::from_bits(PAGE_SIZE - 2);
        mem.copy_to_guest(ptr.cast(), b"hello\0").unwrap();

        assert_eq!(mem.cstr_at_owned(ptr), b"hello");
        assert_eq!(mem.cstr_at_utf8_owned(ptr).unwrap(), "hello");
    }

    #[test]
    fn sparse_wide_strings_can_cross_page_boundaries() {
        let mut mem = Mem::new_sparse();
        let ptr: MutPtr<wchar_t> = Ptr::from_bits(PAGE_SIZE - 4);
        mem.write(ptr, 'A' as wchar_t);
        mem.write(ptr + 1, '🧭' as wchar_t);
        mem.write(ptr + 2, wchar_t::default());

        assert_eq!(mem.wcstr_at(ptr), "A🧭");
        assert_eq!(mem.wcstr_at_owned(ptr), "A🧭");
    }

    #[test]
    fn sparse_vm_reservations_and_free_preserve_zero_backing() {
        let mut mem = Mem::new_sparse();
        let reserved_base = PAGE_SIZE * 16;
        mem.reserve(reserved_base, PAGE_SIZE);

        let mut reserved = [0xff; 8];
        mem.copy_from_guest(
            ConstVoidPtr::from_bits(reserved_base),
            &mut reserved,
        )
        .unwrap();
        assert_eq!(reserved, [0; 8]);
        if let MemoryBacking::Sparse(store) = &mem.backing {
            assert_eq!(store.allocated_page_count(), 0);
        } else {
            unreachable!("test memory must use sparse backing");
        }

        let allocation_base = reserved_base + PAGE_SIZE;
        let allocation = mem
            .vm_alloc(Some(allocation_base), PAGE_SIZE)
            .unwrap();
        mem.write(allocation.cast(), 0xdec0_adde_u32);

        if let MemoryBacking::Sparse(store) = &mem.backing {
            assert_eq!(store.allocated_page_count(), 1);
        } else {
            unreachable!("test memory must use sparse backing");
        }

        mem.vm_free(allocation, PAGE_SIZE);
        assert_eq!(mem.read(allocation.cast::<u32>()), 0_u32);
        if let MemoryBacking::Sparse(store) = &mem.backing {
            assert_eq!(store.allocated_page_count(), 0);
        } else {
            unreachable!("test memory must use sparse backing");
        }
    }

    #[test]
    fn sparse_allocation_helpers_write_guest_values_and_c_strings() {
        let mut mem = Mem::new_sparse();
        // Match a loaded iOS process: page zero is reserved and cannot hold
        // the first heap allocation, which would otherwise look like NULL.
        mem.set_null_segment_size(PAGE_SIZE);

        let value = mem.alloc_and_write(0x1234_abcd_u32);
        assert!(!value.is_null());
        assert_eq!(mem.read(value.cast_const()), 0x1234_abcd_u32);

        let string = mem.alloc_and_write_cstr(b"sparse string");
        assert!(!string.is_null());
        assert_eq!(mem.cstr_at_owned(string), b"sparse string");
    }

    #[test]
    fn allocation_helpers_return_null_when_guest_heap_is_exhausted() {
        let mut mem = Mem::new_sparse();
        mem.set_null_segment_size(Mem::MAIN_THREAD_STACK_LOW_END);

        assert!(mem.alloc_and_write(0x1234_u32).is_null());
        assert!(mem.alloc_and_write_cstr(b"cannot allocate").is_null());
    }

    #[test]
    fn sparse_memmove_and_heap_zeroing_use_sparse_pages() {
        let mut mem = Mem::new_sparse();
        let source: MutVoidPtr = Ptr::from_bits(0x2000);
        mem.copy_to_guest(source, &[1, 2, 3, 4, 5, 6]).unwrap();
        mem.memmove(
            MutVoidPtr::from_bits(0x2002),
            ConstVoidPtr::from_bits(0x2000),
            4,
        );

        let mut moved = [0; 6];
        mem.copy_from_guest(ConstVoidPtr::from_bits(0x2000), &mut moved)
            .unwrap();
        assert_eq!(moved, [1, 2, 1, 2, 3, 4]);

        let allocation = mem.alloc(32);
        mem.copy_to_guest(allocation, &[0xaa; 32]).unwrap();
        mem.free(allocation);
        let mut cleared = [0xff; 32];
        mem.copy_from_guest(allocation.cast_const(), &mut cleared)
            .unwrap();
        assert_eq!(cleared, [0; 32]);
    }

    #[test]
    fn sparse_memmove_wrapper_preserves_large_overlapping_ranges() {
        let mut mem = Mem::new_sparse();
        let source = 0x20_000;
        let length = PAGE_SIZE as usize * 3 + 137;
        let input: Vec<u8> = (0..length)
            .map(|index| ((index * 17 + 3) % 251) as u8)
            .collect();

        mem.copy_to_guest(MutVoidPtr::from_bits(source), &input)
            .unwrap();

        // Destination starts inside the source, so the copy must proceed
        // backwards and remain correct across multiple 4 KiB chunks.
        let mut expected = input.clone();
        expected.copy_within(0..length - 29, 29);
        mem.memmove(
            MutVoidPtr::from_bits(source + 29),
            ConstVoidPtr::from_bits(source),
            (length - 29) as GuestUSize,
        );

        let mut output = vec![0; length];
        mem.copy_from_guest(ConstVoidPtr::from_bits(source), &mut output)
            .unwrap();
        assert_eq!(output, expected);

        // The opposite overlap direction must also use memmove semantics.
        expected.copy_within(29..length, 0);
        mem.memmove(
            MutVoidPtr::from_bits(source),
            ConstVoidPtr::from_bits(source + 29),
            (length - 29) as GuestUSize,
        );
        mem.copy_from_guest(ConstVoidPtr::from_bits(source), &mut output)
            .unwrap();
        assert_eq!(output, expected);
    }

    #[test]
    fn sparse_memmove_overwrites_existing_destination_with_zeroes() {
        let mut mem = Mem::new_sparse();
        let source = MutVoidPtr::from_bits(0x40_000);
        let destination = MutVoidPtr::from_bits(0x41_000);

        mem.copy_to_guest(source, &[0; 64]).unwrap();
        mem.copy_to_guest(destination, &[0xA5; 64]).unwrap();
        mem.memmove(destination, source.cast_const(), 64);

        let mut result = [0xFF; 64];
        mem.copy_from_guest(destination.cast_const(), &mut result)
            .unwrap();
        assert_eq!(result, [0; 64]);
    }
}
