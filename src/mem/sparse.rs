/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */

//! Sparse 32-bit guest-memory page storage.
//!
//! This is deliberately introduced independently of `Mem`: the current
//! emulator still has call sites that require contiguous borrowed slices or
//! raw pointers. Switching `Mem` to this backing is only safe after those
//! interfaces have been migrated or given explicit page-staging semantics.

use super::{GuestUSize, SafeRead, SafeWrite, PAGE_SIZE};
use std::collections::HashMap;

const GUEST_ADDRESS_SPACE_SIZE: u64 = 1u64 << 32;

/// A lazily allocated 4 KiB page store for the guest's 32-bit address space.
///
/// Missing pages read as zero. Pages are individually allocated and therefore
/// never imply a 4 GiB contiguous host virtual-address reservation.
#[derive(Default)]
pub(super) struct SparsePageStore {
    pages: HashMap<GuestUSize, Vec<u8>>,
}

impl SparsePageStore {
    pub(super) fn new() -> Self {
        Self::default()
    }

    fn checked_range(addr: GuestUSize, len: usize) -> Option<(u64, u64)> {
        let start = u64::from(addr);
        let end = start.checked_add(u64::try_from(len).ok()?)?;
        (end <= GUEST_ADDRESS_SPACE_SIZE).then_some((start, end))
    }

    /// Ensure the listed page numbers exist, without partially inserting
    /// pages if any allocation fails.
    fn ensure_page_numbers(&mut self, page_numbers: &[GuestUSize]) -> Option<()> {
        let missing = page_numbers
            .iter()
            .filter(|page| !self.pages.contains_key(page))
            .count();
        if missing == 0 {
            return Some(());
        }
        self.pages.try_reserve(missing).ok()?;
        let mut pending = Vec::new();
        pending.try_reserve_exact(missing).ok()?;
        for &page_number in page_numbers {
            if self.pages.contains_key(&page_number) {
                continue;
            }
            let mut bytes = Vec::new();
            bytes.try_reserve_exact(PAGE_SIZE as usize).ok()?;
            bytes.resize(PAGE_SIZE as usize, 0);
            pending.push((page_number, bytes));
        }
        for (page_number, bytes) in pending {
            self.pages.insert(page_number, bytes);
        }
        Some(())
    }

    /// Allocate every page in a range before a caller mutates any bytes.
    fn ensure_pages_in_range(&mut self, start: u64, end: u64) -> Option<()> {
        if start == end {
            return Some(());
        }
        let page_size = u64::from(PAGE_SIZE);
        let first_page = start / page_size;
        let end_page = (end - 1) / page_size;
        let page_count = usize::try_from(end_page - first_page + 1).ok()?;
        let mut required_pages = Vec::new();
        required_pages.try_reserve_exact(page_count).ok()?;
        for page in first_page..=end_page {
            required_pages.push(page as GuestUSize);
        }
        self.ensure_page_numbers(&required_pages)
    }


    pub(super) fn allocated_page_count(&self) -> usize {
        self.pages.len()
    }

    /// Copy guest bytes into a host-owned buffer. Unallocated pages are zero.
    pub(super) fn copy_from_guest(&self, addr: GuestUSize, dest: &mut [u8]) -> Option<()> {
        let (mut cursor, end) = Self::checked_range(addr, dest.len())?;
        let mut written = 0usize;

        while cursor < end {
            let page_number = (cursor / u64::from(PAGE_SIZE)) as GuestUSize;
            let page_offset = (cursor % u64::from(PAGE_SIZE)) as usize;
            let count = ((PAGE_SIZE as usize - page_offset) as u64)
                .min(end - cursor) as usize;
            let output = &mut dest[written..written + count];

            if let Some(page) = self.pages.get(&page_number) {
                output.copy_from_slice(&page[page_offset..page_offset + count]);
            } else {
                output.fill(0);
            }

            cursor += count as u64;
            written += count;
        }

        Some(())
    }

    /// Copy host bytes into guest memory, allocating only pages that need
    /// non-zero storage. Existing pages are updated even when writing zeros.
    pub(super) fn copy_to_guest(&mut self, addr: GuestUSize, source: &[u8]) -> Option<()> {
        let (start, end) = Self::checked_range(addr, source.len())?;
        if start < end && source.iter().any(|byte| *byte != 0) {
            let page_size = u64::from(PAGE_SIZE);
            let first_page = start / page_size;
            let end_page = (end - 1) / page_size;
            let page_count = usize::try_from(end_page - first_page + 1).ok()?;
            let mut required_pages = Vec::new();
            required_pages.try_reserve_exact(page_count).ok()?;
            for page in first_page..=end_page {
                let page_start = page * page_size;
                let chunk_start = start.max(page_start);
                let chunk_end = end.min(page_start + page_size);
                let source_start = usize::try_from(chunk_start - start).ok()?;
                let source_end = usize::try_from(chunk_end - start).ok()?;
                if source[source_start..source_end].iter().any(|byte| *byte != 0) {
                    required_pages.push(page as GuestUSize);
                }
            }
            self.ensure_page_numbers(&required_pages)?;
        }
        let mut cursor = start;
        let mut consumed = 0usize;

        while cursor < end {
            let page_number = (cursor / u64::from(PAGE_SIZE)) as GuestUSize;
            let page_offset = (cursor % u64::from(PAGE_SIZE)) as usize;
            let count = ((PAGE_SIZE as usize - page_offset) as u64)
                .min(end - cursor) as usize;
            let input = &source[consumed..consumed + count];

            if let Some(page) = self.pages.get_mut(&page_number) {
                page[page_offset..page_offset + count].copy_from_slice(input);
            }

            cursor += count as u64;
            consumed += count;
        }

        Some(())
    }

    /// Copy into pages that have already been allocated by the caller.
    ///
    /// This path performs no host allocations. It is used by sparse memmove
    /// after every destination page needed for non-zero source data has been
    /// reserved, so the write phase cannot fail halfway through due to an
    /// allocation failure.
    fn copy_to_guest_preallocated(&mut self, addr: GuestUSize, source: &[u8]) -> Option<()> {
        let (mut cursor, end) = Self::checked_range(addr, source.len())?;
        let mut consumed = 0usize;

        while cursor < end {
            let page_number = (cursor / u64::from(PAGE_SIZE)) as GuestUSize;
            let page_offset = (cursor % u64::from(PAGE_SIZE)) as usize;
            let count = ((PAGE_SIZE as usize - page_offset) as u64)
                .min(end - cursor) as usize;
            let input = &source[consumed..consumed + count];

            if let Some(page) = self.pages.get_mut(&page_number) {
                page[page_offset..page_offset + count].copy_from_slice(input);
            } else {
                // Missing pages represent zero-filled memory. A non-zero
                // write to one means the memmove preallocation invariant broke.
                assert!(
                    input.iter().all(|byte| *byte == 0),
                    "Sparse memmove attempted a non-zero write to an unallocated page"
                );
            }

            cursor += count as u64;
            consumed += count;
        }

        Some(())
    }

    /// Fill a guest range. Zeroing an unallocated page does not allocate it.
    /// Fully zero pages are released after the operation.
    pub(super) fn fill_guest(
        &mut self,
        addr: GuestUSize,
        len: GuestUSize,
        value: u8,
    ) -> Option<()> {
        let (mut cursor, end) = Self::checked_range(addr, len as usize)?;
        if value != 0 && cursor < end {
            self.ensure_pages_in_range(cursor, end)?;
        }

        while cursor < end {
            let page_number = (cursor / u64::from(PAGE_SIZE)) as GuestUSize;
            let page_offset = (cursor % u64::from(PAGE_SIZE)) as usize;
            let count = ((PAGE_SIZE as usize - page_offset) as u64)
                .min(end - cursor) as usize;

            if let Some(page) = self.pages.get_mut(&page_number) {
                page[page_offset..page_offset + count].fill(value);
            }

            let release_page = self
                .pages
                .get(&page_number)
                .map_or(false, |page| page.iter().all(|byte| *byte == 0));
            if release_page {
                self.pages.remove(&page_number);
            }

            cursor += count as u64;
        }

        Some(())
    }

    /// Read a scalar or guest pointer into aligned host-owned storage.
    ///
    /// The SafeRead contract guarantees that every possible byte pattern is a
    /// valid value of T. The guest address may be unaligned, so bytes are
    /// copied before the value is initialized.
    pub(super) fn read<T: SafeRead>(&self, addr: GuestUSize) -> Option<T> {
        assert!(std::mem::size_of::<T>() > 0);
        let mut value = std::mem::MaybeUninit::<T>::uninit();
        let output = unsafe {
            std::slice::from_raw_parts_mut(
                value.as_mut_ptr().cast::<u8>(),
                std::mem::size_of::<T>(),
            )
        };
        self.copy_from_guest(addr, output)?;
        // SafeRead decodes copied bytes, including normalization for bool.
        Some(unsafe { T::read_from_guest_bytes(output.as_ptr()) })
    }

    /// Write a scalar or guest pointer without exposing page storage.
    pub(super) fn write<T: SafeWrite>(&mut self, addr: GuestUSize, value: T) -> Option<()> {
        assert!(std::mem::size_of::<T>() > 0);
        let input = unsafe {
            std::slice::from_raw_parts(
                (&value as *const T).cast::<u8>(),
                std::mem::size_of::<T>(),
            )
        };
        self.copy_to_guest(addr, input)
    }

    /// C-style memmove, including overlapping ranges and holes that read zero.
    pub(super) fn memmove(
        &mut self,
        dest: GuestUSize,
        src: GuestUSize,
        len: GuestUSize,
    ) -> Option<()> {
        let (src_start, src_end) = Self::checked_range(src, len as usize)?;
        let (dest_start, _) = Self::checked_range(dest, len as usize)?;
        if len == 0 {
            return Some(());
        }

        const CHUNK_SIZE: usize = PAGE_SIZE as usize;
        let mut staged = Vec::new();
        staged.try_reserve_exact(CHUNK_SIZE).ok()?;
        staged.resize(CHUNK_SIZE, 0);

        // Determine every destination page that may need storage before the
        // first write. This preserves memmove's all-or-no-write behavior for
        // allocation failures while retaining bounded staging memory.
        let mut required_pages = Vec::new();
        let mut scan_offset = 0u64;
        while scan_offset < u64::from(len) {
            let count = (u64::from(len) - scan_offset).min(CHUNK_SIZE as u64) as usize;
            self.copy_from_guest((src_start + scan_offset) as GuestUSize, &mut staged[..count])?;
            if staged[..count].iter().any(|byte| *byte != 0) {
                let dest_chunk_start = dest_start + scan_offset;
                let dest_chunk_end = dest_chunk_start + count as u64;
                let first_page = dest_chunk_start / u64::from(PAGE_SIZE);
                let last_page = (dest_chunk_end - 1) / u64::from(PAGE_SIZE);
                for page in first_page..=last_page {
                    required_pages.try_reserve(1).ok()?;
                    required_pages.push(page as GuestUSize);
                }
            }
            scan_offset += count as u64;
        }
        required_pages.sort_unstable();
        required_pages.dedup();
        self.ensure_page_numbers(&required_pages)?;
        assert!(
            required_pages
                .iter()
                .all(|page_number| self.pages.contains_key(page_number)),
            "Sparse memmove destination-page preallocation was incomplete"
        );

        let backwards = dest_start > src_start && dest_start < src_end;
        if backwards {
            let mut remaining = len as u64;
            while remaining != 0 {
                let count = remaining.min(CHUNK_SIZE as u64) as usize;
                let offset = remaining - count as u64;
                self.copy_from_guest((src_start + offset) as GuestUSize, &mut staged[..count])?;
                self.copy_to_guest_preallocated(
                    (dest_start + offset) as GuestUSize,
                    &staged[..count],
                )?;
                remaining = offset;
            }
        } else {
            let mut offset = 0u64;
            let length = len as u64;
            while offset < length {
                let count = (length - offset).min(CHUNK_SIZE as u64) as usize;
                self.copy_from_guest((src_start + offset) as GuestUSize, &mut staged[..count])?;
                self.copy_to_guest_preallocated(
                    (dest_start + offset) as GuestUSize,
                    &staged[..count],
                )?;
                offset += count as u64;
            }
        }

        Some(())
    }
}

#[cfg(test)]
mod tests {
    use super::SparsePageStore;
    use crate::mem::PAGE_SIZE;

    #[test]
    fn preallocated_copy_updates_existing_pages_and_skips_zero_only_pages() {
        let mut memory = SparsePageStore::new();
        memory.copy_to_guest(0x1000, &[0xA5; 64]).unwrap();

        memory.copy_to_guest_preallocated(0x1000, &[0; 64]).unwrap();
        memory.copy_to_guest_preallocated(0x2000, &[0; 64]).unwrap();

        assert_eq!(memory.allocated_page_count(), 1);
        let mut existing_page = [0xFF; 64];
        memory.copy_from_guest(0x1000, &mut existing_page).unwrap();
        assert_eq!(existing_page, [0; 64]);

        let mut missing_page = [0xFF; 64];
        memory.copy_from_guest(0x2000, &mut missing_page).unwrap();
        assert_eq!(missing_page, [0; 64]);
    }

    #[test]
    #[should_panic(expected = "Sparse memmove attempted a non-zero write to an unallocated page")]
    fn preallocated_copy_rejects_nonzero_writes_to_missing_pages() {
        let mut memory = SparsePageStore::new();
        memory.copy_to_guest_preallocated(0x3000, &[1]).unwrap();
    }

    #[test]
    fn missing_pages_read_as_zero_without_allocation() {
        let memory = SparsePageStore::new();
        let mut output = [0xff; 32];

        memory.copy_from_guest(0x1234, &mut output).unwrap();

        assert_eq!(output, [0; 32]);
        assert_eq!(memory.allocated_page_count(), 0);
    }

    #[test]
    fn copy_round_trips_across_page_boundary() {
        let mut memory = SparsePageStore::new();
        let input = [0x5a; 32];
        let address = PAGE_SIZE - 8;

        memory.copy_to_guest(address, &input).unwrap();

        let mut output = [0; 32];
        memory.copy_from_guest(address, &mut output).unwrap();

        assert_eq!(output, input);
        assert_eq!(memory.allocated_page_count(), 2);
    }

    #[test]
    fn zero_writes_do_not_allocate_and_zeroing_releases_pages() {
        let mut memory = SparsePageStore::new();

        memory.copy_to_guest(0x2000, &[0; 64]).unwrap();
        assert_eq!(memory.allocated_page_count(), 0);

        memory.copy_to_guest(0x2000, &[1; 64]).unwrap();
        assert_eq!(memory.allocated_page_count(), 1);

        memory.fill_guest(0x2000, 64, 0).unwrap();
        assert_eq!(memory.allocated_page_count(), 0);
    }

    #[test]
    fn partial_zero_fill_preserves_neighboring_bytes_in_sparse_page() {
        let mut memory = SparsePageStore::new();
        memory.copy_to_guest(0x4000, &vec![0xa5; PAGE_SIZE as usize]).unwrap();

        memory.fill_guest(0x4064, 200, 0).unwrap();

        let mut output = vec![0; PAGE_SIZE as usize];
        memory.copy_from_guest(0x4000, &mut output).unwrap();
        assert!(output[..100].iter().all(|byte| *byte == 0xa5));
        assert!(output[100..300].iter().all(|byte| *byte == 0));
        assert!(output[300..].iter().all(|byte| *byte == 0xa5));
        assert_eq!(memory.allocated_page_count(), 1);

        memory.fill_guest(0x4000, PAGE_SIZE, 0).unwrap();
        assert_eq!(memory.allocated_page_count(), 0);
    }

    #[test]
    fn overlapping_memmove_matches_c_semantics_across_multiple_chunks() {
        let mut memory = SparsePageStore::new();
        let length = PAGE_SIZE as usize * 3 + 128;
        let input: Vec<u8> = (0..length).map(|index| (index % 251) as u8).collect();
        let mut expected = input.clone();
        memory.copy_to_guest(0x1000, &input).unwrap();

        expected.copy_within(0..length - 17, 17);
        memory.memmove(0x1011, 0x1000, (length - 17) as u32).unwrap();

        let mut output = vec![0; length];
        memory.copy_from_guest(0x1000, &mut output).unwrap();
        assert_eq!(output, expected);

        expected.copy_within(17..length, 0);
        memory.memmove(0x1000, 0x1011, (length - 17) as u32).unwrap();
        memory.copy_from_guest(0x1000, &mut output).unwrap();
        assert_eq!(output, expected);
    }

    #[test]
    fn memmove_rejects_wrapping_ranges_without_mutating_destination() {
        let mut memory = SparsePageStore::new();
        memory.copy_to_guest(0x5000, &[0xA5; 8]).unwrap();
        memory.copy_to_guest(u32::MAX - 1, &[0x11; 2]).unwrap();

        // The source range wraps past the 32-bit address space.
        assert!(memory.memmove(0x5000, u32::MAX, 2).is_none());
        // The destination range wraps past the 32-bit address space.
        assert!(memory.memmove(u32::MAX, 0x5000, 2).is_none());

        let mut destination = [0; 8];
        memory.copy_from_guest(0x5000, &mut destination).unwrap();
        assert_eq!(destination, [0xA5; 8]);

        let mut final_bytes = [0; 2];
        memory
            .copy_from_guest(u32::MAX - 1, &mut final_bytes)
            .unwrap();
        assert_eq!(final_bytes, [0x11; 2]);
    }

    #[test]
    fn zero_length_memmove_at_final_guest_byte_is_a_noop() {
        let mut memory = SparsePageStore::new();

        assert!(memory.memmove(u32::MAX, u32::MAX, 0).is_some());
        assert_eq!(memory.allocated_page_count(), 0);
    }

    #[test]
    fn typed_bool_reads_normalize_noncanonical_guest_values() {
        let mut memory = SparsePageStore::new();
        memory.copy_to_guest(0x3000, &[0xff]).unwrap();
        assert_eq!(memory.read::<bool>(0x3000), Some(true));
        memory.copy_to_guest(0x3000, &[0]).unwrap();
        assert_eq!(memory.read::<bool>(0x3000), Some(false));
    }

    #[test]
    fn typed_reads_and_writes_support_unaligned_cross_page_values() {
        let mut memory = SparsePageStore::new();
        let address = PAGE_SIZE - 2;
        let value = 0x1234_abcd_u32;

        memory.write(address, value).unwrap();

        assert_eq!(memory.read::<u32>(address), Some(value));
        assert_eq!(memory.read::<u32>(address + 4), Some(0));
        assert_eq!(memory.allocated_page_count(), 2);
    }

    #[test]
    fn typed_access_rejects_ranges_past_the_guest_address_space() {
        let mut memory = SparsePageStore::new();

        assert_eq!(memory.read::<u16>(u32::MAX), None);
        assert_eq!(memory.write(u32::MAX, 0x1234_u16), None);
    }

    #[test]
    fn final_guest_byte_is_addressable_but_wrapping_ranges_are_rejected() {
        let mut memory = SparsePageStore::new();

        memory.copy_to_guest(u32::MAX, &[0x7f]).unwrap();
        let mut output = [0];
        memory.copy_from_guest(u32::MAX, &mut output).unwrap();

        assert_eq!(output, [0x7f]);
        assert!(memory.copy_to_guest(u32::MAX, &[1, 2]).is_none());
        assert!(memory.copy_from_guest(u32::MAX, &mut [0; 2]).is_none());
    }
}
