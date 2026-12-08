# iOS 12 sparse guest-memory audit

Status: design audit plus initial copy-API groundwork. This document records constraints found on branch `hyperhle-ios12-research`; it does not claim that sparse memory is implemented or build-tested.

## Why the current allocation fails

`Mem::new()` reserves a single `[u8; 1 << 32]` mapping plus 1 MiB of readable slack. The iOS 12 device reports a 16 KiB host page size, and runtime probes show that 2 GiB and larger contiguous reservations fail while smaller mappings may succeed. Switching from `mmap` to Mach `vm_allocate` did not solve the reservation failure.

The guest address space must remain 32-bit. Reducing it to 1 GiB is not a valid workaround: guest pointers and Mach-O segment addresses span the 32-bit address range.

## Confirmed consumers and constraints

### Core memory API — `src/mem.rs`

The current contiguous backing is assumed by:

- `bytes()` / `bytes_mut()`, which expose the entire 4 GiB array internally.
- `bytes_at()`, `bytes_at_mut()`, `unchecked_bytes_at()`, and the pointer variants, which return contiguous slices or raw pointers.
- `read()`, `write()`, `memmove()`, C-string and wide-string accessors.
- Heap and VM allocation paths, which zero ranges with `fill(0)`.
- `host_ptr_to_guest_ptr()`, which subtracts one host base address from a GLES pointer.
- `Drop`, which frees one contiguous mapping.

A page table alone cannot preserve these APIs: a range may cross independently allocated pages and therefore cannot be returned as one borrowed slice.

### CPU

The mGBA wrapper has callback paths for scalar and multiple data accesses. Instruction-fetch callbacks were added in commit `0eb6a9117177f55228189d6dcbf6fcfbb10849c6`; direct CPU host-memory access was disabled in `a1a014d8da560a07dd1610ca425be1f4671df811`.

These changes prepare the CPU for non-contiguous storage, but the callbacks still call the existing `Mem` methods. The backing store itself is not yet sparse.

### OpenGL ES — `src/frameworks/opengles/gles_guest.rs`

There are two materially different pointer lifetimes:

1. Call-scoped pointers: matrices, parameter arrays, texture upload data, pixel readback, buffer data, and generated/deleted object arrays. These can be adapted with explicit copy-in/copy-out staging buffers, provided output data is copied back before returning. Initial staging is now implemented for `glBufferData`, `glBufferSubData`, `glTexImage2D`, `glTexSubImage2D`, and `glReadPixels`. Buffer and texture uploads copy guest input into fallibly allocated host vectors; pixel readback uses a host vector and copies the result back into guest memory. Pixel row sizing accounts for GLES pack/unpack alignment and supported pixel formats/types. Unsupported or unrepresentable pixel layouts are safely skipped rather than passed as unchecked guest pointers.
2. Retained client-array pointers: `glVertexPointer`, `glColorPointer`, `glNormalPointer`, and `glTexCoordPointer`. GLES may dereference these later during `glDrawArrays` or `glDrawElements`. A temporary staging buffer local to the pointer-setting call would become invalid or stale.

For retained arrays, the host bridge needs a per-context shadow of client-array state and must refresh staged data before each draw, while preserving buffer-object offsets when the corresponding GLES buffer binding is non-zero. `glGetPointerv` also needs a reverse mapping from staged host pointers to guest addresses.

Initial implementation groundwork is now present in the iOS 12 branch: `EAGLContextHostObject` records the guest pointer, size, type, stride, and `GL_ARRAY_BUFFER_BINDING` captured by each client-array setter. Texture-coordinate pointer state is keyed by `GL_CLIENT_ACTIVE_TEXTURE`; the other three arrays use a context-independent key. `glGetPointerv` prefers the saved guest pointer for client-memory arrays and retains native offset behavior for VBO-backed arrays.

This is metadata tracking only. It does not yet stage guest data, synchronize arrays before draw calls, or make the client-array path safe for sparse backing. Those remain required before replacing contiguous memory.
The source-level audit makes that state more specific:

- `glClientActiveTexture` is currently forwarded directly to GLES. Texture-coordinate array state is selected by the current client-active texture, so the shadow must be indexed by texture unit (or otherwise preserve the unit at pointer-set time); a single global texture-coordinate slot is incorrect.
- `glDrawArrays` can derive the referenced vertex range from `first` and `count`. Before drawing, every enabled client-side array must be copied from its guest address into storage whose host pointer remains valid for the native GLES call.
- For client-side `glDrawElements`, the bridge must stage and inspect the index array first, validate the index type/count, determine the maximum referenced vertex index, and then refresh enabled arrays through that index. If `ELEMENT_ARRAY_BUFFER_BINDING` is non-zero, `indices` is an offset and must be inspected through a validated read-only EBO mapping, never as a guest pointer.

There is an additional unresolved mixed-buffer case: when an element array buffer is bound, GLES 1.1 exposes the index argument as a byte offset, not a guest pointer, and the current bridge has no safe host-side way to inspect those indices. If any enabled vertex/color/normal/texture-coordinate array is client-memory-backed in that draw, the bridge cannot derive a correct maximum vertex index from the offset alone. Do not guess a maximum from the draw count, read the offset as guest memory, or silently assume all arrays are VBO-backed. Before enabling sparse memory, either add a verified buffer-readback path for the bound element buffer (with correct offset/range validation and restoration), or explicitly detect and reject this mixed case until it is supported. The existing `glMapBufferOES` path is not currently a readback solution: its wrapper asserts `access == WRITE_ONLY_OES`, and the guest mapping is copied from the host buffer into guest memory under that write-only contract. Do not reuse it to inspect element indices without first implementing and validating a supported read-capable mapping path, including correct access flags, buffer-size handling, and interaction with guest-visible mappings.
- Each array setter captures `GL_ARRAY_BUFFER_BINDING` at the time of the call. A non-zero binding means the pointer argument is a buffer offset; it must remain native GLES state and must not be copied from guest virtual memory.
- The current `glGetPointerv` implementation reverse-translates native pointers using the contiguous-memory base. Once staging is introduced, it must instead return the saved guest pointer for a client-memory array and preserve offset semantics for VBO-backed arrays.
- The four shared arrays are listed in `gles1_on_gl2::ARRAYS` (color, normal, texture coordinate, vertex). The bridge must also account for the current enabled state and per-array size/type/stride, rather than assuming fixed packed formats.
- `present_renderbuffer` temporarily changes native client-array state to draw its own quad and restores only selected pointer state explicitly. Staging integration must ensure this internal draw neither overwrites the guest shadow nor leaves native pointers referring to temporary data.

`glMapBufferOES` already uses a guest allocation as a staging copy and copies it back on unmap. This is a useful existing pattern.

The 1 MiB host slack currently exists because native GLES may read beyond the top of the guest stack through stale client-array pointers. Removing it without replacing that behavior would risk out-of-bounds host reads. A staging-based client-array implementation should bound and define this behavior explicitly.

### Debugger — `src/gdb.rs`

GDB memory read/write commands use `get_bytes_fallible()` and `get_bytes_fallible_mut()` to borrow contiguous ranges. These should become copy-based operations (or page-aware read/write loops) and retain the existing failure behavior for invalid/null-page ranges.

### Mach-O loader and stack

- `src/mach_o.rs` copies segment file contents into `bytes_at_mut()` and assumes newly reserved memory is zeroed.
- `src/stack.rs` builds the initial stack in one mutable contiguous slice.
- `src/environment.rs` optionally zeroes a stack range after guest-to-host calls.
- These operations can use page-aware copy/fill helpers; the loader must preserve zero-fill semantics for the remainder of each segment.

### Foundation data objects

`src/frameworks/foundation/ns_data.rs` stores guest pointers and lengths in `NSDataHostObject`. The guest-visible `bytes` pointer must remain a guest virtual address, not a host pointer. Methods that currently borrow a guest slice to write files, format descriptions, or return data to Rust need owned host copies or scoped page-aware access.

The `initWithBytesNoCopy:freeWhenDone:` behavior is especially sensitive: ownership and lifetime must continue to refer to guest allocations, not a temporary host staging buffer.

## Required API direction

Initial copy-based abstractions have now been added to `Mem`: `copy_from_guest`, `copy_to_guest`, and `fill_guest`. The GDB memory read/write commands use these APIs instead of borrowing guest-memory slices. Mach-O segment loading, initial stack construction, post-call stack clearing, and `NSData` host-side file/description conversion have also been moved to copy/fill APIs. Their current implementation still accesses the old contiguous mapping; the abstraction is in place, but page walking and sparse storage are not.

Before switching the backing store, extend and test these primitives with page-aware implementations:

- `copy_from_guest(addr, dst)`: copy guest bytes into a host buffer.
- `copy_to_guest(addr, src)`: copy host bytes into guest memory, allocating backing pages as required.
- `fill_guest(addr, len, value)`: page-aware fill/zero operation.
- `read_guest<T>()` / `write_guest<T>()`: scalar access without exposing a contiguous host slice.
- `memmove_guest(dst, src, len)`: overlap-safe copy across page boundaries.
- Fallible variants that preserve null-page and out-of-range handling.

Then migrate call sites according to pointer lifetime:

- GDB, Mach-O loading, stack construction, NSData host conversions: copy-based APIs.
- GLES call-scoped arguments: staging buffers with output copy-back where needed.
- GLES retained client arrays: per-context persistent staging plus pre-draw synchronization and reverse pointer mapping.
- CPU: callbacks backed directly by page-aware scalar reads/writes.

## Page-size considerations

Guest allocator pages are 4 KiB. The iOS host page size is 16 KiB. The sparse backing implementation must not assume that a 4 KiB guest page can be independently mapped with host VM calls. A conservative first implementation can store guest pages in owned host allocations (for example boxed 4 KiB arrays) and use page-aware copies; optimize allocation granularity only after correctness is established.

## Next implementation sequence

1. Add unit tests for copy/read/write/fill/memmove boundary behavior and implement page walking behind the new primitives.
2. Migrate remaining non-GLES consumers away from borrowed slices and raw pointers; GDB, Mach-O segment copies, initial stack construction/zeroing, and selected NSData conversions have been migrated.
3. Introduce GLES staging helpers, then handle retained client arrays and `glGetPointerv`.
4. Replace the contiguous allocation with sparse page storage.
5. Run Rust tests and an iOS Codemagic build before asking for on-device runtime logs.

No runtime or build success is implied by this audit.


### EBO + client-array handling

The bridge initially skipped EBO draws that mixed element-buffer indices with
guest client-memory arrays. A read-only EBO index inspection path has now been
added: it checks the byte range against `BUFFER_SIZE`, maps the EBO with
`READ_ONLY_OES`, copies only the requested indices, and unmaps before drawing.
The maximum index then determines how much of each enabled guest client array
must be staged. The actual draw retains the original EBO binding and byte
offset. If mapping, range validation, or staging fails, the mixed draw is
skipped rather than dereferencing an unverified pointer.

This relies on the active GLES implementation supporting read-only
`MapBufferOES`; a null map result is handled as a safe skip. The GLES 1.1
backend may itself map EBO data during fixed-point array translation, so the
second map/unmap performed inside that backend still needs runtime validation.


### GLES DrawArrays staging groundwork

The bridge now has checked client-array byte-span calculation and a first
per-draw staging path for `glDrawArrays`:

- Enabled guest client-memory vertex, normal, color, and per-texture-unit
  coordinate arrays are copied into host-owned `Vec<u8>` buffers before the
  native draw.
- The span calculation accounts for component width, component count, stride,
  first vertex, and count, with checked arithmetic. The copied range begins at
  the original guest pointer so the original `first` argument remains valid.
- Native pointer state is temporarily redirected to the staging buffers with
  `ARRAY_BUFFER` bound to zero, then restored to the original guest pointers
  before the staging buffers are dropped. The previous array-buffer binding and
  client-active texture unit are restored.
- If an enabled client array has no tracked pointer state, an invalid format,
  an overflowing range, or an unreadable guest range, the draw is skipped
  rather than passing an unsafe pointer to native GLES.
- VBO-backed arrays are left to native GLES and are not copied.

This section describes the `glDrawArrays` path. The client-index
`glDrawElements` path is described in the following section. The EBO +
client-array fallback remains in place. Both staging paths still use the
current contiguous `Mem` implementation through `copy_from_guest`; sparse
memory is not ready.

Pure span-calculation tests were added, but no Rust test suite or iOS build has
been run in this environment. Treat this as uncompiled implementation work
until Codemagic verifies it.


### GLES client-index DrawElements staging groundwork

The client-memory index path of `glDrawElements` now has an initial staging
implementation:

- With no element-array buffer bound, `UNSIGNED_BYTE` and
  `UNSIGNED_SHORT` index data is copied into a bounded host-owned buffer.
  Unsupported index types are passed to native GLES with a null pointer so
  GLES can report the normal invalid-enum error without dereferencing guest
  memory.
- The maximum index is calculated from the copied index bytes. Enabled
  client-memory arrays are then staged from element zero through that maximum
  index, and their native pointers are temporarily redirected for the draw.
- The staged index buffer and all staged attribute buffers remain alive until
  the native draw returns. Original attribute pointers, array-buffer binding,
  client-active texture unit, and fog state are restored afterwards.
- Negative/zero counts do not cause guest index reads. Oversized, unreadable,
  or unallocatable index ranges are skipped with a one-time diagnostic.
- EBO draws remain unchanged when no client-memory arrays are enabled. When
  client-memory arrays are enabled, the wrapper reads the EBO index range
  read-only, stages the referenced guest arrays, and draws with the original
  EBO offset. Invalid ranges or unsupported read-only mapping are skipped.

This is preliminary, uncompiled code. It assumes the iOS ARM host's
little-endian representation for 16-bit guest indices, which matches the
target A7 environment. Client-memory index bytes and attribute staging share
a combined 64 MiB temporary-memory budget per draw. EBO readback additionally
depends on `MapBufferOES(READ_ONLY_OES)` being supported by the active GLES
implementation. Rust tests and an iOS build have not been run.


### GLES buffer and pixel transfer staging

The call-scoped transfer wrappers now use host-owned staging buffers for
`glBufferData`, `glBufferSubData`, `glTexImage2D`, `glTexSubImage2D`,
and `glReadPixels`. Upload paths use `copy_from_guest`; readback uses
`copy_to_guest`. Temporary allocations are fallible, and invalid guest
ranges cause the affected upload/draw transfer to be skipped with a
one-time diagnostic instead of dereferencing a guest pointer.

Pixel byte sizing now validates dimensions, format/type combinations, and
pack/unpack alignment. It includes row padding between rows but not after the
final row, matching the required accessible byte span. The implementation
currently covers the pixel formats and types supported by the previous
wrapper's estimator; other layouts are rejected safely. Pixel buffer objects,
additional pixel-store state, compressed texture upload, and other remaining
GLES pointer arguments still need separate review. This work is source-level
only: no Rust tests or iOS build have been run.


### GLES compressed textures and mapped buffers

`glCompressedTexImage2D` now copies the compressed payload into a
fallibly allocated host vector before calling native GLES. The GLES
`glMapBufferOES` write-only path now copies the native mapping into guest
memory through `copy_to_guest`, and `glUnmapBufferOES` stages guest edits
through `copy_from_guest` before updating the native mapping. The mapping
continues to support only the pre-existing `WRITE_ONLY_OES` access mode;
read-only guest mapping semantics have not been added. Allocation/copy
failures are handled without exposing the host mapping pointer to guest code.

Generation/deletion arrays for buffers, textures, framebuffers, and
renderbuffers use temporary host-owned `GLuint` arrays with explicit guest
copies. Scalar/vector input arrays for clip planes, point parameters, fog,
lights, materials, texture parameters, and texture environment state are now
staged into host-owned typed vectors before native GLES calls. Matrix load and
multiply arguments are staged as sixteen-element vectors. Query outputs
(`glGetBooleanv`, `glGetFloatv`, `glGetIntegerv`, texture-environment
queries, framebuffer/renderbuffer queries, and buffer-parameter queries)
use host-owned vectors initialized from the guest output range, then copy the
updated contents back. Initializing output staging from guest memory preserves
bytes beyond the values actually written by a particular pname query.

The remaining `unchecked_ptr_at` use is confined to the generic pointer /
offset translator for retained GLES pointer APIs. That path cannot be treated
as an ordinary call-scoped parameter: buffer-object offsets, retained client
array lifetimes, and reverse pointer translation need their dedicated
staging/shadow-state design. The remaining direct `Mem::write` calls in
special-cased `glGetIntegerv` results are scalar guest writes, not host
pointer exposure. These changes are source-level only; no Rust tests or iOS
build have been run.

### Sparse page-store foundation

A standalone `src/mem/sparse.rs` page store has been added and wired as a
private `Mem` submodule, but it is not yet the active backing store. It uses a
hash map keyed by 4 KiB guest page number and individually allocated page
buffers. Missing pages read as zero; all-zero writes to absent pages do not
allocate storage; zeroing a page releases it when the complete page becomes
zero. Copy operations split ranges at guest-page boundaries and validate the
full 32-bit guest address range using 64-bit arithmetic, including the final
byte at `0xffff_ffff`. Its `memmove` stages the source first to preserve
overlap semantics.

The page store exposes copy/fill/move operations and typed scalar/pointer
read/write helpers, but not borrowed slices or raw guest pointers. Typed reads
copy into aligned `MaybeUninit<T>` storage before initialization, so guest
addresses need not be host-aligned; typed writes serialize only the existing
`SafeWrite` types. Tests cover unaligned values crossing a page boundary and
reject typed accesses that run past the 32-bit guest address space. It has focused unit tests for sparse
zero reads, cross-page copies, zero-page reclamation, overlapping moves, and
32-bit address-boundary validation. These tests have been authored but have
not been executed in this environment.

This is an isolated foundation, not yet a fix for the iPad reservation failure:
`Mem` still owns the old contiguous allocation and its existing slice/pointer
APIs still address that allocation. The next migration must move allocator,
loader, Foundation, graphics, and other consumers onto page-aware operations
before switching `Mem` to `SparsePageStore`. CPU data reads/writes already
flow through the wrapper's `touchHLE_cpu_read/write_u*` callbacks; instruction
fetch also has callback groundwork, so the CPU no longer requires a stable
4 GiB host pointer for ordinary data access.


### Allocator zeroing routed through the copy/fill boundary

The allocation lifecycle in `Mem` now performs its zero-initialization and
zero-on-free work through `fill_guest` rather than directly borrowing
`bytes_at_mut` slices. This covers heap allocation when zero-on-free is
disabled, VM allocation, calloc, valloc, large and ordinary frees, and VM
free. C-string allocation now writes its payload through `copy_to_guest`.

This is an API-boundary migration only: `fill_guest` and `copy_to_guest`
still delegate to the current contiguous backing in `Mem`, so it does not
activate sparse storage or change runtime reservation behavior. It narrows
the allocator's dependency on borrowed slices and gives the later sparse
backing switch a single implementation point for these operations. The
changes have not been compiled or tested in this environment.


Ordinary typed `Mem::read` operations have also been moved off
`ptr_at`: they now copy the exact guest byte range into aligned,
host-owned `MaybeUninit<T>` storage before assuming the value initialized.
This is valid under the existing `SafeRead` contract (all bit patterns for
these types are valid) and removes the guest backing pointer from the normal
scalar/pointer read path. The lower-level pointer APIs remain for call sites
that genuinely require contiguous memory. This change is source-reviewed
only; it has not been compiled or tested.


### Typed writes, memmove, and additional Foundation/libc consumers

`Mem::write` now serializes its existing supported scalar/pointer types
through `copy_to_guest`, rather than borrowing a mutable guest slice and
writing through a guest-derived pointer. The current `SafeWrite` blanket
implementation is restricted to `SafeRead` types (integers, floats, bool,
and guest pointers), so the byte view contains no struct padding. C-style
`Mem::memmove` now stages the source into a fallibly reserved host vector,
then uses the guest copy APIs for source and destination; this preserves
overlap semantics and validates both ranges. Zero-length moves remain no-ops.

Additional call sites have been migrated: NSData file initialization and
length growth use `copy_to_guest` / `fill_guest`; libc pattern memset stages
the pattern and copies each pattern block; libc stdlib output paths for
`realpath`, `wcstombs`, `fcvt`, `mktemp`, and `basename` now use the guest
copy/fill APIs. These are still adapters over the contiguous backing today,
but they remove several more consumer-side slice dependencies.

The borrowed `NSData` conversion helper and its callers, generic C APIs that
require stable guest pointers, retained GLES pointer translation, and other
remaining `bytes_at` / `ptr_at` users still require dedicated migration.
Sparse storage remains inactive. No compiler, unit-test, or iOS build result
is available for these changes.


Guest `memmove` staging is bounded to one guest page (4 KiB) rather than
the full requested length. It copies backwards when the destination overlaps
above the source, and forwards otherwise; both the source and destination
ranges are checked against the 32-bit guest address-space boundary. The
sparse page-store implementation uses the same bounded, overlap-safe strategy,
and its regression test now exercises both overlap directions across several
chunks.

NSData's byte-conversion helper now returns an owned `Vec<u8>` populated via
`copy_from_guest`, rather than exposing a borrowed guest slice. NSString
byte-input initializers likewise decode from owned copies; byte-output paths
for encoded characters and C strings use `copy_to_guest`. Remaining NSString
constant-string registration and a bounded output helper still borrow guest
slices, as do the core C-string accessors in `Mem`; these are explicit
remaining blockers for activating sparse backing.


The remaining `NSString` guest-slice operations have now also been removed:
constant UTF-8/UTF-16 string registration copies bytes into host-owned
vectors, and the shared encoded-string output helper builds a host buffer and
copies only the required output range to guest memory. Within
`ns_string.rs`, no `bytes_at` or `bytes_at_mut` calls remain. The module
still uses scalar `Mem::read/write` and other APIs, which now route through
the copy boundary for typed values.

The legacy `Mem::cstr_at`, `cstr_at_utf8`, and `wcstr_at` methods still
return or derive host-borrowed views backed by contiguous guest memory. New
`cstr_at_owned`, `cstr_at_utf8_owned`, and `wcstr_at_owned` accessors scan in
bounded chunks and return host-owned buffers/strings. The libc `strtok`,
`wcsftime`, selected stdlib string/environment/path functions, and NSString
C-string length path now use the owned variants. The legacy methods remain for
unmigrated callers and must not be removed until the remaining call sites are
converted. The generic pointer APIs and GLES retained-pointer model also
remain unresolved.


## Additional owned-string consumer migration

The following libc consumers now use the owned guest-string accessors instead of borrowing slices from the contiguous guest mapping:

- `stdio`: `fopen` mode parsing, `puts`, and `remove`.
- `posix_io`: path handling in `open`, `rename`, `chdir`, and `truncate`.
- `dirent`: `opendir` path decoding.
- `dlfcn`: library and symbol path/name decoding for `dlopen`, `dlsym`, and `dlclose`.
- `unistd`: path decoding in `access`, `unlink`, and `readlink`.

These are source-level migrations only. Remaining borrowed byte-slice access in stdio/printf, POSIX read/write and pipe paths, GDB, and guest pointers retained by GLES still requires lifetime-aware staging or a dedicated mapping strategy. No Rust compilation or device runtime test has been performed for these changes.


## printf/scanf migration

`src/libc/stdio/printf.rs` now uses owned C and UTF-32 string accessors for formatting and scanning diagnostics/inputs. The `%s` precision path stages only the requested guest bytes through `copy_from_guest`. The output paths in `vasprintf`, `vsnprintf`, `vsprintf`, and `sprintf` assemble host-owned byte vectors and commit them with `copy_to_guest`, rather than holding mutable guest slices. The wide formatting/scanning paths use `wcstr_at_owned`.

This removes the file's direct uses of borrowed `cstr_at`, `cstr_at_utf8`, `wcstr_at`, `bytes_at`, and `bytes_at_mut`. It does not complete the broader stdio migration: POSIX file and pipe read/write still need copy-based I/O, and remaining raw-pointer APIs must be audited separately. Source-only change; compilation and runtime behavior remain unverified.


## POSIX file and pipe I/O staging

`src/libc/posix_io.rs` now stages regular-file reads into host-owned vectors and copies only the bytes read back with `copy_to_guest`. Writes copy guest bytes into an owned vector before passing them to the host file. Pipe reads/writes follow the same model; pipe reads release the pipe borrow before copying the result back into guest memory. `getcwd` now builds a terminated host buffer and uses `copy_to_guest`. The remaining path decode in `truncate` uses the owned UTF-8 accessor.

This removes direct borrowed guest slices from POSIX file/pipe I/O. Allocation sizes still follow the guest-provided `size`, so resource limits and fallible allocation policy remain future hardening work. Source-only; compilation and runtime tests have not been run.


## GDB and Foundation retained-pointer audit

The GDB remote memory packets are already on the copy boundary: packet `m`
uses `Mem::copy_from_guest` into a host-owned vector, and packet `M`
decodes into a host-owned vector before `copy_to_guest`. The `qXfer`
target-description path serves the host-owned static `TARGET_XML` string; it
does not borrow guest memory. The old `get_bytes_fallible` and
`get_bytes_fallible_mut` helpers in `Mem` have no remaining call sites in
`src/gdb.rs` (or the audited GDB implementation) and are legacy borrowed
slice APIs, not a GDB blocker. They should be removed after a repository-wide
reference check, rather than retained as a supposed debugger requirement.

Foundation's `NSData` implementation is more subtle than an ordinary byte
copy. Its host object stores a *guest virtual pointer* and a length. The
`bytes` and `NSMutableData.mutableBytes` methods return that guest pointer
to emulated Objective-C callers; `getBytes:`, `subdataWithRange:`,
`writeToFile:`, descriptions, equality, and conversion helpers access the
contents through guest-memory operations. The host object does not hand a
native host pointer into the backing allocation to Foundation callers. This
means the current NSData code is compatible with a non-contiguous backing only
if every operation that consumes those guest pointers continues to go through
page-aware guest copy/move APIs.

Important ownership/lifetime constraints remain:

- `initWithBytesNoCopy:length:freeWhenDone:` retains the supplied guest
  pointer and may later pass it to `Mem::free`. The sparse migration must
  preserve guest allocator ownership and deallocation semantics; it must not
  reinterpret the guest address as a host allocation.
- `NSData.bytes` and `NSMutableData.mutableBytes` expose guest virtual
  addresses that callers may retain. A page-store migration cannot replace
  these with transient host-vector addresses. Guest pointers must remain
  stable as 32-bit virtual addresses, while reads/writes through them must be
  mediated by the emulator.
- `NSMutableData.appendBytes:` and the range accessors use `Mem::memmove`,
  which is now chunked through copy APIs and handles overlap. This is the
  desired model for sparse backing.
- The current no-copy constructors are used by NSString conversion helpers
  for guest-allocated C-string buffers. Those allocations are autoreleased
  through NSData ownership, so changes to copy/no-copy behavior must preserve
  the existing lifetime contract and avoid double-freeing.

The GDB implementation therefore has no outstanding borrowed-memory blocker
in its packet handlers, while NSData's *guest-pointer API contract* remains a
design constraint rather than a direct native-pointer leak. The generic
`Mem::bytes_at`, `ptr_at`, `unchecked_ptr_at`, and direct CPU/GLES pointer
paths are still the primary blockers to replacing the contiguous backing.
This audit is source-level only; no compiler, test, or device run has been
performed.


### GLES client-array pointers no longer expose guest backing addresses

The GLES pointer-setting bridge now records guest client-array addresses only in
its per-context shadow state. When no array buffer is bound, the native GLES
pointer is set to null rather than a host pointer derived from the contiguous
guest mapping. `glDrawArrays` and the client-array path of `glDrawElements`
already stage the referenced guest ranges into host-owned vectors, install
those temporary pointers for the duration of the native draw, then restore the
native pointer to null. `glGetPointerv` reports the original guest address
from the shadow state when no VBO is bound. VBO offsets continue to be passed
through unchanged.

This removes the final direct `unchecked_ptr_at` call from
`gles_guest.rs` and removes the requirement that native GLES retain a pointer
into the guest memory mapping between draw calls. It is a meaningful sparse
memory boundary improvement, but not a complete GLES proof: every drawing
entry point and every retained pointer state must continue to use the staging
path, and other host APIs may still require contiguous guest storage.

The change has not been compiled or exercised on-device. In particular, test
`glGetPointerv` for all four client arrays, multiple texture-coordinate units,
VBO offsets, and draws with mixed VBO/client-memory arrays before treating this
as runtime-verified.


The reverse `glGetPointerv` bridge no longer attempts to recover a guest
address by subtracting a native pointer from the contiguous backing base. For
client memory, the context shadow entry is authoritative; if no shadow entry
exists, the fallback is null rather than an unsafe reverse mapping. For VBO
state, the native offset is still converted directly to the guest's 32-bit
offset representation. This removes the GLES bridge's remaining call to
`Mem::host_ptr_to_guest_ptr`.


## Follow-up audit: Mach-O loader, VM APIs, allocator, and stack

Source inspection on `hyperhle-ios12-research` confirms the following boundaries:

- `src/mach_o.rs` already stages file-backed segment bytes with `copy_to_guest`. Segment virtual ranges are reserved through `Mem::reserve`; the loader intentionally relies on newly reserved guest memory being zero-filled for the `vmsize - filesize` tail. A sparse backend must therefore make absent pages read as zero and preserve zero semantics for newly reserved pages. Relocations and dyld fixups use typed `Mem::read`/`Mem::write`, so those paths are compatible with a copy-based backend.
- `src/libc/mach/vm_map.rs` implements `vm_allocate` with `Mem::vm_alloc` and writes the guest address through `Mem::write`. `vm_deallocate` calls `Mem::vm_free`. The wrapper tracks the original requested size, while the allocator may round to page boundaries; the sparse migration must preserve this exact deallocation contract and the allocator's range validation.
- `src/libc/sys/mman.rs` implements `mmap`/ `munmap` on top of `vm_alloc`/`vm_free`. File-backed mappings currently load the full requested length through `posix_io::read`; anonymous mappings require `fd == -1`. `munmap` requires an exact base-and-length match in its tracking map. This is a behavioral constraint, not just a storage detail. `mprotect` and `madvise` remain unsupported and are not evidence of page protection support.
- `src/mem.rs` allocation paths already use `fill_guest` for zeroing, `memmove` for realloc copies, and typed/copy APIs for scalar values. The heap and VM allocators track guest virtual ranges independently of host backing. This is a good foundation for sparse storage, but it does not yet activate it.
- `src/stack.rs` constructs the initial stack in a host-owned `Vec<u8>` and commits it with `copy_to_guest`; it does not retain a host pointer into guest memory. The stack is placed at the top of the 32-bit guest address space, so range checks must allow the final guest byte at `0xffff_ffff` without wrapping.
- The remaining contiguous-storage choke points are inside `Mem` itself: `bytes: *mut Bytes`, `Bytes = [u8; 1 << 32]`, `Mem::new`/Drop host allocation, `bytes()`/ `bytes_mut()`, borrowed slice APIs (`bytes_at`, `bytes_at_mut`, `unchecked_bytes_at`, fallible GDB slice accessors), raw pointer APIs (`ptr_at`, `ptr_at_mut`, `unchecked_ptr_at`, `direct_memory_access_ptr`), and `host_ptr_to_guest_ptr`. The CPU direct pointer path was already disconnected in earlier work, but the public compatibility method remains and must be checked for any callers before removal.
- Borrowed string accessors `cstr_at` and `wcstr_at` still produce slices/strings tied to the contiguous backing. Their owned counterparts exist, and call sites should be audited and migrated before removing the borrowed versions. `cstr_at_utf8` also returns borrowed data and must be included in that audit.
- No storage switch is made by this audit. In particular, `reserve` must remain a virtual-address reservation operation distinct from `vm_alloc`'s zero-initializing allocation semantics; the sparse page store must define how reserved-but-unmaterialized pages behave.


## Follow-up migration: libc stdio, hostname, networking buffers

The following guest-memory borrowed-slice call sites were migrated to owned host buffers or explicit copy APIs:

- `stdio::fread` copies ungetc pushback bytes with `copy_to_guest`.
- `stdio::fwrite` stages stdout/stderr input with `copy_from_guest` before host I/O.
- `unistd::gethostname` writes its result through `copy_to_guest`.
- `netdb::getaddrinfo` and `gethostbyname` now decode service/name strings with the owned UTF-8 accessor; hostent address/name fields are populated with `copy_to_guest` and `fill_guest`.
- `arpa/inet` parses input strings with the owned UTF-8 accessor and writes `inet_ntop` output through `copy_to_guest`.
- `sys/socket` now stages recvfrom/recv buffers in host-owned vectors and copies received bytes back after the socket operation; send/sendto stage guest input before host networking calls. Partial sockaddr writes also use `copy_to_guest`.

A source-level recheck found no remaining borrowed guest slice/string accessor calls in these five migrated files. This is not a full repository-wide proof: remaining libc and framework files still need inspection, and no compiler or iOS runtime test was run. Buffer lengths still follow existing API assumptions; broader hostile-length/resource-limit hardening is separate work.


## Follow-up migration: Core Graphics guest pixel buffers

- `CGDataProviderCreateSequential` now copies callback-produced chunks into owned vectors with `copy_from_guest`; provider construction writes through `copy_to_guest`.
- The Core Graphics data-provider host interface now returns owned `Vec<u8>` data instead of borrowed slices into guest memory. Guest-backed providers and CFData are copied with `copy_from_guest`; image-backed providers clone their host pixel vector. PNG/JPEG image constructors consume this owned buffer.
- `CGDataProviderCopyData` stages image pixels through `copy_to_guest`.
- `CGBitmapContextCreateImage` copies guest pixel rows into a host-owned vector before conversion.
- `CGBitmapContextDrawer` now works on a host-owned pixel vector and writes it back through `copy_to_guest` on drop. Empty pixel buffers skip writeback. This preserves the previous scoped mutable-borrow lifetime while avoiding a borrowed host slice into guest storage.
- `CGLayerCreateWithContext` clears its guest pixel allocation through `fill_guest`.
- The reviewed Core Graphics files no longer need `bytes_at` / `bytes_at_mut` for these pixel operations. These changes have not been compiled or runtime-tested; the Drop-based bitmap writeback in particular needs compiler and rendering validation.

### Additional libc owned-buffer migrations

A further source audit found remaining borrowed guest-memory access in several
libc helpers. These call sites now use owned guest copies:

- `time.rs`: `strptime`, `strftime` diagnostics use owned UTF-8 strings;
  `strftime` builds its output including the NUL terminator in a host vector
  and commits it with `copy_to_guest`.
- `glob.rs`: the pattern is decoded into an owned UTF-8 string, matched
  directory-entry names are copied with `cstr_at_owned`, and assembled path
  buffers are written with `copy_to_guest`.
- `sysctl.rs`, `semaphore.rs`, `fnmatch.rs`, `errno.rs`, and `clocale.rs`:
  guest C strings are decoded/copied into owned host strings or byte vectors
  before lookup, matching, logging, or locale updates.
- `crypto.rs`: CommonCrypto digest, HMAC, SHA-256 update, and AES paths stage
  guest input in host-owned vectors and commit digest/ciphertext output with
  `copy_to_guest`. The public ABI and digest/cipher behavior are intended to
  remain unchanged.

A follow-up scan of these migrated files found no remaining direct calls to
`bytes_at`, `bytes_at_mut`, `cstr_at`, or `cstr_at_utf8`. Selected UIKit entry
points and the top-level Foundation/Core Foundation/UIKit framework files
were also scanned and showed no direct calls to those legacy accessors. This
is a targeted source audit, not proof that all 329 Rust source files are free
of legacy accessors. The remaining `Mem` compatibility APIs and their
unreviewed callers still block activation of sparse backing.

These changes are source-level only. Compilation, unit tests, crypto test
vectors, libc behavior, and iOS device runtime remain unverified.

- `stdlib/qsort.rs`: element swaps no longer borrow the entire guest array as
  a mutable host slice. Each swap stages one element, shifts the other with
  `Mem::memmove`, and writes the staged element back with `copy_to_guest`.

### Additional Foundation serialization and XML migrations

- `ns_property_list_serialization.rs`: plist binary output and NSData-backed
  input are staged through `copy_to_guest` / `copy_from_guest`.
- `ns_keyed_archiver.rs` and `ns_keyed_unarchiver.rs`: encoded plist data,
  decoded NSData input, and temporary byte buffers now use owned vectors
  with guest copy APIs.
- `ns_xml_parser.rs`: XML input is copied using the NSData length into a
  host-owned vector; diagnostics decode only that bounded input instead of
  scanning the guest pointer as an unbounded C string.

A follow-up source scan found no direct legacy slice or borrowed-string
accessor calls in these four files. No build or parser/serialization runtime
validation has been performed.

- `ns_invocation.rs`, `ns_method_signature.rs`, and `ns_object.rs`:
  Objective-C method type encodings used by invocation/signature setup and
  diagnostics are now copied into owned UTF-8 strings.

- `cf_url.rs`: `CFURLCreateFromFileSystemRepresentation` now stages the
  bounded filesystem path buffer before locating its NUL terminator; the
  original guest pointer is still passed to NSString's copying initializer.

### Objective-C runtime metadata strings

- `objc/methods.rs`, `objc/properties.rs`, and `objc/classes.rs` now decode
  Objective-C type encodings, class names, selector metadata, and property
  names through owned UTF-8 guest-string copies. This removes another group
  of borrowed C-string dependencies from runtime registration paths.
- `objc/classes.rs` now returns an owned protocol name from its helper and
  passes owned class names by reference to lookup APIs, keeping lifetimes
  independent of guest memory.

- `libc/sys/mount.rs`: `statfs` path validation and diagnostics now use
  owned UTF-8 guest strings.

### OpenAL host-pointer isolation

`frameworks/openal.rs` no longer passes guest-backed host pointers to
OpenAL for the reviewed paths:

- Device/procedure/enum/extension names and diagnostic strings use owned
  guest C-string copies.
- `alcCreateContext` stages the NULL-terminated attribute list in a
  host-owned `ALCint` vector for the duration of context creation.
- `alBufferData` stages sample bytes into a host-owned vector whose lifetime
  covers the host OpenAL call.
- Listener/source scalar outputs use local host values and explicit guest
  writes. Vector inputs/outputs, source and buffer ID arrays, and queue
  operations use typed host-owned vectors with explicit copy-in/copyback.
- Listener vector lengths are parameter-aware (including six-value
  orientation); source vector lengths are parameter-aware for position,
  velocity, and direction.

A source scan of `frameworks/openal.rs` now finds no direct `ptr_at`,
`ptr_at_mut`, `bytes_at`, `bytes_at_mut`, or borrowed `cstr_at_utf8` calls.
This remains uncompiled and untested; verify audio initialization, source
generation/deletion, listener/source properties, queue/unqueue, and buffer
uploads on device before considering the bridge validated.

### AudioToolbox host-buffer staging

- `audio_file.rs`: callback-loaded file bytes are copied from guest memory;
  file byte reads and compressed packet reads now fill host vectors and copy
  only the returned data back into guest memory.
- `audio_queue.rs`: magic cookies and queued compressed samples are staged
  into owned vectors; the shared decoder no longer borrows a guest slice.
- `audio_services.rs`: system-sound sample data is copied into guest memory
  through `copy_to_guest` before passing through the shared decoder.
- `audio_session.rs`: property diagnostics use bounded copy-out buffers
  instead of borrowed guest slices.

Follow-up scans of these four AudioToolbox files found no direct legacy
slice/pointer accessor calls. AudioToolbox queueing, compressed codecs,
callback file reads, and actual iOS audio playback still require compile and
device validation.

- `avfoundation/av_audio_player.rs`: `AVAudioPlayer initWithData:` now
  stages NSData contents into an owned byte vector before audio-file parsing.

- `uikit/ui_nib.rs`: nib-format detection now copies only the bounded
  ten-byte magic prefix from NSData instead of borrowing a guest slice.

- `core_animation/composition.rs`: CGContext-backed CALayer texture updates
  now stage the pixel buffer into a host-owned vector before GLES upload.

### Additional late-stage borrowed-string and slice migrations

- `system_configuration/sc_network_reachability.rs`: hostname matching and
  diagnostics now use one owned UTF-8 copy.
- `environment.rs`: environment-variable values are copied into owned
  strings before assembling the host `envp` list.
- `environment/airplay_sdk.rs`: SDK string comparisons use owned strings;
  the code section used for the game-specific hash is copied before hashing.
- `objc/selectors.rs`: selector names are now owned strings, including the
  `SEL` display helper, binary selector registration, and `sel_registerName`.
  The Objective-C method diagnostic caller was adjusted for the owned result.
- `libc/posix_io/stat.rs` and `statvfs.rs`: path diagnostics and `mkdir`
  path handling use owned UTF-8 strings.

These changes reduce borrowed guest-string use in runtime, loader,
environment, and POSIX diagnostics. The central `Mem` backing is still
contiguous: `copy_from_guest`, `copy_to_guest`, and `fill_guest` still
delegate to the 4 GiB array, while `bytes_at*`, `ptr_at*`, and
`get_bytes_fallible*` remain legacy contiguous-memory interfaces. Do not
switch `Mem` to `SparsePageStore` until every remaining caller of those
interfaces is either migrated or deliberately supported by a separate
staging/pinning design.

### First `Mem` backing abstraction step

`Mem` now stores a private `MemoryBacking` enum with `Contiguous` and
`Sparse` variants. The production `Mem::new()` constructor still selects the
existing contiguous mapping, so this commit does not yet change the runtime
allocation behavior or fix the iOS 12 4 GiB reservation failure.

The copy/fill primitives (`copy_from_guest`, `copy_to_guest`, and
`fill_guest`) now dispatch through the backing enum. A test-only
`new_sparse_for_tests()` constructor exercises the real `Mem` API against
`SparsePageStore`, including unaligned scalar reads/writes across page
boundaries, null-segment checks, C and UTF-32 strings crossing page
boundaries, overlapping memmove, heap allocation, and zero-on-free.

Legacy borrowed-slice and raw-pointer APIs still require the contiguous
variant and deliberately panic if reached with sparse backing. This is a
guardrail, not a compatibility solution: before enabling sparse backing in
the application, all such call paths must be removed or redesigned. The
contiguous backend remains the only production-selected backend pending
that audit and device/compiler validation.


### Sparse VM allocator integration test

- Added a Mem-level sparse test covering reserve, exact-address vm_alloc, and vm_free.
- The test checks that reserving an unmaterialized range does not allocate backing pages, reserved memory reads as zero, a non-zero write materializes a page, and vm_free zeroes the released range and allows the sparse page to be reclaimed.
- This is a source-level test addition only; it has not been compiled or run.

### Targeted legacy-accessor recheck

The following high-risk runtime paths were fetched from hyperhle-ios12-research and inspected for direct uses of the legacy contiguous-memory accessors (bytes_at*, ptr_at*, get_bytes_fallible*, direct_memory_access_ptr, host_ptr_to_guest_ptr, and borrowed C-string accessors):

- GDB, dyld, Mach-O, stack, Mach VM mapping, ptrace, and memory allocator integration.
- NSData and CFData, Objective-C objects/messages/classes/blocks.
- EAGL and GLES guest dispatch, native GLES adapters, and GLES utilities.
- UIKit image, graphics, view, WebView, pasteboard, and touch paths.
- AVFoundation audio player/session and AudioToolbox audio-unit, extended-audio-file, and component paths.
- Core Animation layer/composition and Core Graphics image/bitmap paths.
- Selected libc allocation, character, signal, DNS-SD, interface, setjmp, and libkern helpers.

No direct calls matching those legacy accessor names were found in the reviewed files. This is a targeted sample, not a repository-wide proof: 329 Rust source files are present in the branch, and a complete call-site inventory is still required before removing the legacy APIs or enabling sparse backing in production.


### Expanded subsystem source audit (follow-up)

A further set of branch-head files was fetched and checked for direct calls to the legacy contiguous-memory accessors (`bytes_at`, `bytes_at_mut`, `unchecked_bytes_at`, `ptr_at`, `ptr_at_mut`, `unchecked_ptr_at`, `get_bytes_fallible`, `get_bytes_fallible_mut`, `direct_memory_access_ptr`, `host_ptr_to_guest_ptr`, `cstr_at`, and `cstr_at_utf8`). The inspected groups included:

- Core Foundation sockets, streams, arrays, dictionaries, strings, URLs, bundles, preferences, allocators, numbers, and run-loop support; Foundation data, file handles, URL connections, strings, URLs, bundles, keyed archiving, invocation, method signatures, and Objective-C runtime support.
- Objective-C ARC, blocks, classes, messages, objects, properties, synchronization, and exception handling.
- UIKit events, responders, application, nibs, image picker, view controllers, navigation controllers, and tab controllers.
- Media Player entity/library/collection/playlist/movie-player paths; AudioToolbox audio-file, audio-queue, and audio-services paths; audio codecs/backends, image wrappers, and font support.
- Mach VM mapping, ARM task/thread APIs, ptrace, uio, Mach messages, thread information, and port handling.
- Executable loading, bundle setup, dyld, stack construction, environment, AirPlay SDK, and GDB support.

No live direct calls to those legacy accessor APIs were found in these inspected files. One commented-out stack debug example still named the borrowed UTF-8 accessor; it has been updated to show `cstr_at_utf8_owned`. The check remains a targeted audit of inspected files, not an exhaustive repository-wide proof: the branch contains 329 Rust source files. Keep production on contiguous backing until a complete call-site inventory, plus the retained-pointer lifetime review and compile/runtime validation, is finished.


### Partial-page zeroing regression test

- Added a sparse-page test that writes a full non-zero page, zeroes only an interior range, verifies that bytes on both sides remain unchanged, and confirms the backing page is retained.
- The same test then zeroes the complete page and verifies that the sparse backing releases it.
- This covers the partial-free/partial-zero behavior needed when `vm_free` or heap cleanup touches only part of a materialized sparse page. The test has not been compiled or run.

### Networking, motion, notifications, and WebView follow-up audit

A further branch-head pass inspected the following files for direct uses of the legacy contiguous-memory accessors listed above:

- CFNetwork HTTP message support.
- Core Location and Core Motion.
- Foundation notification objects and notification-center delivery.
- UIKit accelerometer and local-notification support.
- UIKit WebView and its HTML bridge, URL cache, URL connection, and Foundation/Core Foundation stream implementations.
- UIKit event and touch implementations.

No matching live direct accessor calls were found in these files. This pass is still a name-based, targeted source audit: it does not prove that no guest pointer is retained through another API shape, nor does it replace a complete repository-wide inventory and lifetime analysis. Production `Mem::new()` therefore remains on contiguous backing.

### Core Animation and UIKit controls/controller follow-up audit

The next source pass inspected these branch-head files for direct legacy `Mem` accessor calls:

- Core Animation animation, display-link, EAGL-layer, media-timing, scroll-layer, transaction, and transform support; Core Graphics layer support.
- UIKit button, segmented-control, slider, switch, and text-field implementations.
- UIKit table-view and text-view implementations, windows, base view controllers, navigation controllers, and tab-bar controllers.

No direct calls to the legacy accessor names were found in these files. A secondary textual scan of the larger animation, table/text view, and controller files also found no `GuestUSize`/`GuestPtr`, raw-pointer conversion, `from_raw_parts`, or `transmute` references. This narrows the likely guest-memory exposure in these wrappers, but it is not a proof of pointer safety: Objective-C object state and indirect helper calls still require a full call-graph and retained-lifetime review. Production backing remains contiguous.

### mGBA direct-pointer bypass removal

The CPU wrapper previously retained an optional C-side fast path for guest data accesses (`data_base`, `data_floor`, and `direct_data`). The current Rust constructor always passed a null pointer, so the path was dormant, but it remained an unnecessary way to bypass guest-memory callbacks. The path has now been removed from `lib.c` and `wrapper.h`; all mGBA data loads/stores use `touchHLE_cpu_read_*` / `touchHLE_cpu_write_*` callbacks. The C constructor and Rust FFI no longer accept the obsolete direct-memory pointer or null-page count, and the unused fetch-region setter has been removed. The public Rust `Cpu::new(Option<&mut Mem>)` signature is retained for source compatibility, but its legacy argument is ignored. Instruction fetch continues to use the callbacks installed for each `run_or_step`; a static placeholder remains only for mGBA's reset-time prefetch.

The former `direct_data_access` CPU test is now named `callback_data_access`; its existing assertions exercise unaligned callback reads/writes and invalid-address reporting. This is a source-level change only: no C/Rust compilation or runtime test has been performed in this environment. The contiguous production `Mem` backend is unchanged, so this does not yet fix the iOS 12 4 GiB reservation failure or enable sparse backing.

### Removal of obsolete contiguous-pointer escape hatches

After the mGBA bypass was removed, a second pass found two remaining public `Mem` escape hatches that only made sense for a single contiguous 4 GiB host mapping: `direct_memory_access_ptr()` and `host_ptr_to_guest_ptr()`. Both methods have now been removed. The former had no remaining caller in the migrated CPU path; the latter was not used by the current GLES guest-pointer shadow-state implementation. This prevents new integrations from depending on obtaining or reverse-mapping a raw host pointer to guest storage.

Borrowed-slice APIs (`bytes_at*`, `get_bytes_fallible*`, `ptr_at*`, and borrowed C-string accessors) remain in `Mem` for now. They cannot be implemented safely over sparse pages as a single borrowed slice, so they must be retired or migrated after a complete call-site audit. The GDB memory transfer path already uses `copy_from_guest` / `copy_to_guest`; GLES client-array staging also uses owned buffers and guest copy APIs. No build or runtime validation has been performed.

### Retained-pointer lifetime review: Objective-C and GLES

A focused lifetime review of the Objective-C runtime and GLES pointer state found these distinctions:

- Objective-C selector (`SEL`), method IMP, method type-encoding, block descriptor/helper, and byref forwarding values are represented as guest-address wrappers (`ConstPtr`, `GuestFunction`, or integer guest addresses). The runtime copies selector/type strings into host-owned `String` values when it needs to retain textual metadata. These are guest addresses, not host pointers into the guest mapping.
- `EAGLContextHostObject::client_array_pointers` stores `ConstVoidPtr` guest addresses plus array metadata and the captured VBO binding. It does not retain a host pointer into guest memory.
- GLES draw wrappers copy enabled client arrays into temporary host-owned `Vec<u8>` buffers, install those pointers only for the native draw, then restore the guest pointer state (represented natively as null for client-memory arrays) before the staging vectors are dropped. `glGetPointerv` uses the guest shadow state instead of reverse-mapping a host pointer.
- `EAGLContextHostObject::mapped_buffers` intentionally retains a pair of a guest allocation address and a native GL mapped-buffer pointer until `glUnmapBufferOES`. The raw pointer belongs to the host GL buffer mapping, not to guest memory; guest edits are copied to the host mapping before it is unmapped and the guest allocation is freed.

This is a targeted review of the named structures and paths, not a whole-program proof. It does not authorize enabling sparse backing. In particular, all remaining `Mem` borrowed-slice and pointer-producing call sites still need a complete inventory and must be eliminated or replaced with scoped staging before `Mem::new()` can select sparse storage.

### CFNetwork, Core Animation, UIKit, and NSData accessor audit

A focused source pass inspected the following branch-head files for calls to the legacy borrowed-slice, borrowed-string, and raw-pointer Mem accessors (bytes_at*, get_bytes_fallible*, ptr_at*, unchecked_ptr_at, borrowed C-string accessors, and the removed contiguous-pointer escape hatches):

- CFNetwork base and HTTP-message implementations.
- Core Animation layer and EAGL-layer implementations.
- UIKit image, graphics, and view implementations.
- Foundation NSData.

No calls to those legacy accessor APIs were found in the inspected files. In NSData, guest byte movement uses copy_from_guest, copy_to_guest, and fill_guest at the inspected call sites. This is compatible with sparse storage for those transfers because the host-side data is staged or copied through the backing abstraction rather than exposed as a borrowed contiguous guest slice.

This is a targeted name-based source audit, not a complete pointer-lifetime proof. It does not cover every UIKit/Foundation implementation, indirect helper paths, or retained pointers encoded through other APIs. No compile or runtime validation was performed. Production Mem::new() remains contiguous, and sparse backing must not be enabled on the basis of this pass alone.

### Core Foundation data/string and serialization follow-up audit

A further targeted pass checked Core Foundation CFData and CFString, Foundation NSCoder, NSInvocation, property-list serialization, keyed archiving/unarchiving, and UIKit nib loading for direct calls to the legacy borrowed-slice, borrowed-string, or raw-pointer Mem accessors. No matching calls were found in these eight files.

This result is limited to the accessor names scanned and the listed files. It does not establish that every pointer passed through these frameworks has a safe retained lifetime, and it is not a substitute for reviewing indirect helpers or the full serialization call graph. No build or runtime tests were performed; production Mem::new() remains contiguous.

### Core Foundation collections, URL/stream, and bundle follow-up audit

A targeted scan of Core Foundation CFArray, CFDictionary, CFURL, CFBundle, CFStream, and CFRunLoop, plus Foundation NSXMLParser and NSBundle, found no direct calls to the legacy borrowed-slice, borrowed-string, or raw-pointer Mem accessor APIs. The scan covered the same accessor-name set used in the preceding framework passes.

This is only a direct-call scan of the listed files. It does not establish the safety of opaque guest pointers stored in framework objects or of indirect calls into other modules. No compilation or runtime validation was performed, and production Mem::new() remains on contiguous backing.

### Remaining Core Foundation utility wrappers audit

A further direct-call scan covered CFAllocator, CFDateFormatter, CFLocale, CFNumber, CFPreferences, CFSocket, CFType, and CFUUID. None of these inspected files calls the legacy borrowed-slice, borrowed-string, or raw-pointer Mem accessor APIs.

As with the preceding scans, this is not a whole-program proof and does not cover indirect pointer retention or every helper those wrappers may call. No build or runtime tests were run. The runtime continues to construct contiguous Mem backing.

### Foundation URL/file and collection wrappers audit

A direct-call scan of Foundation NSURL, NSURLCache, NSURLConnection, NSURLRequest, NSStream, NSFileHandle, NSFileManager, NSString, NSArray, and NSDictionary found no calls to the legacy borrowed-slice, borrowed-string, or raw-pointer Mem accessors (including the removed contiguous-pointer escape hatches).

### UIKit interaction, WebView, and table/text view audit

A direct-call scan of UIPasteboard, UIEvent, UITouch, UIResponder, UIApplication, UIViewController, UIWebView and its HTML helper, UITextView, and UITableView likewise found no direct calls to those legacy Mem accessors.

### UIKit controls and common view classes audit

UIAlertView, UIActionSheet, UIControl and its button/segmented-control/slider/switch/text-field implementations, UIImageView, and UILabel were scanned for the same legacy accessor calls. No direct matches were found.

### AudioToolbox and AVFoundation audio wrapper audit

AudioToolbox AudioComponents, AudioFile, AudioQueue, AudioServices, AudioSession, AudioUnit, ExtendedAudioFile, AVAudioPlayer, AVAudioSession, and CoreAudioTypes were scanned for the same legacy accessor calls. No direct matches were found.

These results are source-level direct-call scans of the listed files, not proof that every opaque pointer or callback lifetime is safe for sparse memory. They do not cover indirect helper paths or all framework files. No compilation or runtime validation was performed. Production Mem::new() remains contiguous; these scans alone do not justify enabling sparse backing.

### GameKit, StoreKit, MediaPlayer, and remaining UIKit view audit

GameKit GKLeaderboard, GKLocalPlayer, and GKScore; StoreKit SKPaymentQueue and SKProduct; MediaPlayer entity, collection, library, picker, playlist, query, movie-player, and music-player wrappers; and UIKit navigation bar, page control, picker view, scroll view, table-view cell, toolbar, and window implementations were scanned for direct calls to the legacy borrowed-slice, borrowed-string, and raw-pointer Mem accessors. No direct matches were found in these inspected files.

This remains a name-based direct-call audit. It does not establish safety of retained opaque guest addresses or indirect calls into helpers, and no compilation or runtime validation was performed. Production Mem::new() remains contiguous.

### Runtime, loader, filesystem, image, and debugger top-level audit

The top-level runtime/loader support files stack, dyld, bundle, fs, fs/bundle, image, font, window, debug, and GDB were scanned for direct calls to the legacy borrowed-slice, borrowed-string, and raw-pointer Mem accessors. No direct matches were found in these inspected files.

This scan is limited to direct uses of the named Mem methods in the listed files; it does not establish the absence of pointer retention through other abstractions. No build or runtime tests were run. Production Mem::new() remains contiguous.


### Guest boolean decoding safety correction

A review of the generic scalar read path found that `bool` had been marked
`SafeRead` on the assumption that guest values are always canonical 0 or 1.
That assumption is not a Rust validity guarantee: constructing a Rust
`bool` from any other byte is undefined behavior. Guest memory must be treated
as untrusted, even when the guest ABI normally emits canonical booleans.

`SafeRead` now provides a byte-decoding hook. Its default implementation
retains the existing bit-preserving behavior for integer, floating-point, and
guest-pointer types whose bit patterns are all valid; the `bool`
implementation normalizes any non-zero guest byte to `true`. Both contiguous
and sparse scalar-read paths use the hook. Regression tests cover non-canonical
`0xff` and canonical zero values in sparse memory.

This is a source-level safety correction. No Rust compilation or device
runtime test has been performed here. The production constructor still selects
contiguous backing, and the iOS 12 4 GiB reservation failure remains unresolved.


### libc-wide direct Mem accessor inventory

A fresh pass fetched and scanned all 73 Rust files under `src/libc/` on
`hyperhle-ios12-research`. The scan searched for direct calls to the legacy
borrowed-slice, borrowed-C-string, raw-pointer, and removed contiguous-pointer
escape-hatch APIs. No direct matches were found in this libc file set.

This result complements the earlier focused migration checks in libc string,
stdio, POSIX I/O, networking, Mach-O, and mmap wrappers. It is still a
name-based direct-call scan: it does not prove that all raw pointer conversions,
FFI output buffers, callback lifetimes, or helper aliases are safe. In
particular, the scan does not treat every use of `Mem::read`/`Mem::write`
as suspicious; these are scalar/typed copies through host-owned aligned
storage, and their type safety depends on the `SafeRead`/`SafeWrite`
contracts.

### Objective-C, GLES, and CPU bridge follow-up

A focused pass over the Objective-C runtime modules (classes, objects,
selectors, methods, properties, blocks, exceptions, messages, and
synchronization) and the OpenGL ES guest/EAGL modules found no direct calls to
the legacy borrowed-slice, borrowed-string, or raw-pointer Mem accessors.

The GLES guest bridge's reviewed data paths use owned staging vectors for
guest arrays and buffer data, and copy results back through `copy_to_guest`.
The EAGL renderbuffer readback path passes a host-owned `Vec<u8>` buffer to
the native GL call; it does not expose a pointer into guest memory. The
existing retained client-array and mapped-buffer state still requires its
separate lifetime rules documented in the GLES audit above.

The CPU bridge passes a temporary `*mut Mem` host pointer into the mGBA
wrapper for the duration of `run_or_step`; its instruction/data callbacks
re-enter Rust and use typed `Mem::read`/`Mem::write` operations. This is
a host object pointer, not a guest address, and its validity depends on the
synchronous wrapper call not retaining it after return. The register pointers
returned by the mGBA wrapper are also host pointers into wrapper-owned CPU
state, not pointers into guest memory.

These checks are limited to the inspected modules and call paths. They are
not a whole-program unsafe-code audit, do not establish every FFI callback
contract, and have not been compiler- or device-validated. Production
`Mem::new()` remains contiguous; sparse backing is not enabled.

## FFI, callback, and retained-address follow-up

A focused source review covered `src/libc/pthread/{thread,key}.rs`, `src/libc/{signal,setjmp}.rs`, `src/objc/{blocks,objects,properties}.rs`, `src/frameworks/core_foundation/cf_stream.rs`, `src/frameworks/foundation/ns_stream.rs`, and the AudioQueue/AudioUnit implementations.

- The reviewed pthread-specific-data map stores `MutVoidPtr` guest addresses keyed by guest thread ID; it does not store host pointers into guest memory. pthread start routines and TLS destructors are represented as `GuestFunction` values and invoked through the guest-call machinery.
- Objective-C block copy/dispose helpers retain guest virtual addresses and copy block/byref payloads through `Mem`. The object registry's `borrow_mut` uses a short-lived raw-pointer reborrow to descend superclass host objects; this is a host-object aliasing pattern, not a guest-memory pointer escape. It remains an unsafe site that should be revisited under Miri or a focused aliasing review where feasible.
- AudioQueue stores callback functions as `GuestFunction` and user-data values as guest `MutVoidPtr`. AudioUnit similarly stores the guest render-callback structure by value, including its guest refcon, then invokes it with guest-allocated timestamp and buffer-list structures. No host pointer into guest backing is retained by these callback records.
- `CFReadStreamRead` forwards a guest address synchronously to the Foundation stream implementation. The reviewed CF/NS stream wrappers do not retain a borrowed host slice or host pointer to guest storage.
- The IMA4 decoder's `from_raw_parts` use views a local, fixed-size `[i16; 64]` stack array as 128 bytes and immediately copies it into an owned output vector. Its pointer does not escape the call.
- `signal.rs` currently logs and ignores signal registration/masking; it does not retain handler pointers. `setjmp.rs` serializes guest ARM register values into a packed guest structure; no host stack or host-memory pointer is stored in the jump buffer. The existing documented cross-host-stack restrictions still apply.
- Fixed a concrete pthread validation typo: `pthread_attr_getstacksize` was checking the thread-object magic instead of the attribute-object magic. It now validates `MAGIC_ATTR` before reading the attribute.

This is a targeted source review, not a complete proof over every FFI boundary. It does not establish that all callbacks are semantically correct or that guest buffers remain valid across every reentrant callback. In particular, callback reentrancy and object destruction while callbacks are in flight still need runtime coverage. No compiler, unit-test, or device validation was available during this review.

## Sparse write failure atomicity follow-up

The initial sparse write implementation could allocate pages as it traversed a range. If a later page allocation failed, earlier pages might already contain modified guest bytes. The copy/fill/memmove paths have now been changed to preflight allocations:

- `copy_to_guest` identifies pages that need non-zero storage, allocates all missing page buffers into temporary host-owned storage, reserves the page map, and only then inserts pages and copies bytes. A failed allocation leaves guest bytes and the allocated-page set unchanged (HashMap capacity may have grown).
- Non-zero `fill_guest` reserves every page in the target range before changing any bytes. Zero fills allocate no missing pages and can release fully zero pages.
- `memmove` first scans the source in page-sized chunks and gathers the destination pages that may need non-zero storage. It reserves those pages before performing the overlap-aware copy pass, keeping staging memory bounded to one page. Allocation failure during preflight leaves guest contents unchanged.
- The allocation preflight itself uses fallible vector and map reservations. The page vectors are fully allocated before insertion, so an allocation failure cannot leave a partially allocated guest range.

The FFI follow-up also checked the guest-pointer retention model in `pthread_key_t` TLS maps, `mmap` allocation bookkeeping, Objective-C block helpers, and AudioUnit render-callback setup. The reviewed state retains guest addresses/function tokens rather than host pointers into guest memory. AudioUnit render buffers are allocated in guest memory for the duration of the guest callback; this review did not validate callback reentrancy or all error paths.

These are source-level changes and inspection only. No allocator-failure injection test, Rust compilation, unit-test run, or device build has been performed. Sparse backing remains test-only and is not enabled in production.

## Guest allocator arithmetic and libc error-path follow-up

A focused review of `src/mem/allocator.rs`, `src/mem.rs`, `src/libc/stdlib.rs`, `src/libc/sys/mman.rs`, and `src/libc/errno.rs` found unchecked size-rounding paths:

- Heap allocation alignment used ordinary `u32` addition and could overflow for very large requests. Alignment now uses checked arithmetic and returns `None` on overflow.
- VM allocation rounded sizes with `next_multiple_of`, which could panic for zero or overflowing sizes. It now rejects zero and uses checked page-rounding, returning `VMAllocError::NoSpace` when rounding cannot be represented.
- `valloc` now rejects zero and uses the checked heap alignment helper.
- `calloc` previously unwrapped `count * size`; it now returns a null guest pointer and sets `EOVERFLOW` on multiplication overflow.
- Added the Darwin `ENOMEM` errno constant and strerror text.
- `mmap` now rejects zero-length and non-zero-offset requests with `EINVAL`, returns null with `ENOMEM` when VM allocation fails, and reports `EINVAL` for a failed `MAP_FIXED` request rather than unwrapping the allocator error.
- Added allocator unit tests for zero-size VM allocations and heap/VM rounding overflow.

Remaining allocator concerns: `munmap` still asserts that the supplied address and length exactly match a tracked mapping rather than returning a POSIX error for invalid or partial ranges; file-backed `mmap` still has assertion-based error handling for seek/read failures. Heap growth still contains panic-based exhaustion handling. These are separate compatibility/error-path tasks.

No Rust compiler or test runner was available in this environment. The new tests are committed but have not been executed. This remains a source-level change only; production memory backing remains contiguous.

## mmap/munmap range validation and address-space-end follow-up

- `mmap` bookkeeping now records the page-rounded mapped extent, matching the VM allocator rather than only the requested byte count.
- `munmap` rejects zero length, unaligned addresses, page-rounding overflow, and ranges extending beyond the 32-bit guest address space with `EINVAL`.
- Before changing mappings, `munmap` verifies that the entire rounded range is covered by tracked mmap regions. Invalid or partially unmapped ranges return `-1` without modifying allocator state.
- Valid partial unmaps and ranges spanning adjacent mappings split the tracked mapping records around the removed interval, then release the VM range.
- Allocator adjacency checks now use checked end-byte arithmetic. This avoids wrapping `last_byte + 1` when a mapping ends at guest address `0xffff_ffff`.
- Chunk overlap detection uses widened arithmetic for the exclusive end address.
- Added regression tests for merging adjacent chunks at the top of the guest address space and deallocating/reallocating the final guest page.

Remaining issues: file-backed `mmap` still asserts on invalid descriptors, seek failures, short reads, and anonymous-map descriptor mismatches. Mach `vm_allocate`/`vm_deallocate` still use assertion-based validation. The allocator's general heap-growth path still panics on exhaustion, and malloc-family C entry points do not yet consistently translate exhaustion into NULL/`ENOMEM`.

These changes have not been compiled or run. The tests are source-level additions only.

### mmap failure cleanup

The file-backed and anonymous `mmap` paths were hardened after the range-validation pass:

- The rounded mapping length is computed before allocation and rejected with `EINVAL` if it cannot be represented.
- An anonymous mapping with an fd other than `-1` releases the just-created VM range and returns NULL/`EINVAL`.
- A failed file seek releases the VM range and returns NULL, preserving the seek errno (falling back to `EBADF` if none was set).
- A failed file read releases the VM range and returns NULL, preserving its errno (falling back to `EIO`).
- Short file reads no longer assert. The unfilled tail remains zero because `vm_alloc` zeroes the page-rounded mapping before reading.

This removes several guest-triggerable panic paths and avoids leaking a VM allocation when file mapping setup fails. It does not implement nonzero mmap offsets or full POSIX protection/flag semantics.

## Mach VM guest-error handling follow-up

The Mach VM entry points no longer use assertions or `unwrap()` for ordinary guest-controlled allocation failures:

- `vm_allocate` validates the target task, nonzero size, supported flags, and fixed-address page alignment. It rounds the requested extent to the guest page size with checked arithmetic, returns Mach errors for unavailable addresses or exhausted VM space, and records the rounded extent actually owned by the VM allocator.
- `vm_deallocate` validates the target task, nonzero size, page alignment, checked rounded length, and the 32-bit guest address-space boundary. It verifies complete coverage by tracked Mach VM allocations before changing state.
- Partial deallocation and ranges spanning adjacent tracked allocations split the remaining allocation records, then release the validated guest range. Invalid or partially uncovered requests leave both bookkeeping and guest VM state unchanged.
- The implementation uses `KERN_INVALID_TASK` (16), `KERN_INVALID_ARGUMENT` (4), `KERN_INVALID_ADDRESS` (1), and `KERN_NO_SPACE` (3) for the corresponding error classes.

This is a source-level change only; it has not been compiled or exercised on-device. It does not address the separate 4 GiB contiguous-memory reservation failure: production `Mem::new()` still uses contiguous backing.

## Heap and malloc-family exhaustion follow-up

Guest heap exhaustion is now propagated as an allocation failure rather than a Rust panic:

- `HeapAllocator::new` tolerates failure to reserve its initial backing chunk, leaving an empty heap that can still attempt later growth.
- Heap growth returns a success flag. If the VM allocator cannot provide another chunk, small allocations return `None` instead of calling `expect()`.
- `Mem::alloc_in_heap` and `Mem::valloc` translate allocation failure to a null guest pointer; `Mem::calloc` avoids touching memory after a failed allocation.
- `Mem::realloc_in_heap` checks the replacement pointer before copying or freeing. On allocation failure it returns null and leaves the original allocation intact.
- The libc `malloc`, `calloc`, `valloc`, and nonzero-size `realloc` wrappers set `errno` to `ENOMEM` when allocation fails. `calloc` multiplication overflow continues to report `EOVERFLOW`.

Two allocator tests cover heap-growth exhaustion and failure to obtain the initial heap chunk. These tests are added but have not been compiled or run in this environment. Host-side allocation failures inside Rust collection growth (for example, `Vec`/tree/hash-map metadata allocation) are not comprehensively made recoverable; this pass addresses guest VM-space exhaustion.

## SafeRead / SafeWrite representation audit

The typed guest-memory access layer in `src/mem.rs` currently has a deliberately small set of `SafeRead` implementations:

- Signed and unsigned fixed-width integers, `f32`, `f64`, and guest `Ptr<T, MUT>` use the default byte-copy decoder. These types accept every bit pattern; guest pointers are represented by a 32-bit address rather than host pointers.
- `bool` has a custom decoder that maps zero to `false` and every nonzero guest byte to `true`, avoiding construction of an invalid Rust `bool`.
- Additional custom decoders identified in this pass include: `GuestFunction`; packed Core Audio (`AudioStreamBasicDescription`, `SMPTETime`, `AudioTimeStamp`) and Core Graphics (`CGPoint`, `CGSize`, `CGRect`) records; packed pthread records (`pthread_attr_t`, `sched_param`, `OpaqueThread`, `pthread_cond_t`, `pthread_mutexattr_t`, `pthread_mutex_t`); packed Mach records (`time_value_t`, `thread_basic_info`, `policy_timeshare_info`, `struct_mach_timebase_info`, `vm_statistics`, `arm_thread_state`); POSIX records (`stat`, `statvfs`, `statfs`, `fd_set`, `utsname`, `timeb`, `tm`, `timeval`, `timespec`, `timezone`); `JmpBuf`; directory records (`DIR`, `dirent`); stdio `FILE`; and name-service/socket records (`hostent`, `addrinfo`, `sockaddr`). `pthread_condattr_t` is zero-sized and has no bytes to write. Other read-only `SafeRead` records identified during the scan include `CFRunLoopTimerContext`, `CGDataProviderSequentialCallbacks`, `iovec`, `div_t`, and `RuneLocale`; they are packed and contain fixed-width scalars or guest pointer wrappers, but no `SafeWrite` implementation is needed for their current input-only use. The source scan has covered the main libc and framework ABI records found so far, but should not be treated as a formal compiler-assisted whole-repository proof.
- No enum, `NonZero*`, `char`, or host-sized integer decoder was found in the inspected implementations. Such types must not be added with the default decoder unless every possible guest bit pattern is valid for the Rust type.
- `SafeWrite` previously had a blanket safe implementation for every `SafeRead` type. That was too broad: a valid-to-read type can still contain uninitialized padding, and `Mem::write` copies the complete object representation as bytes.
- `SafeWrite` is now an unsafe trait with explicit implementations for scalar and guest-pointer types, the transparent `GuestFunction` wrapper, and packed ABI records that are written to guest memory: Core Audio (`AudioStreamBasicDescription`, `SMPTETime`, `AudioTimeStamp`, `AudioBufferList<1/2>`, Audio Queue/File/Component/Extended Audio File records), Core Graphics geometry/affine transforms, Core Animation `CATransform3D`, Core Foundation calendar records, pthread/Mach/POSIX/libc records, `JmpBuf`, `DIR`/`dirent`, `FILE`, and name-service/socket records. The opaque guest `DIR` record was corrected from a host-sized `usize` field to a fixed-width 32-bit guest index with `repr(C, packed)`; opaque `FILE` was also given a fixed-width packed C layout. Explicit `SafeWrite` bounds and size tests were added alongside private records. Packed records here use fixed-width fields and have no uninitialized padding. Adding another struct requires a deliberate guest ABI layout and explicit initialization of every byte, including padding.

Tests now cover all 256 possible guest `bool` bytes, all-ones integer and floating-point bit patterns, the maximum 32-bit guest pointer value, and the fixed 4-byte guest pointer representation. These tests are added but have not been compiled or executed.

The remaining safety boundary is the unsafe trait contract itself: any future `SafeRead` implementation must guarantee that decoding arbitrary guest bytes produces a valid Rust value; any future `SafeWrite` implementation must additionally guarantee that every copied byte is initialized. This audit is still targeted rather than a proven whole-repository callsite inventory: some `SafeRead`-only records are intentionally input-only, and every typed `Mem::read`/`Mem::write` callsite still needs a final cross-check against the guest ABI. Tests are added but have not been compiled or executed.

### Additional 32-bit guest ABI size guards

The targeted layout checks now assert the expected packed sizes for the POSIX `stat` (104 bytes) and `statvfs` (44 bytes; its block/file counters are 32-bit in this guest ABI) records, pthread attribute/scheduling/opaque-thread records (40/4/4 bytes), time records (`tm` 44 bytes; `timeval`, `timespec`, and `timezone` 8 bytes each), and socket records (`sockaddr` 16 bytes; `fd_set` 128 bytes). These assertions are regression guards for the intended 32-bit guest ABI, not a substitute for validating each field against the exact iOS SDK headers. They are source changes only and have not been compiled or executed in this environment.

### Typed guest-output callsite follow-up

A focused pass over typed `Mem::write` and `alloc_and_write` callsites found two concrete issues and added guards:

- `readdir` stored its opaque directory cursor as a 32-bit guest index but passed it directly to `Vec::get`, which expects a host `usize`; the lookup now explicitly converts the guest index. Directory entry names are copied into the fixed-size guest field with a bounded length and a terminating NUL, avoiding a host panic for unexpectedly long names. A unit test covers ordinary and overlong names.
- Mach `thread_info` previously asserted when the guest supplied a null/undersized output buffer, invalid thread port, or unsupported flavor. It now returns `KERN_INVALID_ARGUMENT` for these cases before writing the output record, preventing malformed guest arguments from triggering host assertions or out-of-bounds writes.

This is still a targeted callsite review. In particular, `scandir` allocation/count overflow behavior, broader null-pointer validation, and other typed output paths remain to be audited. Added tests and changes have not been compiled or executed in this environment.


### Directory allocation and Mach output-buffer follow-up

The directory and Mach ABI callsites received another targeted hardening pass:

- `opendir` and `readdir` now check guest allocation results and report `ENOMEM`; `readdir` advances the directory cursor only after its record has been allocated and written.
- `scandir` validates its output-list pointer, uses checked count conversion and checked guest-array sizing, handles an empty directory without allocating a zero-length array, and releases already-created entries if a later read or output-array allocation fails.
- ARM `thread_suspend`, `thread_resume`, and `thread_get_state` reject invalid thread ports, unsupported flavors, null output/count pointers, undersized output buffers, and unavailable thread contexts with `KERN_INVALID_ARGUMENT` rather than asserting or indexing blindly.
- `task_threads` validates both output pointers, checks the thread-count and byte-size conversions, and propagates `vm_allocate` errors instead of asserting success. `vm_allocate` itself now rejects a null address-output pointer.
- `host_page_size`, `host_statistics`, and `mach_timebase_info` validate output pointers; `host_statistics` also validates the caller-provided element count.

This remains a focused source audit, not a proof that every Mach entry point is hardened. Invalid non-null guest addresses can still fail inside the generic guest-memory accessors; these APIs currently validate nullness and declared output capacity, not arbitrary guest mapping validity. The remaining Mach surface, especially semaphore lifecycle and exception-port stubs, still needs review. No Rust compilation, unit tests, or iOS build has been run.


### Mach semaphore and residual assertion follow-up

- Mach semaphore creation now validates the task, output pointer, supported policy, and nonnegative initial value. It allocates the guest semaphore storage with the guest ABI size and returns KERN_RESOURCE_SHORTAGE when allocation fails instead of writing through a null allocation.
- Signal, wait, and destroy now verify that the supplied semaphore is a currently registered open semaphore. Destroy also validates the task and propagates libc semaphore-destroy failure as KERN_INVALID_ARGUMENT rather than freeing an unregistered pointer.
- task_set_exception_ports now returns KERN_INVALID_ARGUMENT for unsupported task, exception-mask, or behavior arguments instead of asserting.
- A second inspection of thread_info found a remaining assertion in the THREAD_SCHED_TIMESHARE_INFO branch and an unchecked conversion of the suspended-thread count. Both now return KERN_INVALID_ARGUMENT before writing when the guest output capacity is insufficient or the count cannot be represented.

The semaphore registry check validates ownership by the emulated semaphore subsystem, not arbitrary non-null guest memory mappings. The Mach exception-port function remains a stub: it validates the supported argument shape but does not install a real exception handler. No Rust compilation, tests, or device build has been run.


### Mach IPC and port-stub validation

- `mach_msg` now rejects a null message pointer whenever send or receive size is nonzero; zero-length calls retain the existing stub behavior required by the Unity compatibility path.
- `exc_server` now returns `FALSE` immediately for null request/reply buffers instead of proceeding into its stub path.
- Mach port stubs no longer assert on an unexpected task. `mach_port_allocate` also validates its output pointer and returns `KERN_INVALID_ARGUMENT` because port-right allocation is not implemented; it no longer reports success while leaving the guest output name unwritten. Deallocate and insert-right validate task and reject null/dead port names.

This deliberately exposes the current limitation rather than fabricating port-right state. Applications that require functioning Mach IPC/exception ports will still need a real emulated port namespace and message queue. Non-null guest pointers are not yet validated against mapped guest ranges by these stubs. No compilation, tests, or device build has been run.


### Fallible guest-range validation for Mach output buffers

- Added `Mem::is_valid_guest_range`, which rejects ranges overlapping the protected null segment and ranges whose exclusive end exceeds the 32-bit guest address space. Its contract is intentionally limited: it checks address arithmetic and guest backing bounds, not page permissions or allocation ownership.
- Added `Mem::try_read` and `Mem::try_write` for typed guest access. Existing `read`/`write` keep their panic-on-invalid-access behavior for internal callsites, while guest-facing Mach handlers can now return `KERN_INVALID_ARGUMENT`.
- Applied the fallible accessors and complete-range checks to ARM `thread_get_state`, `task_threads`, `host_page_size`, `host_statistics`, and `mach_timebase_info`. Their output buffers and count pointers are validated before reading or writing, and guest-controlled invalid addresses no longer reach the panic-based typed accessors in these paths. `mach_msg` now checks the full maximum send/receive buffer extent against the guest address-space boundary before returning its compatibility stub result.
- Added sparse-memory regression coverage for null-segment rejection, the final guest byte, address-space wraparound, and fallible typed reads/writes.

The check does not emulate Mach VM page protections or prove that a range belongs to a specific VM allocation. Production memory remains contiguous, so every non-null in-range address has backing storage; sparse mode treats unallocated pages as zero-backed memory. Multi-output calls still rely on the validated backing writes succeeding after preflight; this is not a general transactional multi-range write API. No Rust compiler, unit-test runner, or device build was available, so these changes and tests are source-reviewed but uncompiled and unexecuted.


### Follow-up: remaining Mach typed-pointer entry points

- `thread_info` now validates the count pointer before reading it, validates the flavor-specific output structure extent, and uses fallible writes for both the structure and returned count.
- `thread_policy_set` validates the thread identifier, non-null policy buffer, checked `count * sizeof(integer_t)` extent, and guest address-space boundary. The policy remains an intentionally ignored stub; this change prevents invalid guest pointers from reaching unsafe access paths.
- `semaphore_create` validates its output pointer before allocating and uses a fallible write to publish the created semaphore. If publication fails, it destroys and frees the semaphore rather than leaking it.
- `vm_allocate` validates its output address pointer and uses a fallible read for fixed-address requests and fallible write for the allocated address. On an unexpected output-write failure it rolls back both Mach allocation bookkeeping and the VM allocation.
- `vm_purgable_control` validates its optional state pointer when supplied, while remaining a stub.
- A source-level sweep of all `src/libc/mach/*.rs` files found no remaining direct `env.mem.read/write` use on guest-provided pointers in the reviewed Mach handlers. Remaining direct writes in semaphore creation target freshly allocated internal guest storage, not a caller-supplied pointer.

These checks still do not implement Mach port rights, exception delivery, or page-level access permissions. The stub functions remain semantically incomplete even where pointer validation is now present. No Rust compilation, unit tests, or Codemagic/device build was run.


### Non-Mach libc guest-pointer hardening

- POSIX `read`/`write` now preflight non-empty guest buffers before host I/O, use fallible guest copies, and return `EFAULT` instead of panicking. `pipe` validates its two-descriptor output range; pipe read/write copies are fallible. `getcwd` uses a fallible output copy. `fcntl(F_GETLK/F_SETLK)` uses fallible lock-structure access.
- `printf` family output routines validate destination ranges and use fallible copies; `vasprintf` validates and writes its result pointer and frees the temporary allocation on publication failure. Format-string byte reads in the parser are fallible. `scanf` output stores use fallible typed writes. `vswprintf` preflights its complete wide-character output extent.
- Pthread magic-number checks no longer panic on invalid object pointers. Pthread attribute getters/setters and scheduling parameter access use fallible typed reads/writes and return `EINVAL` on invalid objects/output pointers.
- Socket `send`/`sendto` and `recvfrom` validate guest data buffers before host socket operations. Sockaddr input parsing is fallible; sockaddr output now validates the length pointer and bounded destination and reports failure to callers. `getsockopt`/`setsockopt` validate option buffers. `select` validates fd-set and timeout ranges and uses fallible set reads/writes. `accept` validates optional peer-address outputs before consuming a pending connection.
- `writev` validates the complete iovec array, uses fallible descriptor reads, propagates errors and short writes, and checks accumulated result overflow.
- `getaddrinfo` and `freeaddrinfo` no longer assert/read/write through unchecked guest pointers; allocation failures and output publication failures clean up partial results. `gethostbyname` uses fallible writes. IPv4 conversion functions in `arpa/inet` now return their documented failure values for malformed strings or invalid pointers rather than unwrapping or panicking.

This is a targeted source audit, not a whole-libc proof. Some internal libc routines still accept guest pointers through APIs whose broader contracts are not yet fully hardened; the remaining direct memory accesses found during the sweep include internal locale/test paths and other modules such as stdio stream helpers, dirent, and unistd. Host I/O errors and several unsupported socket operations still have separate panic/unimplemented paths unrelated to guest-memory bounds. No Rust compilation, unit tests, Codemagic build, or device run was performed.


## Follow-up: stdio-adjacent POSIX pointer validation

- `opendir` now rejects null or unreadable path strings with `EFAULT`, checks the guest `DIR` allocation write, and frees the allocation if initialization fails.
- `readdir` verifies that the `DIR*` belongs to the active directory table and that its guest record is readable. It uses fallible guest reads/writes for the directory cursor and allocated `dirent` record; allocation is rolled back if publishing the record fails.
- `closedir` rejects unknown directory handles instead of silently accepting arbitrary pointers.
- `scandir` rejects unsupported non-null selector/comparator callbacks with `EINVAL` rather than panicking, and publishes its output pointer through a fallible guest write. On publication failure it frees the output array and entries.
- `access` and `unlink` now translate unreadable/invalid guest path strings to `EFAULT` rather than unwrapping the string conversion.
- `gethostname` checks the requested buffer length and guest address range before copying, returning `EINVAL` for a short buffer and `EFAULT` for an invalid destination.
- `readlink` logging no longer dereferences the guest path for a function that is currently an unconditional unsupported-operation stub.

Remaining work: `stdio` still has multiple FILE-pointer, stream-state, buffer-range, and checked-size paths that need a dedicated pass. These changes have not been compiled or run in Codemagic or on-device.


## Follow-up: stdio and guest C-string hardening

- Added `Mem::try_cstr_at_owned` and `try_cstr_at_utf8_owned`. They read guest C strings in bounded chunks and return `None` for invalid guest ranges, unterminated address-space tails, invalid UTF-8 (for the UTF-8 variant), or host allocation failure instead of panicking.
- `open_direct` now uses the fallible UTF-8 C-string reader and reports `EFAULT` for an invalid or non-UTF-8 path.
- `stdio` FILE handles are checked against the guest memory range and stream registry before the primary stream operations proceed. Invalid handles return libc-style failure values and set `EFAULT`; cross-thread stream-lock conflicts no longer assert.
- `fread` and `fwrite` use checked item-size multiplication and validate the full guest buffer range before I/O. Host buffers for stdout/stderr use fallible reservation, and invalid guest copies return errors rather than panicking.
- `fgets` validates the destination extent and now reads at most `size - 1` bytes, preserving space for the NUL terminator.
- `fopen`, `fputs`, `puts`, and `remove` use fallible guest C-string reads. Invalid fopen modes return `EINVAL` instead of panicking.
- `fgetc` and `fputc` handle guest allocation failures; `ungetc` rejects invalid character values and failed seeks without assertions.
- `fseek`, `fsetpos`, and `fgetpos` validate arguments and use fallible position-pointer access. `ftell` reports `EOVERFLOW` when the position cannot fit its return type.
- `tmpfile` now handles guest filename/FILE allocation and initialization failures without assertions or unwraps; unlink failure is logged rather than panicking.

Limitations: some stdio operations still rely on internal invariants after the shared FILE validation helper, and the opaque FILE ABI remains intentionally unchanged. This source pass has not been compiled, unit-tested, run through Codemagic, or exercised on the iPad.


## Follow-up: stdlib, qsort, and fnmatch guest-pointer hardening

- `getenv` now uses the fallible guest C-string reader and returns null with `EFAULT` for an invalid name.
- `setenv` validates both strings and the variable name, allocates/copies the replacement value before changing the environment map, and preserves the old value if allocation or copying fails.
- `unsetenv` is implemented: it validates the name, removes the entry if present, frees the guest value, and follows POSIX behavior of succeeding when the variable is absent.
- `rand_r` uses fallible typed guest reads/writes.
- `strtod` and `strtol` validate input strings and optional end-pointer output ranges before parsing/writing.
- `realpath` validates its input, checked output size, and complete destination range before copying the resolved path.
- `mktemp` uses fallible guest C-string reads and checks the template write.
- `mbstowcs` validates its input and checked wide-character output extent before writing characters and the optional terminator.
- `qsort` validates the full array extent with checked multiplication and uses fallible host scratch-buffer allocation and guest copies.
- `fnmatch` no longer panics for invalid guest strings or unsupported flags; it reports `EFAULT`/`EINVAL` and returns `FNM_NOMATCH`.

Limitations: `wcstombs`, many generic string/wide-string routines, `glob`, and parts of numeric conversion still need a separate pointer/overflow pass. This source pass has not been compiled, unit-tested, run through Codemagic, or exercised on the iPad.


## Follow-up: wide-character and generic string hardening

- Hardened `wcstombs` with fallible guest wide-character reads, ASCII validation for the current locale, checked output ranges, and bounded conversion semantics.
- Hardened `wcsftime` format, time, locale, output-range, and temporary-allocation handling.
- Generic `memset`, `memcpy`, `memmove`, `memcmp`, and `memchr` validate checked byte lengths and guest ranges.
- Generic `strlen`, `strcpy`, `strcat`, `strncat`, and `strdup` use a fallible guest-string reader; `strncpy` reads only its requested count and pads with NUL.
- `strtok` no longer unwraps absent continuation state; token reads/writes are fallible.
- `memset_pattern4/8/16` validates ranges and checks copies.

Remaining: generic comparison/search/span routines and `glob` still need review. Checked-buffer overflow paths retain their existing panic semantics. No compilation, tests, Codemagic build, or device run was performed.


## Follow-up: generic string comparisons, glob, and numeric conversions

- Generic `strcmp`, `strncmp`, `strspn`, `strcspn`, `strstr`, `strchr`, `strrchr`, and `strpbrk` now use fallible guest reads / owned C-string snapshots and return libc-style fallback values with `EFAULT` on invalid guest memory.
- Generic `strlcpy` now checks destination-size multiplication and guest range, handles size zero, copies at most size minus one elements, terminates the output, and returns the full source length.
- `strsep`, `strcasecmp`, and `strncasecmp` now use fallible guest reads/writes and validate the caller's pointer-to-pointer.
- `glob` no longer asserts or unwraps on guest-controlled patterns, flags, pointers, or allocation failures. It validates `glob_t`, handles allocation/size overflow, cleans up partial results, writes the output list fallibly, and supports root-directory path joining.
- `strtof`, `strtoul`, `strtoull`, and `strtoll` validate input and end-pointer ranges, reject invalid bases, and use fallible parser reads. `strtol_inner` and the floating parser also use fallible guest reads; malformed UTF-8 no longer panics during conversion.
- `wcstol` and `wcstoul` now validate locale, wide-string input, end-pointer range, base, temporary allocation, and output pointer updates.

Remaining work: `fcvt` / `ecvt` style formatting paths still contain assertions and direct guest writes; `system`, `realpath` allocation paths, and filesystem directory enumeration deserve a follow-up review. `glob` deliberately returns `EINVAL` for unsupported wildcard syntax and unsupported flags rather than panicking. Checked-buffer overflow panic behavior in generic fortified string helpers remains unchanged. No Rust compilation, unit tests, Codemagic build, or iPad runtime test was performed.


## Follow-up: numeric formatting and directory enumeration

- `fcvt` validates both required output pointers, rejects unsupported precision and non-finite input with errno instead of asserting, checks its fixed result-buffer capacity, and handles allocation and guest writes fallibly. The per-environment result buffer is allocated only after validation and a successful allocation.
- `basename` now reads guest paths through the fallible C-string API, checks its fixed output capacity, handles buffer-allocation failure, and uses fallible guest copies/termination writes.
- `opendir` now validates the guest path, distinguishes missing paths from non-directories, handles filesystem enumeration errors, reserves host-side directory-entry storage fallibly, checks guest allocation/writes, and reserves both directory registries before publishing the handle.
- Directory entry name copies now reserve host string storage fallibly before copying.

Remaining: `system()` is intentionally unsupported and still has a TODO path for non-null commands; it should be made an explicit unsupported-operation result rather than invoking a host shell. Other libc formatting/conversion and filesystem APIs still need review. These source changes have not been compiled, unit-tested, run through Codemagic, or exercised on the iPad.


### Follow-up: explicit unsupported command execution

- `system(NULL)` reports that no command processor is available.
- Non-null `system()` commands are read through the fallible guest C-string API and return `-1` with `ENOTSUP`; guest commands are never passed to a host shell.
- `sranddev` no longer unwraps the host clock duration.
- The generic integer parser returns a parse error for an invalid resolved radix or inconsistent digit count instead of asserting.

This is intentionally not a shell implementation. The guest application must handle the unsupported-operation result. No compilation, tests, Codemagic build, or iPad runtime test was performed.


### Follow-up: stdio buffer and conversion hardening

- `fread` and `fwrite` now handle host byte-count conversion failures without panicking; `fread` also checks the combined count for overflow.
- `fgets` uses fallible guest reads and writes for the newline check and terminating NUL.
- `fclose` handles a missing host stream record as an error instead of asserting.
- `fread` pushback byte counts no longer use an unchecked conversion.
- `try_acquire_file_object_lock` returns failure for inconsistent lock ownership rather than asserting.

Remaining in `stdio.rs`: a few internal helpers still use validated FILE reads and an invariant-based `expect`; the FILE ABI size assertion is a compile-time layout check. Continue reviewing lock/stream lifetime and the remaining direct FILE reads before considering this subsystem complete. No compilation, tests, Codemagic build, or device run was performed.



## Follow-up: POSIX descriptor, buffer, and pipe hardening

- File-descriptor-to-index conversion no longer unwraps a subtraction on guest-controlled descriptor values. Invalid and negative descriptors resolve to an out-of-range sentinel, and the open-descriptor query now checks that the slot is actually occupied.
- Descriptor allocation reserves the host vector fallibly and checks that the resulting index fits the guest int descriptor range before publishing it.
- open() rejects unsupported flags and invalid access modes with EINVAL; filesystem open errors no longer reach an unimplemented! arm.
- POSIX read(), write(), and pipe transfers reserve host buffers fallibly and report ENOMEM; byte-count conversions report EOVERFLOW. Read/write failures now set errno, and unknown descriptors report EBADF.
- pread() and pwrite() no longer assert if restoring the original stream position fails. They report failure instead of crashing the host.
- lseek() maps unexpected host seek errors to errno rather than panicking. ftruncate() validates negative lengths and descriptor types before resizing, so read-only archive/resource files, directories, sockets, and pipes do not reach panic-based GuestFile::set_len() branches.
- POSIX path handling in rename(), chdir(), and truncate() now uses fallible guest C-string reads. getcwd() checks output-size overflow and host allocation failure.
- fcntl() validates descriptors and flag values, handles unsupported commands with EINVAL, and no longer asserts for F_SETFD or F_NOCACHE. Lock offset calculations use checked arithmetic and map host errors to errno.
- Pipe descriptor publication cleans up partially created descriptors on failure. Pipe read/write paths handle allocation, invalid descriptors, unexpected I/O errors, and count conversion without panicking. flock() rejects invalid operation combinations.

A static scan of the updated src/libc/posix_io.rs found no remaining unwrap(), expect(), assert!, assert_eq!, unimplemented!, todo!, vec![0; ...], or direct env.mem.read/write calls. The remaining try_cstr_at_utf8_owned calls are intentional fallible guest-string reads. This is a focused source audit: variadic argument decoding and deeper host filesystem initialization paths are outside this pass. No Rust compilation, unit tests, Codemagic build, or iPad runtime test has been performed.



## Follow-up: mmap bookkeeping and guest path safety

- mmap() reserves capacity in its mapping registry before allocating guest VM, reports ENOMEM if the registry cannot grow, and replaces allocator-alignment assertions with an errno failure path.
- File-backed mmap() now uses the POSIX pread() path rather than lseek()+read(), preserving the guest file descriptor's current offset. A failed read releases the guest VM allocation and preserves the read error.
- mmap() rejects a null address with MAP_FIXED and rejects anonymous mappings whose descriptor is not -1. Duplicate mapping-registry entries are reported as EIO instead of asserting.
- munmap() still verifies complete coverage before mutation. It now reserves its affected-mapping list and HashMap split capacity before changing the registry, returning ENOMEM without partially updating bookkeeping when host allocation fails.
- shm_open() now reads its guest name through the fallible UTF-8 C-string helper and returns EFAULT for an invalid guest pointer instead of formatting a panic-based string read.

Limitations: shared-memory creation and mprotect()/madvise() remain unsupported stubs; mmap() still implements a simplified eager file copy and accepts only offset zero. The source changes have not been compiled, unit-tested, run through Codemagic, or exercised on the iPad.



## Follow-up: Objective-C super structure-return ABI

- Implemented the missing objc_msgSendSuper2 structure-return path in src/objc/messages.rs.
- The normal super-send path continues to replace the objc_super* argument in r0 with the receiver.
- The new stret path accepts the hidden structure-result pointer in r0, the objc_super* in r1, and the selector in r2. It replaces only r1 with the receiver, preserving r0 so the method IMP receives the expected ARM32 structure-return ABI.
- msg_send_super2() now dispatches to the stret trampoline when GuestRet::SIZE_IN_MEM is set, rather than reaching the previous todo!().

This change covers host-originated super sends whose return type is represented by GuestRet::SIZE_IN_MEM. It does not add general Objective-C type-encoding parsing, aggregate argument marshalling, or ARM hard-float/VFP aggregate ABI support. Existing runtime assertions and unsupported cases elsewhere in the Objective-C runtime remain for separate review. No compile, unit test, Codemagic build, or iPad runtime test has been performed.



## Follow-up: Objective-C property-list guest memory handling

- class_copyPropertyList() no longer clones the host property vector just to marshal it to guest memory.
- The property count, NULL-terminator count, and total guest allocation size are checked before allocation.
- A non-NULL out-count pointer is written through try_write(); an invalid guest pointer returns NULL rather than panicking.
- A failed guest allocation returns NULL. Each property and the terminating NULL are written fallibly; a partial list is freed if any guest write fails.
- The method returns NULL for an empty property list, preserving the existing API behavior.

No compilation, unit tests, Codemagic build, or iPad runtime test has been performed.


## Follow-up: AAPCS32 argument alignment and outgoing stack layout

- Added per-argument word alignment to GuestArg. The default remains one 32-bit word; u64 requires an even word offset, and i64/f64 inherit that requirement.
- Both guest-to-host argument decoding and host-to-guest argument encoding now align each argument before reading or writing registers/stack words. This handles skipped core registers and padding between stack arguments.
- Host-call stack sizing now computes the complete aligned argument layout, including the hidden structure-result pointer when present, instead of merely summing argument word counts.
- Outgoing stack allocation is rounded up to an even number of 32-bit words so SP remains 8-byte aligned. The temporary structure-result buffer is also allocated at an 8-byte-aligned size and restored using that padded allocation size.
- Added focused unit tests for even-word alignment of u64/i64/f64, argument layout after preceding scalar arguments and hidden sret pointers, and 8-byte outgoing stack allocation.

This is still a base/core-register AAPCS32 improvement. It does not implement VFP-register argument allocation, general aggregate argument classification, or full variadic ABI semantics. The tests have been added but not run; no Rust compilation, Codemagic build, or iPad runtime test has been performed.


## Follow-up: Objective-C class_getProperty lookup

- Replaced the remaining class_getProperty() todo!() with a lookup over the class's declared property list.
- The requested property name is decoded with try_cstr_at_utf8_owned(); an invalid guest name pointer or invalid UTF-8 returns NULL instead of panicking.
- Each stored objc_property record is read with try_read(), and its name is decoded fallibly. Invalid metadata entries are skipped rather than crashing the host.
- A matching lookup returns the original guest objc_property_t pointer, preserving the runtime's opaque property handle and compatibility with property_getName()/property_getAttributes().
- A missing property, nil class, or malformed lookup returns NULL.

Scope: the lookup searches the properties registered directly on the specified class (including properties already merged from its categories); it does not walk superclasses. class_copyPropertyList() likewise exposes the specified class's own property list. No compile, unit test, Codemagic build, or iPad runtime test was performed.


## Follow-up: Objective-C +initialize synchronization hardening

- maybe_initialize_class() now treats missing host class objects or unexpected host-object types as a no-op instead of unwrapping them.
- The class initialization status is re-read after recursively initializing the superclass, avoiding decisions based on a stale status snapshot after re-entrant runtime activity.
- Recursive +initialize calls from the same initializing thread return without incrementing the waiter count. Previously this path incremented the count and returned, potentially leaking the synchronization state.
- Missing initializer bookkeeping is handled as an inconsistent state and logged instead of unwrapped.
- Waiter bookkeeping uses saturating updates and guarded map access. Failed mutex/condition operations no longer cause an unwrap panic or unconditional cleanup of synchronization objects still owned by the initializing thread.
- Guest mutex/condition allocations and host HashMap reservation are checked before publishing the class as Initializing. Partial allocations are released on failure.
- The post-initialization path no longer unwraps the initializer map entry.

This is defensive handling of the existing cooperative pthread synchronization design, not a redesign of pthread condition variables. Other failure modes inside pthread_mutex_* and pthread_cond_* remain outside this change. No compilation, tests, Codemagic build, or iPad runtime test was performed.

## Objective-C message-dispatch lookup

- Hardened `lookup_imp_for_class()` against missing host-object registrations and
  unexpected host-object types while traversing a class/superclass chain.
- Replaced implicit `unwrap()` failures with explicit diagnostics that include
  the selector and class/receiver context. The existing behavior for missing
  selectors, unimplemented classes, and fake classes is preserved: missing
  selectors and unimplemented classes remain hard errors, while fake classes
  still behave like messages sent to nil.
- Kept `objc_msgSend`'s nil-receiver fast path and `objc_msgSendSuper2`'s
  superclass-skipping behavior unchanged.
- This is defensive host-side validation, not Objective-C forwarding support;
  invalid class pointers still terminate the emulated call with a diagnostic
  rather than being silently treated as nil.
- Static source review only; Rust compilation, unit tests, Codemagic, and
  on-device dispatch were not run.


## Objective-C class_getMethodImplementation

- Removed the unchecked class borrow and method-map unwrap from class_getMethodImplementation().
- The lookup now validates each registered host object while walking the superclass chain. An unregistered class returns a null IMP with a diagnostic; fake classes retain nil-like behavior, and unimplemented classes remain explicit errors.
- Guest methods return their registered GuestIMP. Host methods now return the same objc_msgSend trampoline used by class_getInstanceMethod(), rather than asserting that every implementation must be a guest function. This lets the trampoline perform ordinary dispatch to the host implementation.
- A missing method at the end of the superclass chain continues to return a null IMP, preserving the previous behavior.
- Static source review only. Rust compilation, unit tests, Codemagic, and on-device runtime behavior have not been verified.


## Objective-C class method reflection and replacement

- class_getInstanceMethod() now validates class registration and host-object type while walking superclasses instead of using an unchecked typed borrow.
- Host methods are represented by the _objc_msgSend trampoline; trampoline creation failure returns NULL with a diagnostic rather than unwrapping.
- Guest Method records are allocated and written fallibly. Cached records use try_write(), and invalid cached pointers return NULL rather than panicking.
- class_replaceMethod() now validates the class and method type-encoding string before mutation, checks strdup allocation failure, and handles vacant/occupied entries without unwrap or assert.
- Replacing an existing implementation returns the previous IMP regardless of whether it is guest- or host-backed. The existing type encoding is retained for replacements, while the supplied encoding is stored for newly added methods.
- Static source review only. Rust compilation, unit tests, Codemagic, and on-device runtime behavior have not been verified.

## Follow-up: Objective-C method implementation trampoline failure

- class_getMethodImplementation() no longer panics if creating the _objc_msgSend trampoline for a host-backed method fails.
- It logs the defining class and returns a null IMP, matching the failure behavior already used by class_getInstanceMethod().
- Successful host-method lookup and guest-method IMP handling are unchanged.
- Static source review only; no Rust compilation, unit tests, Codemagic build, or iPad runtime test was performed.


## Follow-up: Objective-C super-send pointer validation

- `objc_msgSendSuper2()` and `objc_msgSendSuper2_stret()` now read the guest-provided `objc_super` record through `Mem::try_read()` rather than the panic-on-invalid `Mem::read()` path.
- An invalid record is logged and dispatch is skipped. The non-stret path clears the ordinary return registers; the stret path preserves r0 because it contains the hidden structure-result pointer.
- This prevents a malformed `objc_super*` from turning a guest memory fault into an unchecked host panic. It does not define a meaningful return value for a malformed stret call, whose output buffer cannot be safely inferred from this non-generic wrapper.
- Static source review only; no Rust compilation, unit tests, Codemagic build, or iPad runtime test was performed.


## Objective-C host method type encodings

- `class_getInstanceMethod()` now materializes the host-side `Method.types` string into guest memory for host IMPs, instead of exposing a `method_t` with a NULL `types` field.
- The NUL-terminated encoding is allocated and copied with checked size/allocation/write handling, then cached in the class's guest method-signature map and reused on subsequent lookups.
- The host IMP continues to use the `objc_msgSend` trampoline; guest IMP signature handling remains unchanged.
- Static source review only; no Rust compilation, unit tests, Codemagic build, or iPad runtime test was performed.


## Objective-C Method implementation reflection

- Added exports for `method_getTypeEncoding()` and `method_getImplementation()`. Both read the guest `Method` record through `Mem::try_read()`; an invalid Method pointer returns a null pointer/IMP instead of panicking.
- Added `method_setImplementation()` for Method handles created by `class_getInstanceMethod()`. It updates both the guest-facing `method_t.imp` field and the runtime's class method table, so subsequent `objc_msgSend` dispatch sees the replacement.
- The setter rejects invalid or unmanaged Method pointers and validates that the defining runtime class still exists. It restores the original guest Method record if the selector bookkeeping is unexpectedly missing.
- The setter operates on guest IMPs. A host-backed method's previous public IMP is the trampoline stored in its Method record; after replacement, dispatch is intentionally switched to the supplied guest IMP.
- Still outstanding: `method_getName()`, argument/return-type introspection, and `class_copyMethodList()`. In particular, host `types_string()` generation is currently marked incomplete in `HostIMP`: it omits ABI offsets and does not encode compound/pointer types correctly, so a non-NULL encoding must not be mistaken for a fully ABI-correct Objective-C type string.
- Static source review only. Rust compilation, unit tests, Codemagic, and on-device runtime behavior have not been verified.


## Objective-C class_copyMethodList

- Added and exported `class_copyMethodList()`.
- The returned array contains stable `Method` handles for methods declared directly on the requested class; inherited methods are excluded as required by the API.
- The pointer array is NULL-terminated, reports its count through the optional out parameter, and is allocated in guest memory for the caller to release with `free()`.
- Selector-list reservation, count conversion, allocation-size arithmetic, guest allocation, each element write, and the terminator write are checked. A partially written array is freed on failure.
- The function rejects unregistered and non-runtime class objects rather than using unchecked class borrows.
- Static source review only. Rust compilation, unit tests, Codemagic, and on-device behavior have not been verified.


## Objective-C method reflection API

- Added and exported `method_getName()`, `method_getNumberOfArguments()`, `method_copyReturnType()`, and `method_copyArgumentType()`.
- Method name and type-string reads use fallible guest-memory access. Invalid method records or malformed encodings return null/zero rather than panicking.
- The type-encoding parser handles qualifiers, pointers, arrays, nested structs/unions, bitfields, object/block annotations, quoted field names, and numeric frame/argument offsets.
- The `method_copy*` functions return independent NUL-terminated guest allocations suitable for the caller to release with `free()`.
- `class_copyMethodList()` writes `out_count` only after the array and its NULL terminator have been created successfully; it remains zero on failure.
- Host IMP encodings remain limited by the existing `HostIMP::types_string()` implementation: aggregate types and ABI frame offsets are not yet generated. The parser does not make those host encodings ABI-complete.
- Static source review only. Rust compilation, tests, Codemagic, and on-device behavior have not been verified.


## Objective-C IMP cache coherence

- `method_setImplementation()` now invalidates cached guest trampolines for the selector after updating the public `Method` record and internal dispatch table. This also clears subclass entries that may have inherited the old implementation.
- `class_replaceMethod()` performs the same selector-wide cache invalidation and refreshes an already-issued `Method` handle immediately, including when the replacement is a host IMP and requires a trampoline.
- Failure to refresh a cached Method record is logged; the internal class method table remains the source of truth for subsequent dispatch.
- Static source review only; no compiler or runtime validation has been performed.


## Objective-C class_replaceMethod return ABI

- When replacing a host implementation, `class_replaceMethod()` now converts the previous host IMP into a guest-callable trampoline before returning it.
- This avoids passing the internal `IMP::Host` enum through the guest ABI, where only a raw guest function pointer is representable.
- Guest implementations continue to return their original guest IMP unchanged.
- Static source review only; compilation and runtime validation remain pending.


## Objective-C class-method lookup

- Added and exported `class_getClassMethod()`.
- It resolves the class object's metaclass and reuses the hardened `class_getInstanceMethod()` superclass traversal, so inherited class methods are found through the metaclass chain.
- Nil classes naturally return NULL through `object_getClass()` and the existing instance-method lookup.
- Static source review only; compilation and device behavior remain unverified.


## Objective-C method swizzling

- Added and exported `method_exchangeImplementations()`.
- It validates both Method pointers and their runtime ownership, swaps the guest-facing IMP fields and host-side dispatch implementations, and invalidates cached trampolines for both selectors.
- If writing the second Method record fails, the first guest record is restored before returning.
- Static source review only; compilation and runtime behavior remain unverified.


## Objective-C class introspection

- Added and exported `class_respondsToSelector()`, which checks the class and superclass chain without panicking on unregistered, fake, or unsupported host objects.
- Added and exported `class_isMetaClass()`, including the metaclass flag for fake and unimplemented class placeholders.
- Nil and unknown class pointers return false.
- Static source review only; compilation and device behavior remain unverified.


## Objective-C class-name and lookup safety

- Added and exported `class_getName()`. It returns a stable, cached NUL-terminated guest string for runtime, fake, and unimplemented classes; invalid/nil class pointers return NULL.
- Class-name cache capacity and guest allocation/write paths are checked before publishing the pointer.
- `objc_getClass()` now rejects invalid or non-UTF-8 guest class-name pointers without an unchecked C-string read.
- `class_getSuperclass()` and `class_getInstanceSize()` now handle unknown and placeholder class objects without panicking.
- Static source review only; compilation and runtime validation remain pending.


## Objective-C meta-class and selector APIs

- Added and exported `objc_getMetaClass()`, implemented through the existing class lookup and object-to-metaclass mapping.
- Added and exported `sel_getUid()` as the selector-registration alias and `sel_isEqual()` as pointer-identity comparison for interned selectors.
- `sel_registerName()` now uses fallible guest C-string decoding and a fallible selector-name allocation path; invalid names or allocation failures return NULL.
- Added `ObjC::try_register_host_selector()`; the existing host registration wrapper now returns a null selector on allocation failure instead of publishing an invalid pointer.
- Static source review only; compilation and runtime validation remain pending.


## Host Objective-C method signatures

- Corrected `HostIMP::types_string()` to include both implicit Objective-C arguments: receiver (`@`) and selector (`:`), for fixed-argument and variadic host methods.
- This makes `method_getNumberOfArguments()` and `method_copyArgumentType()` report the proper argument positions for reflected host methods.
- Added a parser regression test for a host-style signature with one explicit integer argument.
- Host frame offsets, aggregate encodings, and variadic ABI details remain incomplete.


- Adjusted `objc_getClass()` to return nil for a valid but unregistered class name, matching runtime lookup behavior instead of panicking. Invalid guest strings also return nil.


## Sparse-memory host integration migration

- Migrated `CGFontCopyTableForTag()` away from `Mem::bytes_at_mut()` to the sparse-compatible `copy_to_guest()` interface.
- The guest allocation size conversion, allocation result, and copy operation are checked; a failed copy releases the partial guest allocation and returns nil.
- This removes one remaining direct borrowed-slice dependency from a Core Graphics host integration. A full repository-wide call-site audit is still required before enabling sparse backing in production.


- Hardened the GLES pointer/offset reverse translator: oversized native buffer offsets now return a null guest pointer with a diagnostic instead of panicking on `u32::try_from().unwrap()`.


- Marked packed `method_t` as `SafeWrite`: its representation is exactly three 32-bit guest pointers with no padding, so method reflection and swizzling can safely publish complete records through the checked guest-memory writer.


- Removed the nonstandard trailing `?` marker from host variadic method encodings. Variadicness is not represented as an extra Objective-C method argument, so reflection now reports only the fixed arguments (including self and _cmd).


## iOS 12 host-link audit and sparse memmove boundary tests

- A second framework-link pass found that the Xcode project marked `AVFAudio.framework` weak, but `build.rs` independently emitted a strong `-framework AVFAudio` linker argument for the Rust static library. The project-file setting alone could not guarantee an iOS 12-compatible final executable. The Rust iOS link argument now uses `-weak_framework AVFAudio`, matching the Xcode project. `CoreHaptics` was already weak-linked in both relevant build paths.
- Codemagic now inspects the final app executable's Mach-O load commands and fails if either AVFAudio or CoreHaptics appears as a strong `LC_LOAD_DYLIB`. This checks the linked product, rather than trusting project settings.
- The Swift files `AppPicker.swift` and `MoviePlayer.swift` are explicitly excluded by the Xcode synchronized-group exception list. `SDL_uikit_main.c` also deliberately does not register either bridge on the iOS 12 target; the Rust UIKit picker remains the fallback and native AVKit movie playback is unavailable. Do not remove those exclusions without first replacing the SwiftUI/AVKit APIs with iOS 12-compatible UIKit/AVFoundation code.
- Added sparse-store memmove tests for source and destination ranges that wrap past the 32-bit guest address space, verifying that invalid moves do not modify already initialized destination or final-address bytes. Added a zero-length move test at `0xffffffff`.
- The active production `Mem::new()` constructor still selects contiguous backing. These tests and link checks are source/build-script changes only until Codemagic completes; no compile, test, IPA link, or iPad runtime result is claimed.


## Follow-up: eliminate allocations from the sparse memmove write phase

A closer failure-atomicity review found one subtle gap in the earlier two-phase design: the second (write) pass called the general `copy_to_guest` helper. That helper builds a temporary page-number vector even when all required destination pages have already been allocated. A host allocation failure in a later chunk could therefore still interrupt the write pass after earlier chunks had been modified.

- Added `copy_to_guest_preallocated`, a bounded page-wise copy helper that performs no host allocations.
- Sparse memmove now checks that all destination pages identified by its read-only scan were allocated before entering the write pass, then uses only the allocation-free helper.
- Zero bytes written to an unallocated page remain implicit zeroes; writes to existing pages still overwrite them, including with zeroes.
- The forward and backward overlap directions remain unchanged.

The source audit across the Objective-C runtime, libc, UIKit/Foundation/CoreFoundation, the other framework shims, GDB, and the GL guest bridge found that the actual C-string consumers use the owned-copy accessors (`cstr_at_owned`, `cstr_at_utf8_owned`, `try_cstr_at_owned`, and `wcstr_at_owned`). The borrowed `cstr_at`/slice and raw-pointer accessors remain contiguous-only APIs; the inspected runtime call sites do not use them. The GL guest bridge stages client buffers into host-owned vectors rather than passing sparse guest-page pointers to host GL.

This is a source-level call-site audit, not a substitute for a successful Rust compile and test run. Do not treat it as proof of full runtime compatibility.


## 32-bit Darwin pthread mutex ABI correction

The COD Zombies crash investigation also exposed a concrete guest ABI mismatch in `src/libc/pthread/mutex.rs`. The guest is a 32-bit ARM iOS process, but the emulated `pthread_mutex_t` record previously stored only the 4-byte signature and 8-byte host mutex ID (12 bytes). Apple's 32-bit Darwin pthread definition reserves a 4-byte signature plus 40 opaque bytes, and the object has 4-byte alignment.

- Expanded the guest record to 44 bytes: signature, 64-bit host mutex ID in the first opaque bytes, and 32 reserved opaque bytes.
- Set the Rust record alignment to 4 bytes, matching the 32-bit guest ABI rather than the 64-bit host's natural `u64` alignment.
- Added compile-time unit assertions for size 44 and alignment 4, while retaining the existing `SafeRead`/`SafeWrite` checks.
- Both mutex initialization and destruction now write the full ABI-sized record and zero the unused opaque bytes.

This is a verified layout correction based on Apple's 32-bit Darwin pthread type definition. It is not yet proven to be the specific cause of the `libstdc++` startup fault; the next device log must show whether the C++ runtime reaches and completes the mutex initialization path.


The same 32-bit ABI pass now aligns the existing `pthread_mutexattr_t`, `pthread_cond_t`, and `pthread_once_t` Rust records to 4 bytes (rather than host-independent packed alignment 1). Added size/alignment assertions for mutex attributes (12/4), condition variables (28/4), once controls (8/4), and mutexes (44/4). These checks make future layout drift visible in the normal Rust test suite.


### Why the pthread layout matters to the observed libstdc++ fault

The runtime symbol in the COD Zombies log is associated with GNU `free_list::_M_get`. GCC's bitmap allocator source shows that its free-list path has a function-local static `__mutex`; the `__mutex` constructor initializes a gthread mutex when threading is active, and its lock/unlock methods call the gthread mutex functions. This makes the guest pthread mutex ABI directly relevant to this startup path, although it does not prove that the size mismatch caused the recorded null reads.

Reference source used for this audit:
- GCC `bitmap_allocator.h`: https://gcc.gnu.org/onlinedocs/gcc-12.5.0/libstdc++/api/a01199_source.html
- GCC `concurrence.h`: https://gcc.gnu.org/onlinedocs/gcc-12.5.0/libstdc++/api/a01190_source.html
- Apple 32-bit pthread type definitions: https://github.com/apple-oss-distributions/libpthread/blob/main/include/sys/_pthread/_pthread_types.h

The new `pthread_mutex_init` entry/completion logs are intended to confirm whether this path initializes and then locks the static mutex on the next device run. The mutex-attribute shim now also stores `pshared`, exports the Darwin `pthread_mutexattr_gettype` and `pthread_mutexattr_getpshared` accessors, accepts only the defined mutex types and process-sharing values, and returns `EINVAL` rather than panicking on an invalid type. As with condition attributes, a process-shared attribute value is recorded but does not provide cross-process synchronization in this emulator.

Also corrected the previously zero-sized `pthread_condattr_t` placeholder to its 8-byte/4-byte-aligned 32-bit Darwin record (4-byte signature plus `pshared`). The condition-variable shim now exports `pthread_condattr_init`, `pthread_condattr_destroy`, `pthread_condattr_getpshared`, and `pthread_condattr_setpshared`, using Darwin's `CNDA` signature and process-private/shared values. `pthread_cond_init` validates a supplied attribute record instead of asserting that it is null. The emulator still has no cross-process synchronization model, so accepting `PTHREAD_PROCESS_SHARED` is ABI-level attribute handling, not a claim that cross-process condition variables work. The timed-wait entry point now validates the guest `timespec` and returns `EINVAL` for invalid pointers, negative seconds/nanoseconds, or nanoseconds outside the POSIX range instead of panicking during integer conversion. The scheduler already reacquires the associated mutex before resuming a condition-variable waiter, so the condition shim does not acquire it a second time.

The same pass corrected `pthread_attr_t` (40 bytes, 4-byte alignment) and `sched_param` (4 bytes, 4-byte alignment), replacing unnecessary packed alignment with the guest ABI's natural 4-byte alignment. The thread-attribute ABI test now asserts both size and alignment.


## Packaged Mach-O compatibility gate

The Codemagic packaging step now walks every regular file in the completed app bundle and inspects each Mach-O, rather than checking only the main executable. For each binary it requires an arm64 slice, extracts the minimum iOS version from either LC_BUILD_VERSION or the legacy LC_VERSION_MIN_IPHONEOS command and rejects versions above 12.0, and rejects strong load commands for AVFAudio or CoreHaptics. It fails if no Mach-O is found.

This catches an embedded helper/framework that could otherwise independently violate the iOS 12 deployment target even when the main executable passes. The gate is source-reviewed and its awk version/linkage predicates were exercised with representative shell fixtures; the full Codemagic job has not yet run.


### Full pthread_t guest object reservation

A further check against Apple's ILP32 definition found that the opaque pthread object itself is not just its 4-byte signature. The 32-bit Darwin record is 4-byte `long __sig`, a 4-byte cleanup-handler pointer, and `__PTHREAD_SIZE__ = 4088` opaque bytes: 4096 bytes total. The emulator previously allocated only the signature. It now reserves the complete 4096-byte guest object, initializes the cleanup-stack pointer to null, and asserts the field offsets and alignment. Scheduling state remains host-side; this change reserves guest ABI storage and does not claim full pthread cleanup-handler execution semantics.


### pthread_once synchronization correction

The earlier `pthread_once` implementation marked its control as complete before invoking the initializer, allowing a second guest thread to return while the first thread was still executing the routine. It now uses a host-side mutex per guest once-control:

- A caller acquires the per-control mutex before reading the once state.
- The first caller runs the guest initializer while holding that mutex and marks the control complete only after the routine returns.
- Other guest threads block on the same mutex, then re-check the state after the scheduler transfers ownership.
- Different once-controls use different locks, so nested initialization of distinct controls is not globally serialized.

This corrects the observable once-only race in the cooperative scheduler model. Recursive initialization of the same control remains undefined/deadlocking, as expected for an invalid recursive use. The change still needs compilation and a device-side concurrency test.

The larger pthread object allocation is checked: `pthread_create` now returns `EAGAIN` if the 4096-byte guest object cannot be allocated, before creating the emulated thread; `pthread_self` asserts explicitly if the main-thread object cannot be allocated rather than registering a null handle.


## ARMv6/ARMv7 C++ static-initialization guards

A source audit of the C++ ABI found that the libc shim exported `__cxa_atexit` and `__cxa_finalize`, but omitted all three one-time-construction guard functions. This is a direct compatibility gap for C++ code that initializes function-local static objects.

The implementation now follows the 32-bit Arm C++ ABI, not the generic 64-bit Itanium guard layout:

- Guard argument is a pointer to a 32-bit, 4-byte-aligned word.
- Bit 0 is the initialized flag; `__cxa_guard_release` sets it.
- `__cxa_guard_abort` releases the host-side semaphore without modifying the guard word; the ABI defines bit 0 as initialized and does not assign a protocol meaning to bit 1.
- A per-guard host mutex serializes competing guest threads; the guard word is rechecked after acquiring the mutex.
- The current owner thread is tracked so recursive initialization is diagnosed rather than silently treated as completed.

The exported functions are `__cxa_guard_acquire`, `__cxa_guard_release`, and `__cxa_guard_abort`. Unit tests cover the Arm guard-word bit semantics. They do not yet constitute a scheduler-level concurrency test, and no device run has confirmed this path.

The ABI choice is grounded in the Arm 32-bit C++ ABI specification, which explicitly defines a 32-bit guard word and `int *` signatures, and differs from the 64-bit Itanium ABI's 64-bit guard object.


### Objective-C `objc_msgSendSuper2_stret` export

The host-side `msg_send_super2()` helper already selected a dedicated structure-return implementation when the return type uses the ARM hidden-result-pointer ABI. That implementation preserves the hidden result pointer in `r0`, replaces the `objc_super *` argument in `r1` with the receiver, and dispatches with the superclass lookup context. A follow-up export-table audit found that the implementation had not been registered in the guest `libobjc` symbol table. `objc_msgSendSuper2_stret` is now imported into `src/objc.rs` and added to `FUNCTIONS` with its three-argument ABI signature, so guest ARM binaries can resolve the public entry point instead of failing symbol binding.

### ARMv7 Mach-O C++ exception-unwind boundary

Do not treat an iOS ARMv7 Mach-O image as an ELF image and do not assume it contains `.ARM.exidx`. The upstream LLVM Mach-O object-file configuration emits `__TEXT,__eh_frame`; compact-unwind-only output is selected for targets such as AArch64 and armv7k/watch ABI, but not ordinary 32-bit iOS device ARMv7. The actual exception semantics and language-independent unwinder for a bundled `libgcc_s.1.dylib` remain guest code: the emulator loads and executes that guest Mach-O rather than replacing it with a host-side fake unwinder.

The host compatibility surface needed by the Darwin libgcc unwinder includes `getsectdatafromheader()`. This shim is already exported from `libSystem`, matches the 32-bit Mach-O header/section model, looks up the requested segment and section in the loaded image, returns the slid guest address, and writes the section size. The generic Mach-O parser retains section names, segment names, addresses, and sizes, so `__eh_frame` remains discoverable without an ELF `.ARM.exidx` parser.

No host stubs have been added for `__cxa_throw`, `_Unwind_RaiseException`, or `__gxx_personality_v0`: adding isolated stubs would falsely advertise exception support without implementing stack unwinding, cleanup landing pads, and personality processing. The next evidence needed is the actual target IPA's imports and section inventory to establish whether the game exercises exception paths and which guest libgcc exports it uses.

### Darwin TLV (`thread_local`) destructor registration

The C++ ABI shim exports Darwin dyld's `_tlv_atexit(void (*destructor)(void *), void *object)` entry point used by Clang for thread-local C++ objects. The native dyld implementation consumes **two arguments and returns `void`**. Clang's generic Itanium-C++ code generator has also emitted a three-argument call shape (including `__dso_handle`) for this symbol; the trailing argument and return value are unused by the Darwin implementation, so the shim deliberately models the actual two-argument dyld callee. Registrations are stored per guest thread and invoked in reverse registration order when that thread exits, both after a normal start-routine return and through `pthread_exit()`. The `_tlv_exit()` process-exit hook drains the calling thread's TLV destructors before process-wide `__cxa_finalize(NULL)`. The pending list is removed before guest callbacks can run, and the callback count is snapshotted at finalization entry. This matches dyld's terminator-list loop and prevents a destructor that repeatedly registers another TLS object from keeping thread shutdown alive indefinitely. This is separate from process-wide `__cxa_atexit` and pthread-key destructors.

The compiler's Darwin code-generation distinction is important here: Darwin uses `_tlv_atexit` for TLS destructors rather than the non-Darwin `__cxa_thread_atexit` entry point. The argument count and return type were checked against the upstream Darwin dyld implementation and current Clang code generation.

### pthread handle lifetime

The pthread shim now releases its guest-allocated opaque `pthread_t` object after a successful `pthread_join()`. A detached thread releases its handle when its start routine returns or it calls `pthread_exit()`; detaching a thread that has already finished also consumes the handle immediately. The emulator retains its internal thread record for scheduler bookkeeping, but no longer retains the guest pthread object or its host lookup entry after the handle is consumed. Using a consumed `pthread_t` remains invalid, as required by the pthread lifecycle contract. `pthread_join()` also validates its optional result-output pointer before blocking, so an unmapped destination returns `EINVAL` instead of reaching the scheduler's infallible guest-memory write.

### pthread thread-specific-data destructor handling

The pthread key shim now invokes registered thread-specific-data destructors when a guest thread exits, both when its start routine returns normally and when it calls `pthread_exit()`. Values are cleared before entering each callback so the callback can safely query or repopulate its key. The implementation performs up to four passes, matching the POSIX/Darwin destructor-iteration contract; keys with null destructor functions do not trigger callbacks. Null values passed to `pthread_setspecific` remove the current thread's association, and invalid key values (including `pthread_key_delete`) are handled without host-side integer-conversion panics. Key creation validates the output pointer before publishing the new key.

The callback iteration order is the emulator's key-index order; POSIX leaves the order between different keys unspecified. This is thread-exit cleanup only: deleting a key does not invoke its destructor, consistent with the documented API contract. Process-wide `exit()` also drains the calling thread's TLV and pthread-key destructors before invoking the process-wide `__cxa_atexit`/`atexit` registry, so main-thread TLS objects are not skipped on the ordinary guest exit path.

### C++ static destructor registration

The same C++ ABI pass also replaced the previous no-op `__cxa_atexit` / `__cxa_finalize` stubs with a process-local destructor registry. Registrations retain the guest function, object pointer, DSO handle, and called state. Finalization walks registrations in reverse order, filters by DSO unless the caller passes null, and marks each callback before entering guest code so recursive finalization cannot invoke it twice.

This provides the basic Itanium/ARM C++ destructor-registration contract. The C `atexit()` shim now registers no-argument callbacks in the same LIFO list, preserving ordering relative to C++ destructors, and the guest `exit()` path invokes `__cxa_finalize(NULL)` before returning to the app picker or terminating headless execution. Other host shutdown routes that bypass guest `exit()` are not yet wired to finalization. Exception propagation through destructor callbacks is not independently validated.
