# HyperHLE-Reborn backport assessment for the iOS 12 host

Date: 2026-12-05

This note compares `KlugKlugTG/HyperHLE-Reborn` (branch `trunk`) with this repository's `ios12-codemagic-bootstrap` baseline. It is a research record, not a claim that the HyperHLE core can run on iOS 12.

## Executive decision

Keep the iOS 12 host and the mGBA ARM interpreter. Do not replace the CPU backend with HyperHLE's Dynarmic backend.

HyperHLE's iOS build script hard-codes `IPHONEOS_DEPLOYMENT_TARGET=15.0`; its iOS host is derived from Applesauce and its documented JIT workflow targets iOS 15+ (with different sideload/JIT paths by OS version). The Dynarmic backend is a JIT and requires executable-memory/JIT support. This is incompatible with the current iPad Air 1 / iOS 12.5.8 target as a direct drop-in.

## Component comparison

| Area | HyperHLE-Reborn | iDared iOS 12 branch | Backport decision |
| --- | --- | --- | --- |
| Guest CPU | Dynarmic A32 dynamic recompiler, C++ wrapper | mGBA-derived ARM interpreter, including ARMv7/Thumb-2/VFP/NEON extensions | Keep mGBA. Do not port Dynarmic or its iOS JIT patch. |
| iOS host | Applesauce-derived Swift host, shared SDL and runtime-loaded core dylibs | Existing UIKit/SDL host, static Rust core bootstrap | Keep existing host. Do not transplant Swift host wholesale. |
| EAGL / GLES | Much newer EAGL implementation, GLES 1/2/3 contexts, software VAO, buffer mapping, presentation/composition paths | Older EAGL implementation; GLES path is narrower | High-value source for carefully isolated graphics fixes. Not a file-level replacement. |
| CAEAGLLayer | Drawable-property ownership/copying, color-format helpers, scale/opacity behavior, transform-aware fullscreen-layer detection | Minimal drawable-property storage and simpler fullscreen-layer detection | Candidate for a small compatibility patch after confirming the game's requested drawable format and layer behavior. |
| OpenAL | Larger implementation with more extension and context-lifetime handling | Smaller OpenAL implementation with the common API surface | Candidate for targeted fixes after collecting the game's OpenAL calls/errors. Avoid wholesale replacement. |
| AudioToolbox | Includes AudioFileStream, more complete AudioFile and AudioConverter paths | No AudioFileStream module in the compared branch; narrower AudioFile implementation | Useful later if traces show the app calls these APIs. Not the first South Park target because its engine is known to use OpenAL/GSAudioEngine. |
| Other frameworks | Many newer compatibility implementations and app-specific fixes | Smaller early-iOS compatibility surface | Port only when a concrete guest call or crash identifies the missing behavior. |

## Relevant HyperHLE implementation details

- `src/cpu.rs` imports `touchHLE_dynarmic_wrapper`; this is not the same execution model as the mGBA interpreter in this repository.
- `platform/ios/scripts/build-rust.sh` sets the deployment target to 15.0 and links the JIT-oriented iOS core against modern system frameworks.
- `src/frameworks/opengles/eagl.rs` is substantially larger than the iOS 12 implementation and adds GLES2/GLES3 context creation, more presentation modes, layer rotation handling, and overlay-aware presentation.
- `src/frameworks/core_animation/ca_eagl_layer.rs` adds drawable-property helpers for `RetainedBacking` and `ColorFormat`, including RGBA8/RGB565/SRGBA8 handling, plus transform-aware fullscreen-layer detection.
- `src/frameworks/openal.rs` is materially larger and contains additional context/error/extension behavior. The two files share the basic OpenAL entry points, so selected behavior can be reviewed independently.
- HyperHLE has `src/frameworks/audio_toolbox/audio_file_stream.rs`; the current iOS 12 branch does not. This is a separate framework addition, not a drop-in patch.

## First isolated backport committed

Commit: `fa8f16a` — `fix(opengles): handle EAGL drawable unbinding`

The iOS 12 branch's `EAGLContext renderbufferStorage:fromDrawable:` previously asserted when the guest passed a nil drawable and asserted on an unexpected renderbuffer target. The HyperHLE implementation documents nil as a valid teardown/unbind operation. The research branch now:

- returns `false` for an invalid target rather than aborting the host;
- on nil drawable, reads the currently bound renderbuffer;
- removes that renderbuffer's drawable association and releases the retained drawable;
- returns success without allocating new storage.

This is a small API-semantics backport, not a wholesale EAGL replacement. Static source verification confirms the nil assertion is gone and the new branch is present. **It has not been compiled or run yet.**

A second isolated backport is committed:

Commit: `5a487c5` — `fix(openal): implement alcGetIntegerv`

The iOS 12 branch previously had `alcGetIntegerv` as `todo!()`, so any guest call would panic the host. The port now validates the output pointer and count, forwards the query to OpenAL Soft, copies the returned integer array into guest memory, and logs the result. This follows HyperHLE's implementation pattern while keeping the existing OpenAL state and host backend.

Static source verification confirms the former `todo!()` is replaced. **This change has not been compiled or exercised on-device.** Large positive counts and invalid guest memory still need runtime validation.

## South Park-specific priorities

The target is the original ARMv7-only South Park Mega Millionaire iOS app (bundle `com.mrgoodliving.SouthPark3-iPad`, version 1.4.0) on iPad Air 1 / iOS 12.5.8.

Prioritize evidence-driven checks in this order:

1. Capture the game's actual EAGL setup: requested rendering API, drawable color format, retained backing, renderbuffer dimensions, and presentation calls. The IPA audit confirms OpenGLES is linked and the binary contains GSEAGLView, but this alone does not prove which EAGL methods or formats are used at runtime.
2. Capture OpenAL entry points, extension queries, buffer formats, source state transitions, and the first non-zero ALC/AL error.
3. Check whether the app imports or calls AudioToolbox/AudioFileStream at all before adding that framework surface.
4. Use the Android/J2ME/Windows asset analysis to validate rendering and sound output independently of the emulator's CPU backend.

Do not assume the app needs GLES2/3 just because HyperHLE supports them. The old game may use an ES1 path; confirm from the binary or runtime trace first.

## Safe implementation policy

- Keep changes on a separate research/backport branch until each patch is reviewed against the iOS 12 source and its dependencies.
- Prefer small changes to `CAEAGLLayer` property handling or individual OpenAL semantics over copying whole HyperHLE files.
- Preserve the current mGBA interpreter and existing iOS 12 SDL/UIKit host.
- After each patch, build with the existing Codemagic workflow and test the exact South Park IPA. A successful compile alone does not establish game compatibility.

## Source references

- HyperHLE-Reborn README: https://github.com/KlugKlugTG/HyperHLE-Reborn/blob/trunk/README.md
- HyperHLE iOS build and JIT requirements: https://github.com/KlugKlugTG/HyperHLE-Reborn/blob/trunk/platform/ios/README.md
- iOS Rust build script: https://github.com/KlugKlugTG/HyperHLE-Reborn/blob/trunk/platform/ios/scripts/build-rust.sh
- CPU backend: https://github.com/KlugKlugTG/HyperHLE-Reborn/blob/trunk/src/cpu.rs
- EAGL implementation: https://github.com/KlugKlugTG/HyperHLE-Reborn/blob/trunk/src/frameworks/opengles/eagl.rs
- CAEAGLLayer implementation: https://github.com/KlugKlugTG/HyperHLE-Reborn/blob/trunk/src/frameworks/core_animation/ca_eagl_layer.rs
- OpenAL implementation: https://github.com/KlugKlugTG/HyperHLE-Reborn/blob/trunk/src/frameworks/openal.rs
