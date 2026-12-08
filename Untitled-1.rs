
Run Rust formatting and host-side tests
1m 46s
Show command
info: downloading component rustfmt
Diff in /Users/builder/clone/src/cpu/mgba_wrapper/build.rs:42:
             package_root.join(file).to_str().unwrap()
         );
     }
-    println!("cargo:rerun-if-changed={}", mgba_root.join("include/mgba/internal/arm/arm.h").to_str().unwrap());
-    println!("cargo:rerun-if-changed={}", mgba_root.join("include/mgba/internal/arm/isa-inlines.h").to_str().unwrap());
-    println!("cargo:rerun-if-changed={}", mgba_root.join("src/arm.c").to_str().unwrap());
+    println!(
+        "cargo:rerun-if-changed={}",
+        mgba_root
+            .join("include/mgba/internal/arm/arm.h")
+            .to_str()
+            .unwrap()
+    );
+    println!(
+        "cargo:rerun-if-changed={}",
+        mgba_root
+            .join("include/mgba/internal/arm/isa-inlines.h")
+            .to_str()
+            .unwrap()
+    );
+    println!(
+        "cargo:rerun-if-changed={}",
+        mgba_root.join("src/arm.c").to_str().unwrap()
+    );
     println!("cargo:rerun-if-changed={}", mgba_root.to_str().unwrap());
 }
 
Diff in /Users/builder/clone/src/abi.rs:12:
 //! See also: [crate::mem::SafeRead] and [crate::mem::SafeWrite].
 
 use crate::cpu::Cpu;
-use crate::mem::{ConstPtr, ConstVoidPtr, GuestUSize, Mem, MutPtr, MutVoidPtr, Ptr, SafeRead, SafeWrite};
+use crate::mem::{
+    ConstPtr, ConstVoidPtr, GuestUSize, Mem, MutPtr, MutVoidPtr, Ptr, SafeRead, SafeWrite,
+};
 use crate::Environment;
 
 /// The register number of the frame pointer in Apple's ABI.
Diff in /Users/builder/clone/src/abi.rs:422:
             *fake_reg = stack_word_ptr(stack_ptr, stack_offset)
                 .and_then(|ptr| mem.try_read(ptr))
                 .unwrap_or_else(|| {
-                    log!("Invalid guest stack read at SP={:#x}, word offset={stack_offset}", stack_ptr.to_bits());
+                    log!(
+                        "Invalid guest stack read at SP={:#x}, word offset={stack_offset}",
+                        stack_ptr.to_bits()
+                    );
                     0
                 });
         }
Diff in /Users/builder/clone/src/abi.rs:448:
 /// Calculate the final word offset after laying out arguments in order.
 /// Each pair contains (word count, alignment in words).
 fn argument_register_count(start_offset: usize, args: &[(usize, usize)]) -> usize {
-    args.iter().fold(start_offset, |offset, &(word_count, alignment)| {
-        align_argument_offset(offset, alignment).saturating_add(word_count)
-    })
+    args.iter()
+        .fold(start_offset, |offset, &(word_count, alignment)| {
+            align_argument_offset(offset, alignment).saturating_add(word_count)
+        })
 }
 
 /// Decrements the stack pointer to prepare for calling [write_next_arg]. Pass
Diff in /Users/builder/clone/src/abi.rs:853:
 
 #[cfg(test)]
 mod abi_argument_layout_tests {
-    use super::{align_argument_offset, argument_register_count, stack_words_to_allocate, GuestArg};
+    use super::{
+        align_argument_offset, argument_register_count, stack_words_to_allocate, GuestArg,
+    };
 
     #[test]
     fn double_word_arguments_start_at_even_word_offsets() {
Diff in /Users/builder/clone/src/abi.rs:901:
         use super::stack_word_ptr;
         use crate::mem::Ptr;
 
-        assert_eq!(stack_word_ptr(Ptr::from_bits(0x1000), 0).unwrap().to_bits(), 0x1000);
-        assert_eq!(stack_word_ptr(Ptr::from_bits(0x1000), 2).unwrap().to_bits(), 0x1008);
+        assert_eq!(
+            stack_word_ptr(Ptr::from_bits(0x1000), 0).unwrap().to_bits(),
+            0x1000
+        );
+        assert_eq!(
+            stack_word_ptr(Ptr::from_bits(0x1000), 2).unwrap().to_bits(),
+            0x1008
+        );
         assert!(stack_word_ptr(Ptr::from_bits(u32::MAX - 3), 1).is_none());
         assert!(stack_word_ptr(Ptr::from_bits(0x1000), usize::MAX).is_none());
     }
Diff in /Users/builder/clone/src/environment/airplay_sdk.rs:62:
     let start = text.addr;
     let end = code.addr + code.size;
     let mut code_bytes = vec![0; (end - start) as usize];
-    mem.copy_from_guest(
-        Ptr::<u8, false>::from_bits(start).cast(),
-        &mut code_bytes,
-    )
-    .unwrap();
+    mem.copy_from_guest(Ptr::<u8, false>::from_bits(start).cast(), &mut code_bytes)
+        .unwrap();
     let hash = code_bytes.iter().fold(HASH_SEED, |hash, &byte| {
         hash.wrapping_mul(31).wrapping_add(byte.into())
     });
Diff in /Users/builder/clone/src/environment/app_picker.rs:195:
         let entries = match std::fs::read_dir(source_dir) {
             Ok(entries) => entries,
             Err(e) => {
-                log!("Warning: Couldn't scan import directory {}: {}", source_dir.display(), e);
+                log!(
+                    "Warning: Couldn't scan import directory {}: {}",
+                    source_dir.display(),
+                    e
+                );
                 continue;
             }
         };
Diff in /Users/builder/clone/src/environment/app_picker.rs:244:
                     }
                 }
                 Err(e) => {
-                    log!("Warning: Couldn't scan Games directory {}: {}", apps_dir.display(), e);
+                    log!(
+                        "Warning: Couldn't scan Games directory {}: {}",
+                        apps_dir.display(),
+                        e
+                    );
                     continue;
                 }
             }
Diff in /Users/builder/clone/src/environment/app_picker.rs:251:
 
             if identical_to_existing {
                 if let Err(e) = std::fs::remove_file(&path) {
-                    log!("Warning: Couldn't remove duplicate {}: {}", path.display(), e);
+                    log!(
+                        "Warning: Couldn't remove duplicate {}: {}",
+                        path.display(),
+                        e
+                    );
                 }
                 continue;
             }
Diff in /Users/builder/clone/src/environment/app_picker.rs:778:
     Ok(environment.run_app_picker(|env| app_picker_inner(env, apps)))
 }
 
-fn app_picker_inner(
-    env: &mut Environment,
-    mut apps: Result<Vec<AppInfo>, String>,
-) -> PickerResult {
+fn app_picker_inner(env: &mut Environment, mut apps: Result<Vec<AppInfo>, String>) -> PickerResult {
     let mut option_args = Vec::new();
     // Note that objects are generally not released in this code, because they
     // don't need to be: the entire Environment is thrown away at the end.
Diff in /Users/builder/clone/src/environment/app_picker.rs:1166:
             )
         };
         if close_browser {
-            if browser_view != nil { () = msg![env; browser_view removeFromSuperview]; }
+            if browser_view != nil {
+                () = msg![env; browser_view removeFromSuperview];
+            }
             let mut host_obj = env.objc.borrow_mut::<AppPickerDelegateHostObject>(delegate);
             host_obj.file_browser_root = None;
             host_obj.file_browser_path = None;
Diff in /Users/builder/clone/src/environment/app_picker.rs:1178:
             if let (Some(root), Some(current)) = (root.clone(), current.clone()) {
                 if current != root {
                     let parent = current.parent().unwrap_or(&root).to_path_buf();
-                    if browser_view != nil { () = msg![env; browser_view removeFromSuperview]; }
-                    let (view, items) = build_file_browser(env, delegate, app_frame, &root, &parent);
+                    if browser_view != nil {
+                        () = msg![env; browser_view removeFromSuperview];
+                    }
+                    let (view, items) =
+                        build_file_browser(env, delegate, app_frame, &root, &parent);
                     let mut host_obj = env.objc.borrow_mut::<AppPickerDelegateHostObject>(delegate);
                     host_obj.file_browser_path = Some(parent);
                     host_obj.file_browser_items = items;
Diff in /Users/builder/clone/src/environment/app_picker.rs:1192:
         }
         if let (Some(index), Some(root), Some(current)) = (clicked, root.clone(), current.clone()) {
             if let Some(selected) = items.get(index).cloned() {
-                let is_app = selected.extension().and_then(OsStr::to_str).map_or(false, |e| e.eq_ignore_ascii_case("app"));
+                let is_app = selected
+                    .extension()
+                    .and_then(OsStr::to_str)
+                    .map_or(false, |e| e.eq_ignore_ascii_case("app"));
                 if selected.is_dir() && !is_app {
-                    if browser_view != nil { () = msg![env; browser_view removeFromSuperview]; }
-                    let (view, items) = build_file_browser(env, delegate, app_frame, &root, &selected);
+                    if browser_view != nil {
+                        () = msg![env; browser_view removeFromSuperview];
+                    }
+                    let (view, items) =
+                        build_file_browser(env, delegate, app_frame, &root, &selected);
                     let mut host_obj = env.objc.borrow_mut::<AppPickerDelegateHostObject>(delegate);
                     host_obj.file_browser_path = Some(selected);
                     host_obj.file_browser_items = items;
Diff in /Users/builder/clone/src/environment/app_picker.rs:1206:
                     match import_game_into_games(&selected, &root) {
                         Ok(()) => {
                             echo!("Imported {} into Games.", selected.display());
-                            if browser_view != nil { () = msg![env; browser_view removeFromSuperview]; }
+                            if browser_view != nil {
+                                () = msg![env; browser_view removeFromSuperview];
+                            }
                             break None;
                         }
                         Err(error) => {
Diff in /Users/builder/clone/src/environment/app_picker.rs:1213:
                             echo!("Couldn't import {}: {}", selected.display(), error);
-                            if browser_view != nil { () = msg![env; browser_view removeFromSuperview]; }
-                            let (view, items) = build_file_browser(env, delegate, app_frame, &root, &current);
-                            let mut host_obj = env.objc.borrow_mut::<AppPickerDelegateHostObject>(delegate);
+                            if browser_view != nil {
+                                () = msg![env; browser_view removeFromSuperview];
+                            }
+                            let (view, items) =
+                                build_file_browser(env, delegate, app_frame, &root, &current);
+                            let mut host_obj =
+                                env.objc.borrow_mut::<AppPickerDelegateHostObject>(delegate);
                             host_obj.file_browser_items = items;
                             host_obj.file_browser_view = view;
                             drop(host_obj);
Diff in /Users/builder/clone/src/environment/app_picker.rs:1681:
 }
 
 /// Native UIKit file browser used by the iOS 12 legacy picker.
-fn build_file_browser(env: &mut Environment, delegate: id, frame: CGRect, root: &Path, current: &Path) -> (id, Vec<PathBuf>) {
+fn build_file_browser(
+    env: &mut Environment,
+    delegate: id,
+    frame: CGRect,
+    root: &Path,
+    current: &Path,
+) -> (id, Vec<PathBuf>) {
     let view: id = msg_class![env; UIView alloc];
-    let view_frame = CGRect { origin: CGPoint { x: 0.0, y: 0.0 }, size: frame.size };
+    let view_frame = CGRect {
+        origin: CGPoint { x: 0.0, y: 0.0 },
+        size: frame.size,
+    };
     let view: id = msg![env; view initWithFrame:view_frame];
     let bg: id = msg_class![env; UIColor darkGrayColor];
     () = msg![env; view setBackgroundColor:bg];
Diff in /Users/builder/clone/src/environment/app_picker.rs:1690:
 
     let relative = current.strip_prefix(root).unwrap_or(Path::new(""));
-    let heading = if relative.as_os_str().is_empty() { "iDared Files".to_owned() }
-        else { format!("iDared Files / {}", relative.display()) };
+    let heading = if relative.as_os_str().is_empty() {
+        "iDared Files".to_owned()
+    } else {
+        format!("iDared Files / {}", relative.display())
+    };
     let title: id = msg_class![env; UILabel alloc];
     let title: id = msg![env; title initWithFrame:(CGRect {
         origin: CGPoint { x: 12.0, y: 12.0 },
Diff in /Users/builder/clone/src/environment/app_picker.rs:1702:
     () = msg![env; title setTextColor:white];
     () = msg![env; view addSubview:title];
 
-    for (i, (label, selector_name)) in [("Back", "fileBrowserGoBack"), ("Close", "fileBrowserClose")].iter().enumerate() {
+    for (i, (label, selector_name)) in
+        [("Back", "fileBrowserGoBack"), ("Close", "fileBrowserClose")]
+            .iter()
+            .enumerate()
+    {
         let button: id = msg_class![env; UIButton buttonWithType:UIButtonTypeRoundedRect];
         let text = ns_string::get_static_str(env, label);
         () = msg![env; button setTitle:text forState:UIControlStateNormal];
Diff in /Users/builder/clone/src/environment/app_picker.rs:1718:
     let scroll: id = msg_class![env; UIScrollView alloc];
     let scroll_frame = CGRect {
         origin: CGPoint { x: 0.0, y: 92.0 },
-        size: CGSize { width: frame.size.width, height: (frame.size.height - 92.0).max(0.0) },
+        size: CGSize {
+            width: frame.size.width,
+            height: (frame.size.height - 92.0).max(0.0),
+        },
     };
     let scroll: id = msg![env; scroll initWithFrame:scroll_frame];
     let mut items = Vec::new();
Diff in /Users/builder/clone/src/environment/app_picker.rs:1729:
                 Ok(kind) => kind,
                 Err(_) => continue,
             };
-            if kind.is_symlink() { continue; }
-            let is_ipa = path.extension().and_then(OsStr::to_str).map_or(false, |e| e.eq_ignore_ascii_case("ipa"));
-            if kind.is_dir() || (kind.is_file() && is_ipa) { items.push(path); }
+            if kind.is_symlink() {
+                continue;
+            }
+            let is_ipa = path
+                .extension()
+                .and_then(OsStr::to_str)
+                .map_or(false, |e| e.eq_ignore_ascii_case("ipa"));
+            if kind.is_dir() || (kind.is_file() && is_ipa) {
+                items.push(path);
+            }
         }
     }
     items.sort_by_key(|p| {
Diff in /Users/builder/clone/src/environment/app_picker.rs:1738:
-        let app = p.extension().and_then(OsStr::to_str).map_or(false, |e| e.eq_ignore_ascii_case("app"));
-        (!(p.is_dir() && !app), p.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default())
+        let app = p
+            .extension()
+            .and_then(OsStr::to_str)
+            .map_or(false, |e| e.eq_ignore_ascii_case("app"));
+        (
+            !(p.is_dir() && !app),
+            p.file_name()
+                .map(|n| n.to_string_lossy().to_lowercase())
+                .unwrap_or_default(),
+        )
     });
     const ROW: f32 = 46.0;
     for (index, path) in items.iter().enumerate() {
Diff in /Users/builder/clone/src/environment/app_picker.rs:1743:
-        let name = path.file_name().map(|n| n.to_string_lossy()).unwrap_or_default();
-        let is_app = path.extension().and_then(OsStr::to_str).map_or(false, |e| e.eq_ignore_ascii_case("app"));
-        let label = if path.is_dir() && !is_app { format!("{}/", name) } else { name.into_owned() };
+        let name = path
+            .file_name()
+            .map(|n| n.to_string_lossy())
+            .unwrap_or_default();
+        let is_app = path
+            .extension()
+            .and_then(OsStr::to_str)
+            .map_or(false, |e| e.eq_ignore_ascii_case("app"));
+        let label = if path.is_dir() && !is_app {
+            format!("{}/", name)
+        } else {
+            name.into_owned()
+        };
         let button: id = msg_class![env; UIButton buttonWithType:UIButtonTypeRoundedRect];
         let text = ns_string::from_rust_string(env, label);
         () = msg![env; button setTitle:text forState:UIControlStateNormal];
Diff in /Users/builder/clone/src/environment/app_picker.rs:1768:
     for entry in std::fs::read_dir(source)? {
         let entry = entry?;
         let kind = entry.file_type()?;
-        if kind.is_symlink() { continue; }
+        if kind.is_symlink() {
+            continue;
+        }
         let target = destination.join(entry.file_name());
-        if kind.is_dir() { copy_directory_without_symlinks(&entry.path(), &target)?; }
-        else if kind.is_file() { std::fs::copy(entry.path(), target)?; }
+        if kind.is_dir() {
+            copy_directory_without_symlinks(&entry.path(), &target)?;
+        } else if kind.is_file() {
+            std::fs::copy(entry.path(), target)?;
+        }
     }
     Ok(())
 }
Diff in /Users/builder/clone/src/environment/app_picker.rs:1779:
 fn import_game_into_games(source: &Path, root: &Path) -> Result<(), String> {
     let source = source.canonicalize().map_err(|e| e.to_string())?;
     let root = root.canonicalize().map_err(|e| e.to_string())?;
-    if !source.starts_with(&root) { return Err("Selected item is outside iDared Documents.".to_owned()); }
+    if !source.starts_with(&root) {
+        return Err("Selected item is outside iDared Documents.".to_owned());
+    }
     let ext = source.extension().and_then(OsStr::to_str).unwrap_or("");
     if !ext.eq_ignore_ascii_case("ipa") && !ext.eq_ignore_ascii_case("app") {
         return Err("Only .ipa files and .app bundles can be imported.".to_owned());
Diff in /Users/builder/clone/src/environment/app_picker.rs:1796:
         let mut suffix = 2;
         loop {
             let candidate = games.join(format!("{} ({}).{}", stem, suffix, ext));
-            if !candidate.exists() { destination = candidate; break; }
+            if !candidate.exists() {
+                destination = candidate;
+                break;
+            }
             suffix += 1;
         }
     }
Diff in /Users/builder/clone/src/environment.rs:664:
                             .iter_mut()
                             .map(|tuple| {
                                 let value = env.mem.cstr_at_utf8_owned(*tuple.1).unwrap();
-                                [
-                                    std::str::from_utf8(tuple.0).unwrap(),
-                                    "=",
-                                    value.as_str(),
-                                ]
-                                .concat()
+                                [std::str::from_utf8(tuple.0).unwrap(), "=", value.as_str()]
+                                    .concat()
                             })
                             .collect();
                         let envp_ref_list: Vec<&str> =
Diff in /Users/builder/clone/src/environment.rs:1731:
             }
 
             for bin in &self.bins {
-                let pc_sections: Vec<_> = bin.sections.iter()
-                    .filter(|section| pc >= section.addr && pc < section.addr.saturating_add(section.size))
-                    .map(|section| format!("{} [{:#010x}..{:#010x})", section.name, section.addr, section.addr.saturating_add(section.size)))
+                let pc_sections: Vec<_> = bin
+                    .sections
+                    .iter()
+                    .filter(|section| {
+                        pc >= section.addr && pc < section.addr.saturating_add(section.size)
+                    })
+                    .map(|section| {
+                        format!(
+                            "{} [{:#010x}..{:#010x})",
+                            section.name,
+                            section.addr,
+                            section.addr.saturating_add(section.size)
+                        )
+                    })
                     .collect();
                 if !pc_sections.is_empty() {
                     log!(
Diff in /Users/builder/clone/src/frameworks/audio_toolbox/audio_queue.rs:29:
 use crate::frameworks::foundation::ns_run_loop;
 use crate::frameworks::foundation::ns_string::get_static_str;
 use crate::mem::{
-    guest_size_of, ConstPtr, ConstVoidPtr, GuestUSize, Mem, MutPtr, MutVoidPtr, Ptr, SafeRead, SafeWrite,
+    guest_size_of, ConstPtr, ConstVoidPtr, GuestUSize, Mem, MutPtr, MutVoidPtr, Ptr, SafeRead,
+    SafeWrite,
 };
 use crate::objc::msg;
 use crate::Environment;
Diff in /Users/builder/clone/src/frameworks/audio_toolbox/audio_queue.rs:563:
 
     if in_property_id == kAudioQueueProperty_MagicCookie && !in_property_data.is_null() {
         let mut cookie = vec![0; in_data_size as usize];
-        env.mem.copy_from_guest(in_property_data, &mut cookie).unwrap();
+        env.mem
+            .copy_from_guest(in_property_data, &mut cookie)
+            .unwrap();
         let host_object = State::get(&mut env.framework_state)
             .audio_queues
             .get_mut(&in_aq)
Diff in /Users/builder/clone/src/frameworks/audio_toolbox/audio_queue.rs:640:
     audio_data_byte_size: GuestUSize,
 ) -> (ALenum, ALsizei, Vec<u8>) {
     let mut data = vec![0; audio_data_byte_size as usize];
-    mem.copy_from_guest(audio_data.cast_const().cast(), &mut data).unwrap();
+    mem.copy_from_guest(audio_data.cast_const().cast(), &mut data)
+        .unwrap();
     let data_slice = data.as_slice();
 
     assert!(is_supported_audio_format(format));
Diff in /Users/builder/clone/src/frameworks/audio_toolbox/audio_session.rs:141:
 
     let result = 0; // success
     let mut output_bytes = vec![0; io_data_size_value as usize];
-    env.mem.copy_from_guest(out_data.cast_const(), &mut output_bytes).unwrap();
+    env.mem
+        .copy_from_guest(out_data.cast_const(), &mut output_bytes)
+        .unwrap();
     log_dbg!(
         "AudioSessionGetProperty({:?}, {:?} ({:?}), {:?} ({:?})) -> {:?})",
         in_ID,
Diff in /Users/builder/clone/src/frameworks/core_animation/ca_layer.rs:203:
         "_kCAFilterTrilinear",
         HostConstant::NSString(kCAFilterTrilinear),
     ),
-    ("_kCAGravityResize", HostConstant::NSString(kCAGravityResize)),
-    ("_kCAGravityResizeAspect", HostConstant::NSString(kCAGravityResizeAspect)),
-    ("_kCAGravityResizeAspectFill", HostConstant::NSString(kCAGravityResizeAspectFill)),
-    ("_kCAGravityCenter", HostConstant::NSString(kCAGravityCenter)),
+    (
+        "_kCAGravityResize",
+        HostConstant::NSString(kCAGravityResize),
+    ),
+    (
+        "_kCAGravityResizeAspect",
+        HostConstant::NSString(kCAGravityResizeAspect),
+    ),
+    (
+        "_kCAGravityResizeAspectFill",
+        HostConstant::NSString(kCAGravityResizeAspectFill),
+    ),
+    (
+        "_kCAGravityCenter",
+        HostConstant::NSString(kCAGravityCenter),
+    ),
     ("_kCAGravityTop", HostConstant::NSString(kCAGravityTop)),
-    ("_kCAGravityBottom", HostConstant::NSString(kCAGravityBottom)),
+    (
+        "_kCAGravityBottom",
+        HostConstant::NSString(kCAGravityBottom),
+    ),
     ("_kCAGravityLeft", HostConstant::NSString(kCAGravityLeft)),
     ("_kCAGravityRight", HostConstant::NSString(kCAGravityRight)),
-    ("_kCAGravityTopLeft", HostConstant::NSString(kCAGravityTopLeft)),
-    ("_kCAGravityTopRight", HostConstant::NSString(kCAGravityTopRight)),
-    ("_kCAGravityBottomLeft", HostConstant::NSString(kCAGravityBottomLeft)),
-    ("_kCAGravityBottomRight", HostConstant::NSString(kCAGravityBottomRight)),
+    (
+        "_kCAGravityTopLeft",
+        HostConstant::NSString(kCAGravityTopLeft),
+    ),
+    (
+        "_kCAGravityTopRight",
+        HostConstant::NSString(kCAGravityTopRight),
+    ),
+    (
+        "_kCAGravityBottomLeft",
+        HostConstant::NSString(kCAGravityBottomLeft),
+    ),
+    (
+        "_kCAGravityBottomRight",
+        HostConstant::NSString(kCAGravityBottomRight),
+    ),
 ];
 
 pub const CLASSES: ClassExports = objc_classes! {
Diff in /Users/builder/clone/src/frameworks/core_foundation/cf_array.rs:12:
 use super::{CFIndex, CFRange};
 use crate::abi::{CallFromHost, GuestFunction};
 use crate::dyld::{export_c_func, ConstantExports, FunctionExports, HostConstant};
+use crate::frameworks::foundation::ns_array;
 use crate::frameworks::foundation::NSUInteger;
 use crate::mem::{ConstPtr, ConstVoidPtr, MutVoidPtr};
-use crate::frameworks::foundation::ns_array;
-use crate::objc::{id, msg, msg_class, retain, Class, nil};
+use crate::objc::{id, msg, msg_class, nil, retain, Class};
 use crate::Environment;
 
 #[allow(dead_code)]
Diff in /Users/builder/clone/src/frameworks/core_graphics/cg_bitmap_context.rs:162:
     let (r, g, b, a) = pixel_offsets(&bitmap_data);
     let row_byte_count = bitmap_data.bytes_per_row * bitmap_data.height;
     let mut row_bytes = vec![0; row_byte_count as usize];
-    env.mem.copy_from_guest(bitmap_data.data.cast_const().cast(), &mut row_bytes)
+    env.mem
+        .copy_from_guest(bitmap_data.data.cast_const().cast(), &mut row_bytes)
         .expect("CGBitmapContext pixels are outside guest memory");
     let mut pixels = Vec::with_capacity((bitmap_data.width * bitmap_data.height * 4) as usize);
     // A 0x0 context has no rows (and may have 0 bytes per row).
Diff in /Users/builder/clone/src/frameworks/core_graphics/cg_bitmap_context.rs:783:
     assert!(make_context(2, 2, CGAffineTransformIdentity, &mut mem)
         .iter_transformed_pixels(square_2x2_at_0_0)
         .eq(upright_square_2x2_at_0_0.into_iter()));
+    assert!(make_context(
+        2,
+        2,
+        CGAffineTransform::make_translation(-2.0, -2.0),
+        &mut mem
+    )
+    .iter_transformed_pixels(square_2x2_at_2_2)
+    .eq(upright_square_2x2_at_0_0.into_iter()));
+    assert!(make_context(
+        2,
+        2,
+        CGAffineTransform::make_translation(-1.0, -1.0),
+        &mut mem
+    )
+    .iter_transformed_pixels(square_2x2_at_2_2)
+    .eq(corner_pixel_of_upright_square_2x2_at_1_1.into_iter()));
     assert!(
-        make_context(2, 2, CGAffineTransform::make_translation(-2.0, -2.0), &mut mem)
-            .iter_transformed_pixels(square_2x2_at_2_2)
+        make_context(2, 2, CGAffineTransform::make_scale(0.5, 0.5), &mut mem)
+            .iter_transformed_pixels(square_4x4_at_0_0)
             .eq(upright_square_2x2_at_0_0.into_iter())
     );
     assert!(
Diff in /Users/builder/clone/src/frameworks/core_graphics/cg_bitmap_context.rs:792:
-        make_context(2, 2, CGAffineTransform::make_translation(-1.0, -1.0), &mut mem)
-            .iter_transformed_pixels(square_2x2_at_2_2)
-            .eq(corner_pixel_of_upright_square_2x2_at_1_1.into_iter())
+        make_context(2, 2, rotation_by_180deg.translate(-2.0, -2.0), &mut mem)
+            .iter_transformed_pixels(square_2x2_at_0_0)
+            .eq(inverted_square_2x2_at_0_0.into_iter())
     );
-    assert!(make_context(2, 2, CGAffineTransform::make_scale(0.5, 0.5), &mut mem)
-        .iter_transformed_pixels(square_4x4_at_0_0)
-        .eq(upright_square_2x2_at_0_0.into_iter()));
-    assert!(make_context(2, 2, rotation_by_180deg.translate(-2.0, -2.0), &mut mem)
-        .iter_transformed_pixels(square_2x2_at_0_0)
-        .eq(inverted_square_2x2_at_0_0.into_iter()));
 }
 
 /// Implementation of `CGContextFillRect` (`clear` == [false]) and
Diff in /Users/builder/clone/src/frameworks/core_graphics/cg_data_provider.rs:140:
         }
         assert!(read <= chunk_size); // safeguard
         let mut chunk_bytes = vec![0; read as usize];
-        env.mem.copy_from_guest(chunk.cast_const().cast(), &mut chunk_bytes)
+        env.mem
+            .copy_from_guest(chunk.cast_const().cast(), &mut chunk_bytes)
             .expect("CGDataProvider callback returned data outside guest memory");
         bytes.extend_from_slice(&chunk_bytes);
     }
Diff in /Users/builder/clone/src/frameworks/core_graphics/cg_data_provider.rs:209:
     match *env.objc.borrow(provider) {
         CGDataProviderHostObject::DataWithSize { data, size, .. } => {
             let mut bytes = vec![0; size as usize];
-            env.mem.copy_from_guest(data, &mut bytes)
+            env.mem
+                .copy_from_guest(data, &mut bytes)
                 .expect("CGDataProvider data is outside guest memory");
             bytes
         }
Diff in /Users/builder/clone/src/frameworks/core_graphics/cg_data_provider.rs:216:
-        CGDataProviderHostObject::CGImage(cg_image) => {
-            cg_image::borrow_image(&env.objc, cg_image).pixels().to_vec()
-        }
+        CGDataProviderHostObject::CGImage(cg_image) => cg_image::borrow_image(&env.objc, cg_image)
+            .pixels()
+            .to_vec(),
         CGDataProviderHostObject::CFData(cf_data) => {
             let data = CFDataGetBytePtr(env, cf_data);
             let size = CFDataGetLength(env, cf_data);
Diff in /Users/builder/clone/src/frameworks/core_graphics/cg_data_provider.rs:222:
             let size: GuestUSize = size.try_into().unwrap();
             let mut bytes = vec![0; size as usize];
-            env.mem.copy_from_guest(data.cast(), &mut bytes)
+            env.mem
+                .copy_from_guest(data.cast(), &mut bytes)
                 .expect("CFData bytes are outside guest memory");
             bytes
         }
Diff in /Users/builder/clone/src/frameworks/core_graphics/cg_layer.rs:67:
     );
     CGColorSpaceRelease(env, color_space);
     let (_, _, data) = get_data(&env.objc, layer_context);
-    env.mem.fill_guest(data.cast(), width * height * 4, 0).unwrap();
+    env.mem
+        .fill_guest(data.cast(), width * height * 4, 0)
+        .unwrap();
 
     let class = env.objc.get_known_class("_touchHLE_CGLayer", &mut env.mem);
     let host_object = CGLayerHostObject {
Diff in /Users/builder/clone/src/frameworks/foundation/ns_property_list_serialization.rs:304:
     } else if class == env.objc.get_known_class("NSData", &mut env.mem) {
         let data = env.objc.borrow::<NSDataHostObject>(plist);
         let mut buffer = vec![0; data.length as usize];
-        env.mem.copy_from_guest(data.bytes.cast_const(), &mut buffer).unwrap();
+        env.mem
+            .copy_from_guest(data.bytes.cast_const(), &mut buffer)
+            .unwrap();
         Value::Data(buffer)
     } else if class == env.objc.get_known_class("NSDate", &mut env.mem) {
         let date = env.objc.borrow::<NSDateHostObject>(plist);
Diff in /Users/builder/clone/src/frameworks/foundation.rs:74:
 /// NSString keys used by NSHTTPCookie property dictionaries.
 const HTTP_COOKIE_CONSTANTS: ConstantExports = &[
     ("_NSHTTPCookieComment", HostConstant::NSString("Comment")),
-    ("_NSHTTPCookieCommentURL", HostConstant::NSString("CommentURL")),
+    (
+        "_NSHTTPCookieCommentURL",
+        HostConstant::NSString("CommentURL"),
+    ),
     ("_NSHTTPCookieDiscard", HostConstant::NSString("Discard")),
     ("_NSHTTPCookieDomain", HostConstant::NSString("Domain")),
     ("_NSHTTPCookieExpires", HostConstant::NSString("Expires")),
Diff in /Users/builder/clone/src/frameworks/foundation.rs:81:
     ("_NSHTTPCookieMaximumAge", HostConstant::NSString("Max-Age")),
     ("_NSHTTPCookieName", HostConstant::NSString("Name")),
-    ("_NSHTTPCookieOriginURL", HostConstant::NSString("OriginURL")),
+    (
+        "_NSHTTPCookieOriginURL",
+        HostConstant::NSString("OriginURL"),
+    ),
     ("_NSHTTPCookiePath", HostConstant::NSString("Path")),
     ("_NSHTTPCookiePort", HostConstant::NSString("Port")),
     ("_NSHTTPCookieSecure", HostConstant::NSString("Secure")),
Diff in /Users/builder/clone/src/frameworks/media_player.rs:18:
 
 /// Common MPMediaItem dictionary keys used by legacy media APIs.
 pub const CONSTANTS: ConstantExports = &[
-    ("_MPMediaItemPropertyArtist", HostConstant::NSString("artist")),
-    ("_MPMediaItemPropertyIsCompilation", HostConstant::NSString("isCompilation")),
-    ("_MPMediaItemPropertyPlaybackDuration", HostConstant::NSString("playbackDuration")),
-    ("_MPMediaItemPropertyMediaType", HostConstant::NSString("mediaType")),
+    (
+        "_MPMediaItemPropertyArtist",
+        HostConstant::NSString("artist"),
+    ),
+    (
+        "_MPMediaItemPropertyIsCompilation",
+        HostConstant::NSString("isCompilation"),
+    ),
+    (
+        "_MPMediaItemPropertyPlaybackDuration",
+        HostConstant::NSString("playbackDuration"),
+    ),
+    (
+        "_MPMediaItemPropertyMediaType",
+        HostConstant::NSString("mediaType"),
+    ),
     ("_MPMediaItemPropertyGenre", HostConstant::NSString("genre")),
-    ("_MPMediaItemPropertyAlbumTrackNumber", HostConstant::NSString("albumTrackNumber")),
-    ("_MPMediaItemPropertyAlbumArtist", HostConstant::NSString("albumArtist")),
-    ("_MPMediaItemPropertyAlbumTrackCount", HostConstant::NSString("albumTrackCount")),
+    (
+        "_MPMediaItemPropertyAlbumTrackNumber",
+        HostConstant::NSString("albumTrackNumber"),
+    ),
+    (
+        "_MPMediaItemPropertyAlbumArtist",
+        HostConstant::NSString("albumArtist"),
+    ),
+    (
+        "_MPMediaItemPropertyAlbumTrackCount",
+        HostConstant::NSString("albumTrackCount"),
+    ),
     ("_MPMediaItemPropertyTitle", HostConstant::NSString("title")),
-    ("_MPMediaItemPropertyLyrics", HostConstant::NSString("lyrics")),
-    ("_MPMediaItemPropertyComposer", HostConstant::NSString("composer")),
-    ("_MPMediaItemPropertyAlbumTitle", HostConstant::NSString("albumTitle")),
-    ("_MPMediaItemPropertyPersistentID", HostConstant::NSString("persistentID")),
-    ("_MPMediaItemPropertyDiscNumber", HostConstant::NSString("discNumber")),
-    ("_MPMediaItemPropertyDiscCount", HostConstant::NSString("discCount")),
+    (
+        "_MPMediaItemPropertyLyrics",
+        HostConstant::NSString("lyrics"),
+    ),
+    (
+        "_MPMediaItemPropertyComposer",
+        HostConstant::NSString("composer"),
+    ),
+    (
+        "_MPMediaItemPropertyAlbumTitle",
+        HostConstant::NSString("albumTitle"),
+    ),
+    (
+        "_MPMediaItemPropertyPersistentID",
+        HostConstant::NSString("persistentID"),
+    ),
+    (
+        "_MPMediaItemPropertyDiscNumber",
+        HostConstant::NSString("discNumber"),
+    ),
+    (
+        "_MPMediaItemPropertyDiscCount",
+        HostConstant::NSString("discCount"),
+    ),
 ];
 
 pub const DYLIB: crate::dyld::HostDylib = crate::dyld::HostDylib {
Diff in /Users/builder/clone/src/frameworks/openal.rs:20:
 };
 use crate::dyld::{export_c_func, FunctionExports, HostDylib};
 use crate::libc::string::strcmp;
-use crate::mem::{ConstPtr, ConstVoidPtr, GuestUSize, Mem, MutPtr, MutVoidPtr, Ptr, SafeRead, SafeWrite};
+use crate::mem::{
+    ConstPtr, ConstVoidPtr, GuestUSize, Mem, MutPtr, MutVoidPtr, Ptr, SafeRead, SafeWrite,
+};
 use crate::Environment;
 use std::collections::{HashMap, HashSet};
 use std::ffi::{CStr, CString};
Diff in /Users/builder/clone/src/frameworks/openal.rs:71:
     let byte_count = count.checked_mul(std::mem::size_of::<T>()).unwrap();
     assert!(std::mem::size_of::<T>() != 0);
     let mut values = Vec::<T>::with_capacity(count);
-    let output = unsafe {
-        std::slice::from_raw_parts_mut(values.as_mut_ptr().cast::<u8>(), byte_count)
-    };
-    mem.copy_from_guest(ConstVoidPtr::from_bits(ptr.to_bits()), output).unwrap();
+    let output =
+        unsafe { std::slice::from_raw_parts_mut(values.as_mut_ptr().cast::<u8>(), byte_count) };
+    mem.copy_from_guest(ConstVoidPtr::from_bits(ptr.to_bits()), output)
+        .unwrap();
     unsafe { values.set_len(count) };
     values
 }
Diff in /Users/builder/clone/src/frameworks/openal.rs:81:
 
 /// Copy an OpenAL output array back into guest memory after the host call.
-fn write_guest_array<T: SafeWrite>(
-    mem: &mut Mem,
-    ptr: MutPtr<T>,
-    values: &[T],
-) {
-    let byte_count = values
-        .len()
-        .checked_mul(std::mem::size_of::<T>())
-        .unwrap();
+fn write_guest_array<T: SafeWrite>(mem: &mut Mem, ptr: MutPtr<T>, values: &[T]) {
+    let byte_count = values.len().checked_mul(std::mem::size_of::<T>()).unwrap();
     assert!(std::mem::size_of::<T>() != 0);
-    let input = unsafe {
-        std::slice::from_raw_parts(values.as_ptr().cast::<u8>(), byte_count)
-    };
+    let input = unsafe { std::slice::from_raw_parts(values.as_ptr().cast::<u8>(), byte_count) };
     mem.copy_to_guest(ptr.cast(), input).unwrap();
 }
 
Diff in /Users/builder/clone/src/frameworks/openal.rs:296:
         attr_list_storage.resize(count, 0);
         let copy_size = list_size as usize;
         let attr_bytes = unsafe {
-            std::slice::from_raw_parts_mut(
-                attr_list_storage.as_mut_ptr().cast::<u8>(),
-                copy_size,
-            )
+            std::slice::from_raw_parts_mut(attr_list_storage.as_mut_ptr().cast::<u8>(), copy_size)
         };
-        env.mem.copy_from_guest(attr_list.cast(), attr_bytes).unwrap();
+        env.mem
+            .copy_from_guest(attr_list.cast(), attr_bytes)
+            .unwrap();
         attr_list_storage.as_ptr()
     };
 
Diff in /Users/builder/clone/src/frameworks/openal.rs:472:
     func_name: ConstPtr<u8>,
 ) -> MutVoidPtr {
     let Some(func_name) = env.mem.try_cstr_at_utf8_owned(func_name) else {
-        log!("Warning: alcGetProcAddress() received an invalid guest function name, returning NULL");
+        log!(
+            "Warning: alcGetProcAddress() received an invalid guest function name, returning NULL"
+        );
         return Ptr::null();
     };
     let mangled_func_name = format!("_{}", func_name);
Diff in /Users/builder/clone/src/frameworks/openal.rs:479:
     if !mangled_func_name.starts_with("_al") {
-        log!("Warning: alcGetProcAddress() received an invalid OpenAL function name, returning NULL");
+        log!(
+            "Warning: alcGetProcAddress() received an invalid OpenAL function name, returning NULL"
+        );
         return Ptr::null();
     }
 
Diff in /Users/builder/clone/src/frameworks/openal.rs:495:
             }
             return Ptr::null();
         }
-        log!("Warning: requested OpenAL procedure {} is not implemented; returning NULL", mangled_func_name);
+        log!(
+            "Warning: requested OpenAL procedure {} is not implemented; returning NULL",
+            mangled_func_name
+        );
         Ptr::null()
     }
 }
Diff in /Users/builder/clone/src/frameworks/openal.rs:1017:
     enum_name: ConstPtr<u8>,
 ) -> ALenum {
     let Some(name) = env.mem.try_cstr_at_utf8_owned(enum_name) else {
-        log!("Warning: alcGetEnumValue({:?}): invalid guest string, returning 0", enum_name);
+        log!(
+            "Warning: alcGetEnumValue({:?}): invalid guest string, returning 0",
+            enum_name
+        );
         return 0;
     };
     let Ok(name) = CString::new(name) else {
Diff in /Users/builder/clone/src/frameworks/openal.rs:1049:
         b"ALC_CAPTURE_DEFAULT_DEVICE_SPECIFIER" => 0x0311,
         b"ALC_CAPTURE_SAMPLES" => 0x0312,
         _ => {
-            log!("Warning: alcGetEnumValue({:?}): unknown ALC enum, returning 0", name);
+            log!(
+                "Warning: alcGetEnumValue({:?}): unknown ALC enum, returning 0",
+                name
+            );
             0
         }
     };
Diff in /Users/builder/clone/src/frameworks/openal.rs:1104:
     0
 }
 fn alGetBufferf(env: &mut Environment, _buffer: ALuint, param: ALenum, value: MutPtr<ALfloat>) {
-    log!("Warning: alGetBufferf({:#x}) is a stub, returning 0.0", param);
+    log!(
+        "Warning: alGetBufferf({:#x}) is a stub, returning 0.0",
+        param
+    );
     if !value.is_null() {
         env.mem.write(value, 0.0);
     }
Diff in /Users/builder/clone/src/frameworks/openal.rs:1123:
     }
 }
 fn alGetDouble(_env: &mut Environment, param: ALenum) -> ALdouble {
-    log!("Warning: alGetDouble({:#x}) is a stub, returning 0.0", param);
+    log!(
+        "Warning: alGetDouble({:#x}) is a stub, returning 0.0",
+        param
+    );
     0.0
 }
 fn alGetDoublev(env: &mut Environment, param: ALenum, values: MutPtr<ALdouble>) {
Diff in /Users/builder/clone/src/frameworks/openal.rs:1156:
     alcGetProcAddress(env, Ptr::null(), funcName)
 }
 fn alIsEnabled(_env: &mut Environment, capability: ALenum) -> ALboolean {
-    log!("Warning: alIsEnabled({:#x}) is a stub, returning 0", capability);
+    log!(
+        "Warning: alIsEnabled({:#x}) is a stub, returning 0",
+        capability
+    );
     0
 }
 
Diff in /Users/builder/clone/src/frameworks/opengles/gles_guest.rs:188:
         }
         let mut values = match stage_guest_values::<GLboolean, _>(mem, params.cast(), 16) {
             Some(values) => values,
-            None => { log_once!("Warning: glGetBooleanv skipped because its output could not be staged."); return; }
+            None => {
+                log_once!("Warning: glGetBooleanv skipped because its output could not be staged.");
+                return;
+            }
         };
         unsafe { gles.GetBooleanv(pname, values.as_mut_ptr()) };
         if copy_values_to_guest(mem, params.cast(), &values).is_none() {
Diff in /Users/builder/clone/src/frameworks/opengles/gles_guest.rs:206:
         }
         let mut values = match stage_guest_values::<GLfloat, _>(mem, params.cast(), 16) {
             Some(values) => values,
-            None => { log_once!("Warning: glGetFloatv skipped because its output could not be staged."); return; }
+            None => {
+                log_once!("Warning: glGetFloatv skipped because its output could not be staged.");
+                return;
+            }
         };
         unsafe { gles.GetFloatv(pname, values.as_mut_ptr()) };
         if copy_values_to_guest(mem, params.cast(), &values).is_none() {
Diff in /Users/builder/clone/src/frameworks/opengles/gles_guest.rs:246:
                 }
                 let mut values = match stage_guest_values::<GLint, _>(mem, params.cast(), 16) {
                     Some(values) => values,
-                    None => { log_once!("Warning: glGetIntegerv skipped because its output could not be staged."); return; }
+                    None => {
+                        log_once!("Warning: glGetIntegerv skipped because its output could not be staged.");
+                        return;
+                    }
                 };
                 unsafe { gles.GetIntegerv(pname, values.as_mut_ptr()) };
                 if copy_values_to_guest(mem, params.cast(), &values).is_none() {
Diff in /Users/builder/clone/src/frameworks/opengles/gles_guest.rs:253:
-                    log_once!("Warning: glGetIntegerv output could not be copied back to guest memory.");
+                    log_once!(
+                        "Warning: glGetIntegerv output could not be copied back to guest memory."
+                    );
                 }
             }
         }
Diff in /Users/builder/clone/src/frameworks/opengles/gles_guest.rs:258:
 }
 fn glGetPointerv(env: &mut Environment, pname: GLenum, params: MutPtr<ConstVoidPtr>) {
     use crate::gles::gles1_on_gl2::{ArrayInfo, ARRAYS};
-    let &ArrayInfo { name, buffer_binding, .. } =
-        ARRAYS.iter().find(|info| info.pointer == pname).unwrap();
+    let &ArrayInfo {
+        name,
+        buffer_binding,
+        ..
+    } = ARRAYS.iter().find(|info| info.pointer == pname).unwrap();
     let (fallback, texture_unit, array_buffer_binding) = with_ctx_and_mem(env, |gles, mem| {
         // params always points to just one pointer for this function.
         let mut host_pointer_or_offset = std::ptr::null();
Diff in /Users/builder/clone/src/frameworks/opengles/gles_guest.rs:281:
         gles11::TEXTURE0
     };
     let guest_pointer = if array_buffer_binding == 0 {
-        let current_ctx = env.framework_state.opengles
-            .current_ctx_for_thread(env.current_thread).unwrap();
+        let current_ctx = env
+            .framework_state
+            .opengles
+            .current_ctx_for_thread(env.current_thread)
+            .unwrap();
         let context = env.objc.borrow_mut::<EAGLContextHostObject>(current_ctx);
-        context.client_array_pointers
+        context
+            .client_array_pointers
             .get(&(texture_key, name))
             .map(|state| state.pointer)
             .unwrap_or(fallback)
Diff in /Users/builder/clone/src/frameworks/opengles/gles_guest.rs:301:
         }
         let mut values = match stage_guest_values::<GLint, _>(mem, params.cast(), 16) {
             Some(values) => values,
-            None => { log_once!("Warning: glGetTexEnviv skipped because its output could not be staged."); return; }
+            None => {
+                log_once!("Warning: glGetTexEnviv skipped because its output could not be staged.");
+                return;
+            }
         };
         unsafe { gles.GetTexEnviv(target, pname, values.as_mut_ptr()) };
         if copy_values_to_guest(mem, params.cast(), &values).is_none() {
Diff in /Users/builder/clone/src/frameworks/opengles/gles_guest.rs:317:
         }
         let mut values = match stage_guest_values::<GLfloat, _>(mem, params.cast(), 16) {
             Some(values) => values,
-            None => { log_once!("Warning: glGetTexEnvfv skipped because its output could not be staged."); return; }
+            None => {
+                log_once!("Warning: glGetTexEnvfv skipped because its output could not be staged.");
+                return;
+            }
         };
         unsafe { gles.GetTexEnvfv(target, pname, values.as_mut_ptr()) };
         if copy_values_to_guest(mem, params.cast(), &values).is_none() {
Diff in /Users/builder/clone/src/frameworks/opengles/gles_guest.rs:396:
 }
 fn glClipPlanef(env: &mut Environment, plane: GLenum, equation: ConstPtr<GLfloat>) {
     with_ctx_and_mem(env, |gles, mem| {
-        let values = if equation.is_null() { None } else {
+        let values = if equation.is_null() {
+            None
+        } else {
             match stage_guest_values::<GLfloat, _>(mem, equation.cast(), 4) {
                 Some(values) => Some(values),
-                None => { log_once!("Warning: glClipPlanef skipped because guest parameters could not be staged."); return; }
+                None => {
+                    log_once!("Warning: glClipPlanef skipped because guest parameters could not be staged.");
+                    return;
+                }
             }
         };
-        unsafe { gles.ClipPlanef(plane, values.as_ref().map_or(std::ptr::null(), |v| v.as_ptr())) }
+        unsafe {
+            gles.ClipPlanef(
+                plane,
+                values.as_ref().map_or(std::ptr::null(), |v| v.as_ptr()),
+            )
+        }
     })
 }
 fn glClipPlanex(env: &mut Environment, plane: GLenum, equation: ConstPtr<GLfixed>) {
Diff in /Users/builder/clone/src/frameworks/opengles/gles_guest.rs:409:
     with_ctx_and_mem(env, |gles, mem| {
-        let values = if equation.is_null() { None } else {
+        let values = if equation.is_null() {
+            None
+        } else {
             match stage_guest_values::<GLfixed, _>(mem, equation.cast(), 4) {
                 Some(values) => Some(values),
-                None => { log_once!("Warning: glClipPlanex skipped because guest parameters could not be staged."); return; }
+                None => {
+                    log_once!("Warning: glClipPlanex skipped because guest parameters could not be staged.");
+                    return;
+                }
             }
         };
-        unsafe { gles.ClipPlanex(plane, values.as_ref().map_or(std::ptr::null(), |v| v.as_ptr())) }
+        unsafe {
+            gles.ClipPlanex(
+                plane,
+                values.as_ref().map_or(std::ptr::null(), |v| v.as_ptr()),
+            )
+        }
     })
 }
 fn glCullFace(env: &mut Environment, mode: GLenum) {
Diff in /Users/builder/clone/src/frameworks/opengles/gles_guest.rs:518:
 }
 fn glPointParameterfv(env: &mut Environment, pname: GLenum, params: ConstPtr<GLfloat>) {
     with_ctx_and_mem(env, |gles, mem| {
-        let values = if params.is_null() { None } else {
+        let values = if params.is_null() {
+            None
+        } else {
             match stage_guest_values::<GLfloat, _>(mem, params.cast(), 4) {
                 Some(values) => Some(values),
-                None => { log_once!("Warning: glPointParameterfv skipped because guest parameters could not be staged."); return; }
+                None => {
+                    log_once!("Warning: glPointParameterfv skipped because guest parameters could not be staged.");
+                    return;
+                }
             }
         };
-        unsafe { gles.PointParameterfv(pname, values.as_ref().map_or(std::ptr::null(), |v| v.as_ptr())) }
+        unsafe {
+            gles.PointParameterfv(
+                pname,
+                values.as_ref().map_or(std::ptr::null(), |v| v.as_ptr()),
+            )
+        }
     })
 }
 fn glPointParameterxv(env: &mut Environment, pname: GLenum, params: ConstPtr<GLfixed>) {
Diff in /Users/builder/clone/src/frameworks/opengles/gles_guest.rs:531:
     with_ctx_and_mem(env, |gles, mem| {
-        let values = if params.is_null() { None } else {
+        let values = if params.is_null() {
+            None
+        } else {
             match stage_guest_values::<GLfixed, _>(mem, params.cast(), 4) {
                 Some(values) => Some(values),
-                None => { log_once!("Warning: glPointParameterxv skipped because guest parameters could not be staged."); return; }
+                None => {
+                    log_once!("Warning: glPointParameterxv skipped because guest parameters could not be staged.");
+                    return;
+                }
             }
         };
-        unsafe { gles.PointParameterxv(pname, values.as_ref().map_or(std::ptr::null(), |v| v.as_ptr())) }
+        unsafe {
+            gles.PointParameterxv(
+                pname,
+                values.as_ref().map_or(std::ptr::null(), |v| v.as_ptr()),
+            )
+        }
     })
 }
 
Diff in /Users/builder/clone/src/frameworks/opengles/gles_guest.rs:548:
 }
 fn glFogfv(env: &mut Environment, pname: GLenum, params: ConstPtr<GLfloat>) {
     with_ctx_and_mem(env, |gles, mem| {
-        let values = if params.is_null() { None } else {
+        let values = if params.is_null() {
+            None
+        } else {
             match stage_guest_values::<GLfloat, _>(mem, params.cast(), 4) {
                 Some(values) => Some(values),
-                None => { log_once!("Warning: glFogfv skipped because guest parameters could not be staged."); return; }
+                None => {
+                    log_once!(
+                        "Warning: glFogfv skipped because guest parameters could not be staged."
+                    );
+                    return;
+                }
             }
         };
-        unsafe { gles.Fogfv(pname, values.as_ref().map_or(std::ptr::null(), |v| v.as_ptr())) }
+        unsafe {
+            gles.Fogfv(
+                pname,
+                values.as_ref().map_or(std::ptr::null(), |v| v.as_ptr()),
+            )
+        }
     })
 }
 fn glFogxv(env: &mut Environment, pname: GLenum, params: ConstPtr<GLfixed>) {
Diff in /Users/builder/clone/src/frameworks/opengles/gles_guest.rs:561:
     with_ctx_and_mem(env, |gles, mem| {
-        let values = if params.is_null() { None } else {
+        let values = if params.is_null() {
+            None
+        } else {
             match stage_guest_values::<GLfixed, _>(mem, params.cast(), 4) {
                 Some(values) => Some(values),
-                None => { log_once!("Warning: glFogxv skipped because guest parameters could not be staged."); return; }
+                None => {
+                    log_once!(
+                        "Warning: glFogxv skipped because guest parameters could not be staged."
+                    );
+                    return;
+                }
             }
         };
-        unsafe { gles.Fogxv(pname, values.as_ref().map_or(std::ptr::null(), |v| v.as_ptr())) }
+        unsafe {
+            gles.Fogxv(
+                pname,
+                values.as_ref().map_or(std::ptr::null(), |v| v.as_ptr()),
+            )
+        }
     })
 }
 fn glLightf(env: &mut Environment, light: GLenum, pname: GLenum, param: GLfloat) {
Diff in /Users/builder/clone/src/frameworks/opengles/gles_guest.rs:580:
 }
 fn glLightfv(env: &mut Environment, light: GLenum, pname: GLenum, params: ConstPtr<GLfloat>) {
     with_ctx_and_mem(env, |gles, mem| {
-        let values = if params.is_null() { None } else {
+        let values = if params.is_null() {
+            None
+        } else {
             match stage_guest_values::<GLfloat, _>(mem, params.cast(), 4) {
                 Some(values) => Some(values),
-                None => { log_once!("Warning: glLightfv skipped because guest parameters could not be staged."); return; }
+                None => {
+                    log_once!(
+                        "Warning: glLightfv skipped because guest parameters could not be staged."
+                    );
+                    return;
+                }
             }
         };
-        unsafe { gles.Lightfv(light, pname, values.as_ref().map_or(std::ptr::null(), |v| v.as_ptr())) }
+        unsafe {
+            gles.Lightfv(
+                light,
+                pname,
+                values.as_ref().map_or(std::ptr::null(), |v| v.as_ptr()),
+            )
+        }
     })
 }
 fn glLightxv(env: &mut Environment, light: GLenum, pname: GLenum, params: ConstPtr<GLfixed>) {
Diff in /Users/builder/clone/src/frameworks/opengles/gles_guest.rs:593:
     with_ctx_and_mem(env, |gles, mem| {
-        let values = if params.is_null() { None } else {
+        let values = if params.is_null() {
+            None
+        } else {
             match stage_guest_values::<GLfixed, _>(mem, params.cast(), 4) {
                 Some(values) => Some(values),
-                None => { log_once!("Warning: glLightxv skipped because guest parameters could not be staged."); return; }
+                None => {
+                    log_once!(
+                        "Warning: glLightxv skipped because guest parameters could not be staged."
+                    );
+                    return;
+                }
             }
         };
-        unsafe { gles.Lightxv(light, pname, values.as_ref().map_or(std::ptr::null(), |v| v.as_ptr())) }
+        unsafe {
+            gles.Lightxv(
+                light,
+                pname,
+                values.as_ref().map_or(std::ptr::null(), |v| v.as_ptr()),
+            )
+        }
     })
 }
 fn glLightModelf(env: &mut Environment, pname: GLenum, param: GLfloat) {
Diff in /Users/builder/clone/src/frameworks/opengles/gles_guest.rs:608:
 }
 fn glLightModelfv(env: &mut Environment, pname: GLenum, params: ConstPtr<GLfloat>) {
     with_ctx_and_mem(env, |gles, mem| {
-        let values = if params.is_null() { None } else {
+        let values = if params.is_null() {
+            None
+        } else {
             match stage_guest_values::<GLfloat, _>(mem, params.cast(), 4) {
                 Some(values) => Some(values),
-                None => { log_once!("Warning: glLightModelfv skipped because guest parameters could not be staged."); return; }
+                None => {
+                    log_once!("Warning: glLightModelfv skipped because guest parameters could not be staged.");
+                    return;
+                }
             }
         };
-        unsafe { gles.LightModelfv(pname, values.as_ref().map_or(std::ptr::null(), |v| v.as_ptr())) }
+        unsafe {
+            gles.LightModelfv(
+                pname,
+                values.as_ref().map_or(std::ptr::null(), |v| v.as_ptr()),
+            )
+        }
     })
 }
 fn glLightModelxv(env: &mut Environment, pname: GLenum, params: ConstPtr<GLfixed>) {
Diff in /Users/builder/clone/src/frameworks/opengles/gles_guest.rs:621:
     with_ctx_and_mem(env, |gles, mem| {
-        let values = if params.is_null() { None } else {
+        let values = if params.is_null() {
+            None
+        } else {
             match stage_guest_values::<GLfixed, _>(mem, params.cast(), 4) {
                 Some(values) => Some(values),
-                None => { log_once!("Warning: glLightModelxv skipped because guest parameters could not be staged."); return; }
+                None => {
+                    log_once!("Warning: glLightModelxv skipped because guest parameters could not be staged.");
+                    return;
+                }
             }
         };
-        unsafe { gles.LightModelxv(pname, values.as_ref().map_or(std::ptr::null(), |v| v.as_ptr())) }
+        unsafe {
+            gles.LightModelxv(
+                pname,
+                values.as_ref().map_or(std::ptr::null(), |v| v.as_ptr()),
+            )
+        }
     })
 }
 fn glMaterialf(env: &mut Environment, face: GLenum, pname: GLenum, param: GLfloat) {
Diff in /Users/builder/clone/src/frameworks/opengles/gles_guest.rs:640:
 }
 fn glMaterialfv(env: &mut Environment, face: GLenum, pname: GLenum, params: ConstPtr<GLfloat>) {
     with_ctx_and_mem(env, |gles, mem| {
-        let values = if params.is_null() { None } else {
+        let values = if params.is_null() {
+            None
+        } else {
             match stage_guest_values::<GLfloat, _>(mem, params.cast(), 4) {
                 Some(values) => Some(values),
-                None => { log_once!("Warning: glMaterialfv skipped because guest parameters could not be staged."); return; }
+                None => {
+                    log_once!("Warning: glMaterialfv skipped because guest parameters could not be staged.");
+                    return;
+                }
             }
         };
-        unsafe { gles.Materialfv(face, pname, values.as_ref().map_or(std::ptr::null(), |v| v.as_ptr())) }
+        unsafe {
+            gles.Materialfv(
+                face,
+                pname,
+                values.as_ref().map_or(std::ptr::null(), |v| v.as_ptr()),
+            )
+        }
     })
 }
 fn glMaterialxv(env: &mut Environment, face: GLenum, pname: GLenum, params: ConstPtr<GLfixed>) {
Diff in /Users/builder/clone/src/frameworks/opengles/gles_guest.rs:653:
     with_ctx_and_mem(env, |gles, mem| {
-        let values = if params.is_null() { None } else {
+        let values = if params.is_null() {
+            None
+        } else {
             match stage_guest_values::<GLfixed, _>(mem, params.cast(), 4) {
                 Some(values) => Some(values),
-                None => { log_once!("Warning: glMaterialxv skipped because guest parameters could not be staged."); return; }
+                None => {
+                    log_once!("Warning: glMaterialxv skipped because guest parameters could not be staged.");
+                    return;
+                }
             }
         };
-        unsafe { gles.Materialxv(face, pname, values.as_ref().map_or(std::ptr::null(), |v| v.as_ptr())) }
+        unsafe {
+            gles.Materialxv(
+                face,
+                pname,
+                values.as_ref().map_or(std::ptr::null(), |v| v.as_ptr()),
+            )
+        }
     })
 }
 
Diff in /Users/builder/clone/src/frameworks/opengles/gles_guest.rs:698:
         let values = match stage_guest_values::<GLuint, _>(mem, buffers.cast(), count) {
             Some(values) => values,
             None => {
-                log_once!("Warning: glDeleteBuffers skipped because guest names could not be staged.");
+                log_once!(
+                    "Warning: glDeleteBuffers skipped because guest names could not be staged."
+                );
                 return;
             }
         };
Diff in /Users/builder/clone/src/frameworks/opengles/gles_guest.rs:728:
     }
     values.try_reserve_exact(count).ok()?;
     values.resize(count, T::default());
-    let bytes = unsafe {
-        std::slice::from_raw_parts_mut(values.as_mut_ptr().cast::<u8>(), byte_len)
-    };
+    let bytes =
+        unsafe { std::slice::from_raw_parts_mut(values.as_mut_ptr().cast::<u8>(), byte_len) };
     mem.copy_from_guest(crate::mem::ConstVoidPtr::from_bits(source.to_bits()), bytes)?;
     Some(values)
 }
Diff in /Users/builder/clone/src/frameworks/opengles/gles_guest.rs:744:
     if values.is_empty() {
         return Some(());
     }
-    let bytes = unsafe {
-        std::slice::from_raw_parts(values.as_ptr().cast::<u8>(), byte_len)
-    };
+    let bytes = unsafe { std::slice::from_raw_parts(values.as_ptr().cast::<u8>(), byte_len) };
     mem.copy_to_guest(destination, bytes)
 }
 
Diff in /Users/builder/clone/src/frameworks/opengles/gles_guest.rs:772:
             match copy_guest_bytes(mem, data.cast(), size) {
                 Some(bytes) => Some(bytes),
                 None => {
-                    log_once!("Warning: glBufferData skipped because guest data could not be staged.");
+                    log_once!(
+                        "Warning: glBufferData skipped because guest data could not be staged."
+                    );
                     return;
                 }
             }
Diff in /Users/builder/clone/src/frameworks/opengles/gles_guest.rs:821:
         let staged = match copy_guest_bytes(mem, data.cast(), size) {
             Some(bytes) => bytes,
             None => {
-                log_once!("Warning: glBufferSubData skipped because guest data could not be staged.");
+                log_once!(
+                    "Warning: glBufferSubData skipped because guest data could not be staged."
+                );
                 return;
             }
         };
Diff in /Users/builder/clone/src/frameworks/opengles/gles_guest.rs:932:
 ) {
     let state = with_ctx_and_mem(env, |gles, mem| unsafe {
         let host_pointer = translate_pointer_or_offset_to_host(
-            gles, mem, guest_pointer, gles11::ARRAY_BUFFER_BINDING,
+            gles,
+            mem,
+            guest_pointer,
+            gles11::ARRAY_BUFFER_BINDING,
         );
         gles.ColorPointer(size, type_, stride, host_pointer);
         let mut binding = 0;
Diff in /Users/builder/clone/src/frameworks/opengles/gles_guest.rs:945:
             array_buffer_binding: binding as GLuint,
         }
     });
-    let current_ctx = env.framework_state.opengles
-        .current_ctx_for_thread(env.current_thread).unwrap();
-    env.objc.borrow_mut::<EAGLContextHostObject>(current_ctx)
-        .client_array_pointers.insert((gles11::TEXTURE0, gles11::COLOR_ARRAY), state);
+    let current_ctx = env
+        .framework_state
+        .opengles
+        .current_ctx_for_thread(env.current_thread)
+        .unwrap();
+    env.objc
+        .borrow_mut::<EAGLContextHostObject>(current_ctx)
+        .client_array_pointers
+        .insert((gles11::TEXTURE0, gles11::COLOR_ARRAY), state);
 }
 fn glNormalPointer(
     env: &mut Environment,
Diff in /Users/builder/clone/src/frameworks/opengles/gles_guest.rs:958:
 ) {
     let state = with_ctx_and_mem(env, |gles, mem| unsafe {
         let host_pointer = translate_pointer_or_offset_to_host(
-            gles, mem, guest_pointer, gles11::ARRAY_BUFFER_BINDING,
+            gles,
+            mem,
+            guest_pointer,
+            gles11::ARRAY_BUFFER_BINDING,
         );
         gles.NormalPointer(type_, stride, host_pointer);
         let mut binding = 0;
Diff in /Users/builder/clone/src/frameworks/opengles/gles_guest.rs:971:
             array_buffer_binding: binding as GLuint,
         }
     });
-    let current_ctx = env.framework_state.opengles
-        .current_ctx_for_thread(env.current_thread).unwrap();
-    env.objc.borrow_mut::<EAGLContextHostObject>(current_ctx)
-        .client_array_pointers.insert((gles11::TEXTURE0, gles11::NORMAL_ARRAY), state);
+    let current_ctx = env
+        .framework_state
+        .opengles
+        .current_ctx_for_thread(env.current_thread)
+        .unwrap();
+    env.objc
+        .borrow_mut::<EAGLContextHostObject>(current_ctx)
+        .client_array_pointers
+        .insert((gles11::TEXTURE0, gles11::NORMAL_ARRAY), state);
 }
 fn glTexCoordPointer(
     env: &mut Environment,
Diff in /Users/builder/clone/src/frameworks/opengles/gles_guest.rs:985:
 ) {
     let (state, texture_unit) = with_ctx_and_mem(env, |gles, mem| unsafe {
         let host_pointer = translate_pointer_or_offset_to_host(
-            gles, mem, guest_pointer, gles11::ARRAY_BUFFER_BINDING,
+            gles,
+            mem,
+            guest_pointer,
+            gles11::ARRAY_BUFFER_BINDING,
         );
         gles.TexCoordPointer(size, type_, stride, host_pointer);
         let mut binding = 0;
Diff in /Users/builder/clone/src/frameworks/opengles/gles_guest.rs:1003:
             texture_unit as GLenum,
         )
     });
-    let current_ctx = env.framework_state.opengles
-        .current_ctx_for_thread(env.current_thread).unwrap();
-    env.objc.borrow_mut::<EAGLContextHostObject>(current_ctx)
-        .client_array_pointers.insert((texture_unit, gles11::TEXTURE_COORD_ARRAY), state);
+    let current_ctx = env
+        .framework_state
+        .opengles
+        .current_ctx_for_thread(env.current_thread)
+        .unwrap();
+    env.objc
+        .borrow_mut::<EAGLContextHostObject>(current_ctx)
+        .client_array_pointers
+        .insert((texture_unit, gles11::TEXTURE_COORD_ARRAY), state);
 }
 fn glVertexPointer(
     env: &mut Environment,
Diff in /Users/builder/clone/src/frameworks/opengles/gles_guest.rs:1017:
 ) {
     let state = with_ctx_and_mem(env, |gles, mem| unsafe {
         let host_pointer = translate_pointer_or_offset_to_host(
-            gles, mem, guest_pointer, gles11::ARRAY_BUFFER_BINDING,
+            gles,
+            mem,
+            guest_pointer,
+            gles11::ARRAY_BUFFER_BINDING,
         );
         gles.VertexPointer(size, type_, stride, host_pointer);
         let mut binding = 0;
Diff in /Users/builder/clone/src/frameworks/opengles/gles_guest.rs:1030:
             array_buffer_binding: binding as GLuint,
         }
     });
-    let current_ctx = env.framework_state.opengles
-        .current_ctx_for_thread(env.current_thread).unwrap();
-    env.objc.borrow_mut::<EAGLContextHostObject>(current_ctx)
-        .client_array_pointers.insert((gles11::TEXTURE0, gles11::VERTEX_ARRAY), state);
+    let current_ctx = env
+        .framework_state
+        .opengles
+        .current_ctx_for_thread(env.current_thread)
+        .unwrap();
+    env.objc
+        .borrow_mut::<EAGLContextHostObject>(current_ctx)
+        .client_array_pointers
+        .insert((gles11::TEXTURE0, gles11::VERTEX_ARRAY), state);
 }
 
 // An element-buffer offset cannot be inspected through guest memory. Until the
Diff in /Users/builder/clone/src/frameworks/opengles/gles_guest.rs:1128:
 
     #[test]
     fn strided_arrays_include_final_element_payload() {
-        assert_eq!(client_array_draw_span(4, gles11::UNSIGNED_BYTE, 8, 1, 3), Some(28));
+        assert_eq!(
+            client_array_draw_span(4, gles11::UNSIGNED_BYTE, 8, 1, 3),
+            Some(28)
+        );
     }
 
     #[test]
Diff in /Users/builder/clone/src/frameworks/opengles/gles_guest.rs:1135:
     fn rejects_invalid_ranges_and_types() {
         assert_eq!(client_array_draw_span(3, gles11::FLOAT, 0, -1, 1), None);
         assert_eq!(client_array_draw_span(3, gles11::FLOAT, 0, 0, 0), None);
-        assert_eq!(client_array_draw_span(3, gles11::UNSIGNED_SHORT, 0, 0, 1), Some(6));
+        assert_eq!(
+            client_array_draw_span(3, gles11::UNSIGNED_SHORT, 0, 0, 1),
+            Some(6)
+        );
         assert_eq!(client_array_draw_span(3, 0xDEAD, 0, 0, 1), None);
     }
-
 }
 
 // Copy an element-buffer range while it is mapped read-only. The offset
Diff in /Users/builder/clone/src/frameworks/opengles/gles_guest.rs:1148:
     (end <= buffer_size).then_some(end)
 }
 
-fn copy_element_buffer_range(
-    gles: &mut dyn GLES,
-    offset: usize,
-    length: usize,
-) -> Option<Vec<u8>> {
+fn copy_element_buffer_range(gles: &mut dyn GLES, offset: usize, length: usize) -> Option<Vec<u8>> {
     const READ_ONLY_OES: GLenum = 0x88B8;
     unsafe {
         let mut buffer_size = 0;
Diff in /Users/builder/clone/src/frameworks/opengles/gles_guest.rs:1196:
     #[test]
     fn rejects_out_of_bounds_and_overflowing_ranges() {
         assert_eq!(checked_buffer_range_end(4, 9, 12), None);
-        assert_eq!(checked_buffer_range_end(usize::MAX - 1, 4, usize::MAX), None);
+        assert_eq!(
+            checked_buffer_range_end(usize::MAX - 1, 4, usize::MAX),
+            None
+        );
     }
 }
 
Diff in /Users/builder/clone/src/frameworks/opengles/gles_guest.rs:1207:
     #[test]
     fn accounts_for_unpack_and_pack_row_alignment() {
         // RGB rows of width 1 occupy 3 bytes, padded to 4-byte rows.
-        assert_eq!(pixel_data_size(1, 2, gles11::RGB, gles11::UNSIGNED_BYTE, 4), Some(7));
-        assert_eq!(pixel_data_size(1, 2, gles11::RGB, gles11::UNSIGNED_BYTE, 1), Some(6));
+        assert_eq!(
+            pixel_data_size(1, 2, gles11::RGB, gles11::UNSIGNED_BYTE, 4),
+            Some(7)
+        );
+        assert_eq!(
+            pixel_data_size(1, 2, gles11::RGB, gles11::UNSIGNED_BYTE, 1),
+            Some(6)
+        );
     }
 
     #[test]
Diff in /Users/builder/clone/src/frameworks/opengles/gles_guest.rs:1217:
             pixel_data_size(3, 2, gles11::RGBA, gles11::UNSIGNED_SHORT_4_4_4_4, 4),
             Some(14)
         );
-        assert_eq!(pixel_data_size(0, 10, gles11::RGBA, gles11::UNSIGNED_BYTE, 4), Some(0));
+        assert_eq!(
+            pixel_data_size(0, 10, gles11::RGBA, gles11::UNSIGNED_BYTE, 4),
+            Some(0)
+        );
     }
 
     #[test]
Diff in /Users/builder/clone/src/frameworks/opengles/gles_guest.rs:1224:
     fn rejects_unsupported_formats_and_alignment() {
-        assert_eq!(pixel_data_size(2, 2, 0xDEAD, gles11::UNSIGNED_BYTE, 4), None);
-        assert_eq!(pixel_data_size(2, 2, gles11::RGBA, gles11::UNSIGNED_BYTE, 3), None);
-        assert_eq!(pixel_data_size(-1, 2, gles11::RGBA, gles11::UNSIGNED_BYTE, 4), None);
+        assert_eq!(
+            pixel_data_size(2, 2, 0xDEAD, gles11::UNSIGNED_BYTE, 4),
+            None
+        );
+        assert_eq!(
+            pixel_data_size(2, 2, gles11::RGBA, gles11::UNSIGNED_BYTE, 3),
+            None
+        );
+        assert_eq!(
+            pixel_data_size(-1, 2, gles11::RGBA, gles11::UNSIGNED_BYTE, 4),
+            None
+        );
     }
 }
 
Diff in /Users/builder/clone/src/frameworks/opengles/gles_guest.rs:1259:
 
     #[test]
     fn finds_maximum_unsigned_byte_index() {
-        assert_eq!(max_client_index(gles11::UNSIGNED_BYTE, &[2, 255, 7]), Some(255));
+        assert_eq!(
+            max_client_index(gles11::UNSIGNED_BYTE, &[2, 255, 7]),
+            Some(255)
+        );
     }
 
     #[test]
Diff in /Users/builder/clone/src/frameworks/opengles/gles_guest.rs:1298:
         let mut previous_client_texture = gles11::TEXTURE0 as GLint;
         gles.GetIntegerv(gles11::CLIENT_ACTIVE_TEXTURE, &mut previous_client_texture);
         let result = (|| {
-            for array in [gles11::VERTEX_ARRAY, gles11::NORMAL_ARRAY, gles11::COLOR_ARRAY] {
+            for array in [
+                gles11::VERTEX_ARRAY,
+                gles11::NORMAL_ARRAY,
+                gles11::COLOR_ARRAY,
+            ] {
                 let mut enabled = gles11::FALSE;
                 gles.GetBooleanv(array, &mut enabled);
                 if enabled == gles11::FALSE {
Diff in /Users/builder/clone/src/frameworks/opengles/gles_guest.rs:1308:
                 if state.array_buffer_binding != 0 {
                     continue;
                 }
-                let size = client_array_draw_span(state.size, state.type_, state.stride, first, count)?;
+                let size =
+                    client_array_draw_span(state.size, state.type_, state.stride, first, count)?;
                 total_staged_bytes = total_staged_bytes.checked_add(size)?;
                 if total_staged_bytes > max_staging_bytes {
                     return None;
Diff in /Users/builder/clone/src/frameworks/opengles/gles_guest.rs:1334:
                 if state.array_buffer_binding != 0 {
                     continue;
                 }
-                let size = client_array_draw_span(state.size, state.type_, state.stride, first, count)?;
+                let size =
+                    client_array_draw_span(state.size, state.type_, state.stride, first, count)?;
                 total_staged_bytes = total_staged_bytes.checked_add(size)?;
                 if total_staged_bytes > max_staging_bytes {
                     return None;
Diff in /Users/builder/clone/src/frameworks/opengles/gles_guest.rs:1391:
             return;
         }
 
-        let staged = match stage_client_arrays_for_draw(gles, mem, &states, first, count, MAX_CLIENT_ARRAY_STAGING_BYTES) {
+        let staged = match stage_client_arrays_for_draw(
+            gles,
+            mem,
+            &states,
+            first,
+            count,
+            MAX_CLIENT_ARRAY_STAGING_BYTES,
+        ) {
             Some(staged) => staged,
             None => {
                 log_once!("Warning: skipping glDrawArrays because an enabled guest client array could not be staged safely.");
Diff in /Users/builder/clone/src/frameworks/opengles/gles_guest.rs:1457:
     with_ctx_and_mem(env, |gles, mem| unsafe {
         let fog_state_backup = clamp_fog_state_values(gles);
         let mut element_array_buffer = 0;
-        gles.GetIntegerv(gles11::ELEMENT_ARRAY_BUFFER_BINDING, &mut element_array_buffer);
+        gles.GetIntegerv(
+            gles11::ELEMENT_ARRAY_BUFFER_BINDING,
+            &mut element_array_buffer,
+        );
 
         if element_array_buffer != 0 {
             let ebo_index_pointer = translate_pointer_or_offset_to_host(
Diff in /Users/builder/clone/src/frameworks/opengles/gles_guest.rs:1583:
         let index_bytes = match (count as usize).checked_mul(index_width) {
             Some(size) if size <= MAX_CLIENT_ARRAY_STAGING_BYTES => size,
             _ => {
-                log_once!("Warning: skipping glDrawElements because its guest index range is too large.");
+                log_once!(
+                    "Warning: skipping glDrawElements because its guest index range is too large."
+                );
                 restore_fog_state_values(gles, fog_state_backup);
                 return;
             }
Diff in /Users/builder/clone/src/frameworks/opengles/gles_guest.rs:1596:
         }
         staged_indices.resize(index_bytes, 0);
         if mem.copy_from_guest(indices, &mut staged_indices).is_none() {
-            log_once!("Warning: skipping glDrawElements because guest indices could not be read safely.");
+            log_once!(
+                "Warning: skipping glDrawElements because guest indices could not be read safely."
+            );
             restore_fog_state_values(gles, fog_state_backup);
             return;
         }
Diff in /Users/builder/clone/src/frameworks/opengles/gles_guest.rs:1719:
         }
         let values = match stage_guest_values::<GLfloat, _>(mem, m.cast(), 16) {
             Some(values) => values,
-            None => { log_once!("Warning: glLoadMatrixf skipped because its matrix could not be staged."); return; }
+            None => {
+                log_once!("Warning: glLoadMatrixf skipped because its matrix could not be staged.");
+                return;
+            }
         };
         unsafe { gles.LoadMatrixf(values.as_ptr()) };
     });
Diff in /Users/builder/clone/src/frameworks/opengles/gles_guest.rs:1732:
         }
         let values = match stage_guest_values::<GLfixed, _>(mem, m.cast(), 16) {
             Some(values) => values,
-            None => { log_once!("Warning: glLoadMatrixx skipped because its matrix could not be staged."); return; }
+            None => {
+                log_once!("Warning: glLoadMatrixx skipped because its matrix could not be staged.");
+                return;
+            }
         };
         unsafe { gles.LoadMatrixx(values.as_ptr()) };
     });
Diff in /Users/builder/clone/src/frameworks/opengles/gles_guest.rs:1745:
         }
         let values = match stage_guest_values::<GLfloat, _>(mem, m.cast(), 16) {
             Some(values) => values,
-            None => { log_once!("Warning: glMultMatrixf skipped because its matrix could not be staged."); return; }
+            None => {
+                log_once!("Warning: glMultMatrixf skipped because its matrix could not be staged.");
+                return;
+            }
         };
         unsafe { gles.MultMatrixf(values.as_ptr()) };
     });
Diff in /Users/builder/clone/src/frameworks/opengles/gles_guest.rs:1758:
         }
         let values = match stage_guest_values::<GLfixed, _>(mem, m.cast(), 16) {
             Some(values) => values,
-            None => { log_once!("Warning: glMultMatrixx skipped because its matrix could not be staged."); return; }
+            None => {
+                log_once!("Warning: glMultMatrixx skipped because its matrix could not be staged.");
+                return;
+            }
         };
         unsafe { gles.MultMatrixx(values.as_ptr()) };
     });
Diff in /Users/builder/clone/src/frameworks/opengles/gles_guest.rs:1880:
             return;
         }
         let mut alignment = 4;
-        unsafe { gles.GetIntegerv(0x0D05 /* PACK_ALIGNMENT */, &mut alignment) };
+        unsafe {
+            gles.GetIntegerv(0x0D05 /* PACK_ALIGNMENT */, &mut alignment)
+        };
         let size = match pixel_data_size(width, height, format, type_, alignment) {
             Some(size) => size,
             None => {
Diff in /Users/builder/clone/src/frameworks/opengles/gles_guest.rs:1895:
         }
         staged.resize(size, 0);
         unsafe {
-            gles.ReadPixels(x, y, width, height, format, type_, staged.as_mut_ptr().cast());
+            gles.ReadPixels(
+                x,
+                y,
+                width,
+                height,
+                format,
+                type_,
+                staged.as_mut_ptr().cast(),
+            );
         }
         if mem.copy_to_guest(pixels.cast(), &staged).is_none() {
-            log_once!("Warning: glReadPixels result discarded because the guest output range is invalid.");
+            log_once!(
+                "Warning: glReadPixels result discarded because the guest output range is invalid."
+            );
         }
     })
 }
Diff in /Users/builder/clone/src/frameworks/opengles/gles_guest.rs:1935:
         let values = match stage_guest_values::<GLuint, _>(mem, textures.cast(), count) {
             Some(values) => values,
             None => {
-                log_once!("Warning: glDeleteTextures skipped because guest names could not be staged.");
+                log_once!(
+                    "Warning: glDeleteTextures skipped because guest names could not be staged."
+                );
                 return;
             }
         };
Diff in /Users/builder/clone/src/frameworks/opengles/gles_guest.rs:1987:
         return;
     }
     with_ctx_and_mem(env, |gles, mem| unsafe {
-        let values = if params.is_null() { None } else {
+        let values = if params.is_null() {
+            None
+        } else {
             match stage_guest_values::<GLint, _>(mem, params.cast(), 1) {
                 Some(values) => Some(values),
-                None => { log_once!("Warning: glTexParameteriv skipped because guest parameters could not be staged."); return; }
+                None => {
+                    log_once!("Warning: glTexParameteriv skipped because guest parameters could not be staged.");
+                    return;
+                }
             }
         };
-        gles.TexParameteriv(target, pname, values.as_ref().map_or(std::ptr::null(), |v| v.as_ptr()))
+        gles.TexParameteriv(
+            target,
+            pname,
+            values.as_ref().map_or(std::ptr::null(), |v| v.as_ptr()),
+        )
     })
 }
 fn glTexParameterfv(
Diff in /Users/builder/clone/src/frameworks/opengles/gles_guest.rs:2007:
         return;
     }
     with_ctx_and_mem(env, |gles, mem| unsafe {
-        let values = if params.is_null() { None } else {
+        let values = if params.is_null() {
+            None
+        } else {
             match stage_guest_values::<GLfloat, _>(mem, params.cast(), 1) {
                 Some(values) => Some(values),
-                None => { log_once!("Warning: glTexParameterfv skipped because guest parameters could not be staged."); return; }
+                None => {
+                    log_once!("Warning: glTexParameterfv skipped because guest parameters could not be staged.");
+                    return;
+                }
             }
         };
-        gles.TexParameterfv(target, pname, values.as_ref().map_or(std::ptr::null(), |v| v.as_ptr()))
+        gles.TexParameterfv(
+            target,
+            pname,
+            values.as_ref().map_or(std::ptr::null(), |v| v.as_ptr()),
+        )
     })
 }
 fn glTexParameterxv(
Diff in /Users/builder/clone/src/frameworks/opengles/gles_guest.rs:2027:
         return;
     }
     with_ctx_and_mem(env, |gles, mem| unsafe {
-        let values = if params.is_null() { None } else {
+        let values = if params.is_null() {
+            None
+        } else {
             match stage_guest_values::<GLfixed, _>(mem, params.cast(), 1) {
                 Some(values) => Some(values),
-                None => { log_once!("Warning: glTexParameterxv skipped because guest parameters could not be staged."); return; }
+                None => {
+                    log_once!("Warning: glTexParameterxv skipped because guest parameters could not be staged.");
+                    return;
+                }
             }
         };
-        gles.TexParameterxv(target, pname, values.as_ref().map_or(std::ptr::null(), |v| v.as_ptr()))
+        gles.TexParameterxv(
+            target,
+            pname,
+            values.as_ref().map_or(std::ptr::null(), |v| v.as_ptr()),
+        )
     })
 }
 fn pixel_data_size(
Diff in /Users/builder/clone/src/frameworks/opengles/gles_guest.rs:2061:
     };
     let row_bytes = usize::try_from(width).ok()?.checked_mul(bytes_per_pixel)?;
     let alignment = alignment as usize;
-    let row_stride = row_bytes
-        .checked_add(alignment.checked_sub(1)?)?
-        & !(alignment - 1);
+    let row_stride = row_bytes.checked_add(alignment.checked_sub(1)?)? & !(alignment - 1);
     if height == 0 || width == 0 {
         return Some(0);
     }
Diff in /Users/builder/clone/src/frameworks/opengles/gles_guest.rs:2086:
     with_ctx_and_mem(env, |gles, mem| {
         if pixels.is_null() || width < 0 || height < 0 {
             unsafe {
-                gles.TexImage2D(target, level, internalformat, width, height, border, format, type_, std::ptr::null())
+                gles.TexImage2D(
+                    target,
+                    level,
+                    internalformat,
+                    width,
+                    height,
+                    border,
+                    format,
+                    type_,
+                    std::ptr::null(),
+                )
             };
             return;
         }
Diff in /Users/builder/clone/src/frameworks/opengles/gles_guest.rs:2093:
         let mut alignment = 4;
-        unsafe { gles.GetIntegerv(0x0CF5 /* UNPACK_ALIGNMENT */, &mut alignment) };
+        unsafe {
+            gles.GetIntegerv(0x0CF5 /* UNPACK_ALIGNMENT */, &mut alignment)
+        };
         let size = match pixel_data_size(width, height, format, type_, alignment) {
             Some(size) => size,
             None => {
Diff in /Users/builder/clone/src/frameworks/opengles/gles_guest.rs:2102:
         let staged = match copy_guest_bytes(mem, pixels, size) {
             Some(bytes) => bytes,
             None => {
-                log_once!("Warning: glTexImage2D skipped because guest pixels could not be staged.");
+                log_once!(
+                    "Warning: glTexImage2D skipped because guest pixels could not be staged."
+                );
                 return;
             }
         };
Diff in /Users/builder/clone/src/frameworks/opengles/gles_guest.rs:2109:
         unsafe {
             gles.TexImage2D(
-                target, level, internalformat, width, height, border, format, type_,
+                target,
+                level,
+                internalformat,
+                width,
+                height,
+                border,
+                format,
+                type_,
                 staged.as_ptr().cast(),
             )
         };
Diff in /Users/builder/clone/src/frameworks/opengles/gles_guest.rs:2133:
         }
         if width < 0 || height < 0 {
             unsafe {
-                gles.TexSubImage2D(target, level, xoffset, yoffset, width, height, format, type_, std::ptr::null())
+                gles.TexSubImage2D(
+                    target,
+                    level,
+                    xoffset,
+                    yoffset,
+                    width,
+                    height,
+                    format,
+                    type_,
+                    std::ptr::null(),
+                )
             };
             return;
         }
Diff in /Users/builder/clone/src/frameworks/opengles/gles_guest.rs:2140:
         let mut alignment = 4;
-        unsafe { gles.GetIntegerv(0x0CF5 /* UNPACK_ALIGNMENT */, &mut alignment) };
+        unsafe {
+            gles.GetIntegerv(0x0CF5 /* UNPACK_ALIGNMENT */, &mut alignment)
+        };
         let size = match pixel_data_size(width, height, format, type_, alignment) {
             Some(size) => size,
             None => {
Diff in /Users/builder/clone/src/frameworks/opengles/gles_guest.rs:2149:
         let staged = match copy_guest_bytes(mem, pixels, size) {
             Some(bytes) => bytes,
             None => {
-                log_once!("Warning: glTexSubImage2D skipped because guest pixels could not be staged.");
+                log_once!(
+                    "Warning: glTexSubImage2D skipped because guest pixels could not be staged."
+                );
                 return;
             }
         };
Diff in /Users/builder/clone/src/frameworks/opengles/gles_guest.rs:2156:
         unsafe {
             gles.TexSubImage2D(
-                target, level, xoffset, yoffset, width, height, format, type_, staged.as_ptr().cast(),
+                target,
+                level,
+                xoffset,
+                yoffset,
+                width,
+                height,
+                format,
+                type_,
+                staged.as_ptr().cast(),
             )
         };
     })
Diff in /Users/builder/clone/src/frameworks/opengles/gles_guest.rs:2175:
         if image_size < 0 || data.is_null() {
             unsafe {
                 gles.CompressedTexImage2D(
-                    target, level, internalformat, width, height, border, image_size,
+                    target,
+                    level,
+                    internalformat,
+                    width,
+                    height,
+                    border,
+                    image_size,
                     std::ptr::null(),
                 )
             };
Diff in /Users/builder/clone/src/frameworks/opengles/gles_guest.rs:2194:
         };
         unsafe {
             gles.CompressedTexImage2D(
-                target, level, internalformat, width, height, border, image_size,
+                target,
+                level,
+                internalformat,
+                width,
+                height,
+                border,
+                image_size,
                 staged.as_ptr().cast(),
             )
         };
Diff in /Users/builder/clone/src/frameworks/opengles/gles_guest.rs:2252:
     );
     // TODO: GL_POINT_SPRITE_OES
     with_ctx_and_mem(env, |gles, mem| {
-        let values = if params.is_null() { None } else {
+        let values = if params.is_null() {
+            None
+        } else {
             match stage_guest_values::<GLfloat, _>(mem, params.cast(), 4) {
                 Some(values) => Some(values),
-                None => { log_once!("Warning: glTexEnvfv skipped because guest parameters could not be staged."); return; }
+                None => {
+                    log_once!(
+                        "Warning: glTexEnvfv skipped because guest parameters could not be staged."
+                    );
+                    return;
+                }
             }
         };
-        unsafe { gles.TexEnvfv(target, pname, values.as_ref().map_or(std::ptr::null(), |v| v.as_ptr())) }
+        unsafe {
+            gles.TexEnvfv(
+                target,
+                pname,
+                values.as_ref().map_or(std::ptr::null(), |v| v.as_ptr()),
+            )
+        }
     })
 }
 fn glTexEnvxv(env: &mut Environment, target: GLenum, pname: GLenum, params: ConstPtr<GLfixed>) {
Diff in /Users/builder/clone/src/frameworks/opengles/gles_guest.rs:2265:
     // TODO: GL_POINT_SPRITE_OES
     assert!(target == gles11::TEXTURE_ENV);
     with_ctx_and_mem(env, |gles, mem| {
-        let values = if params.is_null() { None } else {
+        let values = if params.is_null() {
+            None
+        } else {
             match stage_guest_values::<GLfixed, _>(mem, params.cast(), 4) {
                 Some(values) => Some(values),
-                None => { log_once!("Warning: glTexEnvxv skipped because guest parameters could not be staged."); return; }
+                None => {
+                    log_once!(
+                        "Warning: glTexEnvxv skipped because guest parameters could not be staged."
+                    );
+                    return;
+                }
             }
         };
-        unsafe { gles.TexEnvxv(target, pname, values.as_ref().map_or(std::ptr::null(), |v| v.as_ptr())) }
+        unsafe {
+            gles.TexEnvxv(
+                target,
+                pname,
+                values.as_ref().map_or(std::ptr::null(), |v| v.as_ptr()),
+            )
+        }
     })
 }
 fn glTexEnviv(env: &mut Environment, target: GLenum, pname: GLenum, params: ConstPtr<GLint>) {
Diff in /Users/builder/clone/src/frameworks/opengles/gles_guest.rs:2278:
     // TODO: GL_POINT_SPRITE_OES
     assert!(target == gles11::TEXTURE_ENV);
     with_ctx_and_mem(env, |gles, mem| {
-        let values = if params.is_null() { None } else {
+        let values = if params.is_null() {
+            None
+        } else {
             match stage_guest_values::<GLint, _>(mem, params.cast(), 4) {
                 Some(values) => Some(values),
-                None => { log_once!("Warning: glTexEnviv skipped because guest parameters could not be staged."); return; }
+                None => {
+                    log_once!(
+                        "Warning: glTexEnviv skipped because guest parameters could not be staged."
+                    );
+                    return;
+                }
             }
         };
-        unsafe { gles.TexEnviv(target, pname, values.as_ref().map_or(std::ptr::null(), |v| v.as_ptr())) }
+        unsafe {
+            gles.TexEnviv(
+                target,
+                pname,
+                values.as_ref().map_or(std::ptr::null(), |v| v.as_ptr()),
+            )
+        }
     })
 }
 
Diff in /Users/builder/clone/src/frameworks/opengles/gles_guest.rs:2352:
         values.resize(count, 0);
         unsafe { gles.GenRenderbuffersOES(n, values.as_mut_ptr()) };
         if copy_values_to_guest(mem, renderbuffers.cast(), &values).is_none() {
-            log_once!("Warning: glGenRenderbuffersOES results could not be copied to guest memory.");
+            log_once!(
+                "Warning: glGenRenderbuffersOES results could not be copied to guest memory."
+            );
         }
     })
 }
Diff in /Users/builder/clone/src/frameworks/opengles/gles_guest.rs:2443:
 ) {
     with_ctx_and_mem(env, |gles, mem| {
         if params.is_null() {
-            unsafe { gles.GetFramebufferAttachmentParameterivOES(target, attachment, pname, std::ptr::null_mut()) };
+            unsafe {
+                gles.GetFramebufferAttachmentParameterivOES(
+                    target,
+                    attachment,
+                    pname,
+                    std::ptr::null_mut(),
+                )
+            };
             return;
         }
         let mut values = match stage_guest_values::<GLint, _>(mem, params.cast(), 1) {
Diff in /Users/builder/clone/src/frameworks/opengles/gles_guest.rs:2450:
             Some(values) => values,
-            None => { log_once!("Warning: glGetFramebufferAttachmentParameterivOES skipped because its output could not be staged."); return; }
+            None => {
+                log_once!("Warning: glGetFramebufferAttachmentParameterivOES skipped because its output could not be staged.");
+                return;
+            }
         };
-        unsafe { gles.GetFramebufferAttachmentParameterivOES(target, attachment, pname, values.as_mut_ptr()) };
+        unsafe {
+            gles.GetFramebufferAttachmentParameterivOES(
+                target,
+                attachment,
+                pname,
+                values.as_mut_ptr(),
+            )
+        };
         if copy_values_to_guest(mem, params.cast(), &values).is_none() {
             log_once!("Warning: glGetFramebufferAttachmentParameterivOES output could not be copied back to guest memory.");
         }
Diff in /Users/builder/clone/src/frameworks/opengles/gles_guest.rs:2470:
         }
         let mut values = match stage_guest_values::<GLint, _>(mem, params.cast(), 1) {
             Some(values) => values,
-            None => { log_once!("Warning: glGetRenderbufferParameterivOES skipped because its output could not be staged."); return; }
+            None => {
+                log_once!("Warning: glGetRenderbufferParameterivOES skipped because its output could not be staged.");
+                return;
+            }
         };
         unsafe { gles.GetRenderbufferParameterivOES(target, pname, values.as_mut_ptr()) };
         if pname == gles11::RENDERBUFFER_WIDTH_OES || pname == gles11::RENDERBUFFER_HEIGHT_OES {
Diff in /Users/builder/clone/src/frameworks/opengles/gles_guest.rs:2555:
         }
         let mut values = match stage_guest_values::<GLint, _>(mem, params.cast(), 1) {
             Some(values) => values,
-            None => { log_once!("Warning: glGetBufferParameteriv skipped because its output could not be staged."); return; }
+            None => {
+                log_once!("Warning: glGetBufferParameteriv skipped because its output could not be staged.");
+                return;
+            }
         };
         unsafe { gles.GetBufferParameteriv(target, pname, values.as_mut_ptr()) };
         if copy_values_to_guest(mem, params.cast(), &values).is_none() {
Diff in /Users/builder/clone/src/frameworks/opengles/gles_guest.rs:2562:
-            log_once!("Warning: glGetBufferParameteriv output could not be copied back to guest memory.");
+            log_once!(
+                "Warning: glGetBufferParameteriv output could not be copied back to guest memory."
+            );
         }
     })
 }
Diff in /Users/builder/clone/src/frameworks/opengles/gles_guest.rs:2587:
         let buffer_size = match usize::try_from(_get_buffer_size(env, target)) {
             Ok(size) => size,
             Err(_) => {
-                with_ctx_and_mem(env, |gles, _mem| unsafe {
-                    gles.UnmapBufferOES(target)
-                });
+                with_ctx_and_mem(env, |gles, _mem| unsafe { gles.UnmapBufferOES(target) });
                 return nil.cast();
             }
         };
Diff in /Users/builder/clone/src/frameworks/opengles/gles_guest.rs:2599:
         let host_bytes = unsafe { from_raw_parts(host_buffer as *const u8, buffer_size) };
         if env.mem.copy_to_guest(guest_buffer, host_bytes).is_none() {
             env.mem.free(guest_buffer.cast());
-            with_ctx_and_mem(env, |gles, _mem| unsafe {
-                gles.UnmapBufferOES(target)
-            });
+            with_ctx_and_mem(env, |gles, _mem| unsafe { gles.UnmapBufferOES(target) });
             return nil.cast();
         }
 
Diff in /Users/builder/clone/src/frameworks/opengles/gles_guest.rs:2654:
         let mut staged = Vec::new();
         if staged.try_reserve_exact(buffer_size).is_ok() {
             staged.resize(buffer_size, 0);
-            if env.mem.copy_from_guest(guest_buffer.cast_const().cast(), &mut staged).is_some() {
+            if env
+                .mem
+                .copy_from_guest(guest_buffer.cast_const().cast(), &mut staged)
+                .is_some()
+            {
                 unsafe {
                     host_buffer.copy_from(staged.as_mut_ptr().cast::<GLvoid>(), buffer_size);
                 }
Diff in /Users/builder/clone/src/frameworks/opengles/gles_guest.rs:2661:
             } else {
-                log_once!("Warning: glUnmapBufferOES could not copy guest edits to the native buffer.");
+                log_once!(
+                    "Warning: glUnmapBufferOES could not copy guest edits to the native buffer."
+                );
             }
         } else {
             log_once!("Warning: glUnmapBufferOES could not allocate its staging buffer.");
Diff in /Users/builder/clone/src/gdb.rs:297:
                     let length = GuestUSize::from_str_radix(length, 16).unwrap();
                     let mut packet = String::with_capacity(length as usize * 2);
                     let mut data = vec![0; length as usize];
-                    if env.mem.copy_from_guest(crate::mem::ConstVoidPtr::from_bits(addr), &mut data).is_some() {
+                    if env
+                        .mem
+                        .copy_from_guest(crate::mem::ConstVoidPtr::from_bits(addr), &mut data)
+                        .is_some()
+                    {
                         for byte in data {
                             write!(packet, "{byte:02x}").unwrap();
                         }
Diff in /Users/builder/clone/src/libc/arpa/inet.rs:8:
 use crate::libc::errno::{set_errno, EINVAL};
 use crate::libc::netdb::socklen_t;
 use crate::libc::sys::socket::AF_INET;
-use crate::mem::{ConstPtr, ConstVoidPtr, GuestUSize, MutPtr, MutVoidPtr, Ptr, SafeRead, SafeWrite};
+use crate::mem::{
+    ConstPtr, ConstVoidPtr, GuestUSize, MutPtr, MutVoidPtr, Ptr, SafeRead, SafeWrite,
+};
 use crate::{export_c_func, Environment};
 
 use crate::dyld::FunctionExports;
Diff in /Users/builder/clone/src/libc/clocale.rs:68:
     value.cast().cast_const()
 }
 
-pub const CONSTANTS: ConstantExports = &[(
-    "___mb_cur_max",
-    HostConstant::Custom(get_mb_cur_max),
-)];
+pub const CONSTANTS: ConstantExports = &[("___mb_cur_max", HostConstant::Custom(get_mb_cur_max))];
 
 pub const FUNCTIONS: FunctionExports = &[export_c_func!(setlocale(_, _))];
 
Diff in /Users/builder/clone/src/libc/cxxabi.rs:49:
         }
 
         let mutex_id = env.mutex_state.init_mutex(PTHREAD_MUTEX_DEFAULT);
-        env.libc_state
-            .cxxabi
-            .guards
-            .insert(guard, Guard { mutex_id, owner: None });
+        env.libc_state.cxxabi.guards.insert(
+            guard,
+            Guard {
+                mutex_id,
+                owner: None,
+            },
+        );
         mutex_id
     }
 }
Diff in /Users/builder/clone/src/libc/cxxabi.rs:75:
 }
 
 fn __cxa_guard_acquire(env: &mut Environment, guard: MutPtr<u32>) -> i32 {
-    assert!(!guard.is_null(), "__cxa_guard_acquire received a null guard");
+    assert!(
+        !guard.is_null(),
+        "__cxa_guard_acquire received a null guard"
+    );
     assert_eq!(
         guard.to_bits() & 3,
         0,
Diff in /Users/builder/clone/src/libc/cxxabi.rs:83:
     );
 
     if guard_word_is_initialized(env.mem.read(guard)) {
-        log_dbg!("__cxa_guard_acquire: guard {:?} is already initialized", guard);
+        log_dbg!(
+            "__cxa_guard_acquire: guard {:?} is already initialized",
+            guard
+        );
         return 0;
     }
 
Diff in /Users/builder/clone/src/libc/cxxabi.rs:206:
 
 /// Register a Darwin thread-local variable destructor for the current guest thread.
 /// Clang emits this entry point for Darwin C++ `thread_local` objects.
-fn _tlv_atexit(
-    env: &mut Environment,
-    function: GuestFunction,
-    object: MutVoidPtr,
-) {
+fn _tlv_atexit(env: &mut Environment, function: GuestFunction, object: MutVoidPtr) {
     if function.to_ptr().is_null() {
         return;
     }
Diff in /Users/builder/clone/src/libc/cxxabi.rs:268:
     // A callback may have registered another TLS terminator during shutdown.
     // Darwin's snapshot loop does not run it in this pass; discard that
     // post-snapshot list rather than leaving stale thread-owned state behind.
-    env.libc_state
-        .cxxabi
-        .thread_destructors
-        .remove(&thread_id);
+    env.libc_state.cxxabi.thread_destructors.remove(&thread_id);
 }
 pub fn finalize(env: &mut Environment, dso: MutVoidPtr) {
     log!("__cxa_finalize: running destructors for dso={:?}", dso);
Diff in /Users/builder/clone/src/libc/cxxabi.rs:316:
     export_c_func!(__cxa_guard_release(_)),
     export_c_func!(__cxa_guard_abort(_)),
 ];
-
 
 #[cfg(test)]
 mod guard_tests {
Diff in /Users/builder/clone/src/libc/dirent.rs:8:
 use crate::abi::GuestFunction;
 use crate::dyld::FunctionExports;
 use crate::fs::{FsNodeType, GuestPath};
-use crate::libc::errno::{get_errno, set_errno, EFAULT, EINVAL, ENOMEM, ENOENT, ENOTDIR, EOVERFLOW};
+use crate::libc::errno::{
+    get_errno, set_errno, EFAULT, EINVAL, ENOENT, ENOMEM, ENOTDIR, EOVERFLOW,
+};
 use crate::mem::{guest_size_of, ConstPtr, MutPtr, Ptr, SafeRead, SafeWrite};
 use crate::{export_c_func, impl_GuestRet_for_large_struct, Environment};
 use std::collections::HashMap;
Diff in /Users/builder/clone/src/libc/dirent.rs:131:
 
     let reserve_succeeded = {
         let state = State::get_mut(env);
-        state.open_dirs.try_reserve(1).is_ok()
-            && state.read_dirs.try_reserve(1).is_ok()
+        state.open_dirs.try_reserve(1).is_ok() && state.read_dirs.try_reserve(1).is_ok()
     };
     if !reserve_succeeded {
         env.mem.free(dir.cast());
Diff in /Users/builder/clone/src/libc/dirent.rs:151:
     // TODO: handle errno properly
     set_errno(env, 0);
 
-    if dirp.is_null() || !env.mem.is_valid_guest_range(dirp.cast_const().cast_void(), guest_size_of::<DIR>())
+    if dirp.is_null()
+        || !env
+            .mem
+            .is_valid_guest_range(dirp.cast_const().cast_void(), guest_size_of::<DIR>())
         || !env.libc_state.dirent.open_dirs.contains_key(&dirp)
     {
         set_errno(env, EFAULT);
Diff in /Users/builder/clone/src/libc/dirent.rs:364:
         assert_safe_write::<DIR>();
         assert_safe_write::<dirent>();
         assert_eq!(std::mem::size_of::<DIR>(), 4);
-        assert_eq!(std::mem::size_of::<dirent>(), 8 + 8 + 2 + 2 + 1 + MAXPATHLEN);
+        assert_eq!(
+            std::mem::size_of::<dirent>(),
+            8 + 8 + 2 + 2 + 1 + MAXPATHLEN
+        );
     }
 }
 
Diff in /Users/builder/clone/src/libc/dlfcn.rs:50:
 
 fn dlsym(env: &mut Environment, handle: MutVoidPtr, symbol: ConstPtr<u8>) -> MutVoidPtr {
     assert!(
-        handle == RTLD_DEFAULT || is_known_library(&env.mem.cstr_at_utf8_owned(handle.cast()).unwrap())
+        handle == RTLD_DEFAULT
+            || is_known_library(&env.mem.cstr_at_utf8_owned(handle.cast()).unwrap())
     );
     // For some reason, the symbols passed to dlsym() don't have the leading _.
     let symbol = format!("_{}", env.mem.cstr_at_utf8_owned(symbol).unwrap());
Diff in /Users/builder/clone/src/libc/dlfcn.rs:128:
 
 fn dlclose(env: &mut Environment, handle: MutVoidPtr) -> i32 {
     assert!(
-        handle == RTLD_DEFAULT || is_known_library(&env.mem.cstr_at_utf8_owned(handle.cast()).unwrap())
+        handle == RTLD_DEFAULT
+            || is_known_library(&env.mem.cstr_at_utf8_owned(handle.cast()).unwrap())
     );
     0 // success
 }
Diff in /Users/builder/clone/src/libc/fnmatch.rs:65:
         set_errno(env, EFAULT);
         return FNM_NOMATCH;
     };
-    if pattern_str.contains('\\') || pattern_str.contains('?') || pattern_str.contains('[') || flags != 0 {
+    if pattern_str.contains('\\')
+        || pattern_str.contains('?')
+        || pattern_str.contains('[')
+        || flags != 0
+    {
         set_errno(env, EINVAL);
         return FNM_NOMATCH;
     }
Diff in /Users/builder/clone/src/libc/generic_char.rs:6:
 //! Generic versions of string functions for use by [super::string] and
 //! [super::wchar].
 
-use crate::libc::errno::{set_errno, EFAULT, EOVERFLOW, ENOMEM};
+use crate::libc::errno::{set_errno, EFAULT, ENOMEM, EOVERFLOW};
 use crate::mem::{guest_size_of, ConstPtr, GuestUSize, MutPtr, Ptr, SafeRead, SafeWrite};
 use crate::Environment;
 use std::cmp::Ordering;
Diff in /Users/builder/clone/src/libc/generic_char.rs:28:
         let mut offset: GuestUSize = 0;
         loop {
             let value = env.mem.try_read(src + offset)?;
-            if value == Self::null() { return Some(result); }
+            if value == Self::null() {
+                return Some(result);
+            }
             result.try_reserve(1).ok()?;
             result.push(value);
             offset = offset.checked_add(1)?;
Diff in /Users/builder/clone/src/libc/generic_char.rs:49:
             set_errno(env, EOVERFLOW);
             return Ptr::null();
         };
-        if bytes > 0 && !env.mem.is_valid_guest_range(dest.cast_const().cast_void(), bytes) {
+        if bytes > 0
+            && !env
+                .mem
+                .is_valid_guest_range(dest.cast_const().cast_void(), bytes)
+        {
             set_errno(env, EFAULT);
             return Ptr::null();
         }
Diff in /Users/builder/clone/src/libc/generic_char.rs:77:
             return Ptr::null();
         };
         if bytes > 0
-            && (!env.mem.is_valid_guest_range(dest.cast_const().cast_void(), bytes)
+            && (!env
+                .mem
+                .is_valid_guest_range(dest.cast_const().cast_void(), bytes)
                 || !env.mem.is_valid_guest_range(src.cast_void(), bytes))
         {
             set_errno(env, EFAULT);
Diff in /Users/builder/clone/src/libc/generic_char.rs:102:
             return Ptr::null();
         };
         if bytes > 0
-            && (!env.mem.is_valid_guest_range(dest.cast_const().cast_void(), bytes)
+            && (!env
+                .mem
+                .is_valid_guest_range(dest.cast_const().cast_void(), bytes)
                 || !env.mem.is_valid_guest_range(src.cast_void(), bytes))
         {
             set_errno(env, EFAULT);
Diff in /Users/builder/clone/src/libc/generic_char.rs:118:
         b: ConstPtr<T>,
         n: GuestUSize,
     ) -> i32 {
-        if n == 0 { return 0; }
+        if n == 0 {
+            return 0;
+        }
         let Some(bytes) = n.checked_mul(guest_size_of::<T>()) else {
             set_errno(env, EOVERFLOW);
             return 0;
Diff in /Users/builder/clone/src/libc/generic_char.rs:164:
                 set_errno(env, EFAULT);
                 return Ptr::null();
             };
-            if value == c { return string + i; }
+            if value == c {
+                return string + i;
+            }
         }
         Ptr::null()
     }
Diff in /Users/builder/clone/src/libc/generic_char.rs:173:
         match Self::read_c_string(env, s) {
             Some(value) => match GuestUSize::try_from(value.len()) {
                 Ok(len) => len,
-                Err(_) => { set_errno(env, EOVERFLOW); 0 }
+                Err(_) => {
+                    set_errno(env, EOVERFLOW);
+                    0
+                }
             },
-            None => { set_errno(env, EFAULT); 0 }
+            None => {
+                set_errno(env, EFAULT);
+                0
+            }
         }
     }
 
Diff in /Users/builder/clone/src/libc/generic_char.rs:182:
     pub(super) fn strcpy(
-        env: &mut Environment, dest: MutPtr<T>, src: ConstPtr<T>, bufsz: GuestUSize,
+        env: &mut Environment,
+        dest: MutPtr<T>,
+        src: ConstPtr<T>,
+        bufsz: GuestUSize,
     ) -> MutPtr<T> {
-        let Some(source) = Self::read_c_string(env, src) else { set_errno(env, EFAULT); return Ptr::null(); };
-        let Some(required) = GuestUSize::try_from(source.len()).ok().and_then(|n| n.checked_add(1)) else {
-            set_errno(env, EOVERFLOW); return Ptr::null();
+        let Some(source) = Self::read_c_string(env, src) else {
+            set_errno(env, EFAULT);
+            return Ptr::null();
         };
-        if required > bufsz { panic!("Buffer overrun"); }
+        let Some(required) = GuestUSize::try_from(source.len())
+            .ok()
+            .and_then(|n| n.checked_add(1))
+        else {
+            set_errno(env, EOVERFLOW);
+            return Ptr::null();
+        };
+        if required > bufsz {
+            panic!("Buffer overrun");
+        }
         let Some(bytes) = required.checked_mul(guest_size_of::<T>()) else {
-            set_errno(env, EOVERFLOW); return Ptr::null();
+            set_errno(env, EOVERFLOW);
+            return Ptr::null();
         };
-        if !env.mem.is_valid_guest_range(dest.cast_const().cast_void(), bytes) {
-            set_errno(env, EFAULT); return Ptr::null();
+        if !env
+            .mem
+            .is_valid_guest_range(dest.cast_const().cast_void(), bytes)
+        {
+            set_errno(env, EFAULT);
+            return Ptr::null();
         }
-        for (i, value) in source.into_iter().chain(std::iter::once(Self::null())).enumerate() {
+        for (i, value) in source
+            .into_iter()
+            .chain(std::iter::once(Self::null()))
+            .enumerate()
+        {
             if env.mem.try_write(dest + i as GuestUSize, value).is_none() {
-                set_errno(env, EFAULT); return Ptr::null();
+                set_errno(env, EFAULT);
+                return Ptr::null();
             }
         }
         dest
Diff in /Users/builder/clone/src/libc/generic_char.rs:202:
     }
 
     pub(super) fn strcat(
-        env: &mut Environment, dest: MutPtr<T>, src: ConstPtr<T>, bufsz: GuestUSize,
+        env: &mut Environment,
+        dest: MutPtr<T>,
+        src: ConstPtr<T>,
+        bufsz: GuestUSize,
     ) -> MutPtr<T> {
-        let Some(mut destination) = Self::read_c_string(env, dest.cast_const()) else { set_errno(env, EFAULT); return Ptr::null(); };
-        let Some(source) = Self::read_c_string(env, src) else { set_errno(env, EFAULT); return Ptr::null(); };
-        let Some(required) = destination.len().checked_add(source.len()).and_then(|n| n.checked_add(1)) else {
-            set_errno(env, EOVERFLOW); return Ptr::null();
+        let Some(mut destination) = Self::read_c_string(env, dest.cast_const()) else {
+            set_errno(env, EFAULT);
+            return Ptr::null();
         };
-        if required as u128 > bufsz as u128 { panic!("strcat overflowed"); }
-        let Some(bytes) = GuestUSize::try_from(required).ok().and_then(|n| n.checked_mul(guest_size_of::<T>())) else {
-            set_errno(env, EOVERFLOW); return Ptr::null();
+        let Some(source) = Self::read_c_string(env, src) else {
+            set_errno(env, EFAULT);
+            return Ptr::null();
         };
-        if !env.mem.is_valid_guest_range(dest.cast_const().cast_void(), bytes) {
-            set_errno(env, EFAULT); return Ptr::null();
+        let Some(required) = destination
+            .len()
+            .checked_add(source.len())
+            .and_then(|n| n.checked_add(1))
+        else {
+            set_errno(env, EOVERFLOW);
+            return Ptr::null();
+        };
+        if required as u128 > bufsz as u128 {
+            panic!("strcat overflowed");
         }
+        let Some(bytes) = GuestUSize::try_from(required)
+            .ok()
+            .and_then(|n| n.checked_mul(guest_size_of::<T>()))
+        else {
+            set_errno(env, EOVERFLOW);
+            return Ptr::null();
+        };
+        if !env
+            .mem
+            .is_valid_guest_range(dest.cast_const().cast_void(), bytes)
+        {
+            set_errno(env, EFAULT);
+            return Ptr::null();
+        }
         destination.extend_from_slice(&source);
         destination.push(Self::null());
         for (i, value) in destination.into_iter().enumerate() {
Diff in /Users/builder/clone/src/libc/generic_char.rs:222:
             if env.mem.try_write(dest + i as GuestUSize, value).is_none() {
-                set_errno(env, EFAULT); return Ptr::null();
+                set_errno(env, EFAULT);
+                return Ptr::null();
             }
         }
         dest
Diff in /Users/builder/clone/src/libc/generic_char.rs:227:
     }
 
     pub(super) fn strspn(
-        env: &mut Environment, s: ConstPtr<T>, charset: ConstPtr<T>,
+        env: &mut Environment,
+        s: ConstPtr<T>,
+        charset: ConstPtr<T>,
     ) -> GuestUSize {
-        let (Some(string), Some(set)) = (Self::read_c_string(env, s), Self::read_c_string(env, charset)) else {
-            set_errno(env, EFAULT); return 0;
+        let (Some(string), Some(set)) = (
+            Self::read_c_string(env, s),
+            Self::read_c_string(env, charset),
+        ) else {
+            set_errno(env, EFAULT);
+            return 0;
         };
         let mut count = 0usize;
         for ch in string {
Diff in /Users/builder/clone/src/libc/generic_char.rs:237:
-            if !set.contains(&ch) { break; }
+            if !set.contains(&ch) {
+                break;
+            }
             count += 1;
         }
-        GuestUSize::try_from(count).unwrap_or_else(|_| { set_errno(env, EOVERFLOW); 0 })
+        GuestUSize::try_from(count).unwrap_or_else(|_| {
+            set_errno(env, EOVERFLOW);
+            0
+        })
     }
 
     pub(super) fn strcspn(
Diff in /Users/builder/clone/src/libc/generic_char.rs:244:
-        env: &mut Environment, s: ConstPtr<T>, charset: ConstPtr<T>,
+        env: &mut Environment,
+        s: ConstPtr<T>,
+        charset: ConstPtr<T>,
     ) -> GuestUSize {
-        let (Some(string), Some(set)) = (Self::read_c_string(env, s), Self::read_c_string(env, charset)) else {
-            set_errno(env, EFAULT); return 0;
+        let (Some(string), Some(set)) = (
+            Self::read_c_string(env, s),
+            Self::read_c_string(env, charset),
+        ) else {
+            set_errno(env, EFAULT);
+            return 0;
         };
         let count = string.iter().take_while(|ch| !set.contains(ch)).count();
-        GuestUSize::try_from(count).unwrap_or_else(|_| { set_errno(env, EOVERFLOW); 0 })
+        GuestUSize::try_from(count).unwrap_or_else(|_| {
+            set_errno(env, EOVERFLOW);
+            0
+        })
     }
 
     pub(super) fn strncpy(
Diff in /Users/builder/clone/src/libc/generic_char.rs:264:
             set_errno(env, EOVERFLOW);
             return Ptr::null();
         };
-        if bytes > 0 && !env.mem.is_valid_guest_range(dest.cast_const().cast_void(), bytes) {
+        if bytes > 0
+            && !env
+                .mem
+                .is_valid_guest_range(dest.cast_const().cast_void(), bytes)
+        {
             set_errno(env, EFAULT);
             return Ptr::null();
         }
Diff in /Users/builder/clone/src/libc/generic_char.rs:277:
                     set_errno(env, EFAULT);
                     return Ptr::null();
                 };
-                if ch == Self::null() { ended = true; }
+                if ch == Self::null() {
+                    ended = true;
+                }
                 ch
             };
             if env.mem.try_write(dest + i, value).is_none() {
Diff in /Users/builder/clone/src/libc/generic_char.rs:289:
     }
 
     pub(super) fn strdup(env: &mut Environment, src: ConstPtr<T>) -> MutPtr<T> {
-        let Some(source) = Self::read_c_string(env, src) else { set_errno(env, EFAULT); return Ptr::null(); };
-        let Some(count) = GuestUSize::try_from(source.len()).ok().and_then(|n| n.checked_add(1)) else {
-            set_errno(env, EOVERFLOW); return Ptr::null();
+        let Some(source) = Self::read_c_string(env, src) else {
+            set_errno(env, EFAULT);
+            return Ptr::null();
         };
-        let Some(bytes) = count.checked_mul(guest_size_of::<T>()) else { set_errno(env, EOVERFLOW); return Ptr::null(); };
+        let Some(count) = GuestUSize::try_from(source.len())
+            .ok()
+            .and_then(|n| n.checked_add(1))
+        else {
+            set_errno(env, EOVERFLOW);
+            return Ptr::null();
+        };
+        let Some(bytes) = count.checked_mul(guest_size_of::<T>()) else {
+            set_errno(env, EOVERFLOW);
+            return Ptr::null();
+        };
         let new = env.mem.alloc(bytes).cast::<T>();
-        if new.is_null() { set_errno(env, ENOMEM); return Ptr::null(); }
-        for (i, value) in source.into_iter().chain(std::iter::once(Self::null())).enumerate() {
+        if new.is_null() {
+            set_errno(env, ENOMEM);
+            return Ptr::null();
+        }
+        for (i, value) in source
+            .into_iter()
+            .chain(std::iter::once(Self::null()))
+            .enumerate()
+        {
             if env.mem.try_write(new + i as GuestUSize, value).is_none() {
                 env.mem.free(new.cast());
                 set_errno(env, EFAULT);
Diff in /Users/builder/clone/src/libc/generic_char.rs:308:
 
     pub(super) fn strcmp(env: &mut Environment, a: ConstPtr<T>, b: ConstPtr<T>) -> i32 {
         let (Some(a), Some(b)) = (Self::read_c_string(env, a), Self::read_c_string(env, b)) else {
-            set_errno(env, EFAULT); return 0;
+            set_errno(env, EFAULT);
+            return 0;
         };
-        match a.cmp(&b) { Ordering::Less => -1, Ordering::Equal => 0, Ordering::Greater => 1 }
+        match a.cmp(&b) {
+            Ordering::Less => -1,
+            Ordering::Equal => 0,
+            Ordering::Greater => 1,
+        }
     }
 
     pub(super) fn strncmp(
Diff in /Users/builder/clone/src/libc/generic_char.rs:317:
-        env: &mut Environment, a: ConstPtr<T>, b: ConstPtr<T>, n: GuestUSize,
+        env: &mut Environment,
+        a: ConstPtr<T>,
+        b: ConstPtr<T>,
+        n: GuestUSize,
     ) -> i32 {
-        if n == 0 { return 0; }
+        if n == 0 {
+            return 0;
+        }
         for offset in 0..n {
-            let (Some(char_a), Some(char_b)) = (env.mem.try_read(a + offset), env.mem.try_read(b + offset)) else {
-                set_errno(env, EFAULT); return 0;
+            let (Some(char_a), Some(char_b)) =
+                (env.mem.try_read(a + offset), env.mem.try_read(b + offset))
+            else {
+                set_errno(env, EFAULT);
+                return 0;
             };
             match char_a.cmp(&char_b) {
                 Ordering::Less => return -1,
Diff in /Users/builder/clone/src/libc/generic_char.rs:332:
     }
 
     pub(super) fn strncat(
-        env: &mut Environment, s1: MutPtr<T>, s2: ConstPtr<T>, n: GuestUSize,
+        env: &mut Environment,
+        s1: MutPtr<T>,
+        s2: ConstPtr<T>,
+        n: GuestUSize,
     ) -> MutPtr<T> {
-        let Some(mut first) = Self::read_c_string(env, s1.cast_const()) else { set_errno(env, EFAULT); return Ptr::null(); };
+        let Some(mut first) = Self::read_c_string(env, s1.cast_const()) else {
+            set_errno(env, EFAULT);
+            return Ptr::null();
+        };
         let mut second = Vec::new();
         for i in 0..n {
-            let Some(ch) = env.mem.try_read(s2 + i) else { set_errno(env, EFAULT); return Ptr::null(); };
-            if ch == Self::null() { break; }
-            if second.try_reserve(1).is_err() { set_errno(env, ENOMEM); return Ptr::null(); }
+            let Some(ch) = env.mem.try_read(s2 + i) else {
+                set_errno(env, EFAULT);
+                return Ptr::null();
+            };
+            if ch == Self::null() {
+                break;
+            }
+            if second.try_reserve(1).is_err() {
+                set_errno(env, ENOMEM);
+                return Ptr::null();
+            }
             second.push(ch);
         }
-        let Some(required) = first.len().checked_add(second.len()).and_then(|v| v.checked_add(1)) else {
-            set_errno(env, EOVERFLOW); return Ptr::null();
+        let Some(required) = first
+            .len()
+            .checked_add(second.len())
+            .and_then(|v| v.checked_add(1))
+        else {
+            set_errno(env, EOVERFLOW);
+            return Ptr::null();
         };
-        let Some(bytes) = GuestUSize::try_from(required).ok().and_then(|v| v.checked_mul(guest_size_of::<T>())) else {
-            set_errno(env, EOVERFLOW); return Ptr::null();
+        let Some(bytes) = GuestUSize::try_from(required)
+            .ok()
+            .and_then(|v| v.checked_mul(guest_size_of::<T>()))
+        else {
+            set_errno(env, EOVERFLOW);
+            return Ptr::null();
         };
-        if !env.mem.is_valid_guest_range(s1.cast_const().cast_void(), bytes) {
-            set_errno(env, EFAULT); return Ptr::null();
+        if !env
+            .mem
+            .is_valid_guest_range(s1.cast_const().cast_void(), bytes)
+        {
+            set_errno(env, EFAULT);
+            return Ptr::null();
         }
         first.extend_from_slice(&second);
         first.push(Self::null());
Diff in /Users/builder/clone/src/libc/generic_char.rs:356:
         for (i, value) in first.into_iter().enumerate() {
             if env.mem.try_write(s1 + i as GuestUSize, value).is_none() {
-                set_errno(env, EFAULT); return Ptr::null();
+                set_errno(env, EFAULT);
+                return Ptr::null();
             }
         }
         s1
Diff in /Users/builder/clone/src/libc/generic_char.rs:362:
     }
 
     pub(super) fn strstr(
-        env: &mut Environment, string: ConstPtr<T>, substring: ConstPtr<T>,
+        env: &mut Environment,
+        string: ConstPtr<T>,
+        substring: ConstPtr<T>,
     ) -> ConstPtr<T> {
-        let (Some(haystack), Some(needle)) = (Self::read_c_string(env, string), Self::read_c_string(env, substring)) else {
-            set_errno(env, EFAULT); return Ptr::null();
+        let (Some(haystack), Some(needle)) = (
+            Self::read_c_string(env, string),
+            Self::read_c_string(env, substring),
+        ) else {
+            set_errno(env, EFAULT);
+            return Ptr::null();
         };
-        if needle.is_empty() { return string; }
-        if needle.len() > haystack.len() { return Ptr::null(); }
+        if needle.is_empty() {
+            return string;
+        }
+        if needle.len() > haystack.len() {
+            return Ptr::null();
+        }
         for offset in 0..=haystack.len() - needle.len() {
             if haystack[offset..offset + needle.len()] == needle[..] {
                 return string + offset as GuestUSize;
Diff in /Users/builder/clone/src/libc/generic_char.rs:378:
     }
 
     pub(super) fn strchr(env: &mut Environment, string: ConstPtr<T>, char: T) -> ConstPtr<T> {
-        let Some(value) = Self::read_c_string(env, string) else { set_errno(env, EFAULT); return Ptr::null(); };
-        if char == Self::null() { return string + value.len() as GuestUSize; }
-        value.iter().position(|ch| *ch == char)
-            .map(|offset| string + offset as GuestUSize).unwrap_or_else(Ptr::null)
+        let Some(value) = Self::read_c_string(env, string) else {
+            set_errno(env, EFAULT);
+            return Ptr::null();
+        };
+        if char == Self::null() {
+            return string + value.len() as GuestUSize;
+        }
+        value
+            .iter()
+            .position(|ch| *ch == char)
+            .map(|offset| string + offset as GuestUSize)
+            .unwrap_or_else(Ptr::null)
     }
 
     pub(super) fn strrchr(env: &mut Environment, string: ConstPtr<T>, char: T) -> ConstPtr<T> {
Diff in /Users/builder/clone/src/libc/generic_char.rs:388:
-        let Some(value) = Self::read_c_string(env, string) else { set_errno(env, EFAULT); return Ptr::null(); };
-        if char == Self::null() { return string + value.len() as GuestUSize; }
-        value.iter().rposition(|ch| *ch == char)
-            .map(|offset| string + offset as GuestUSize).unwrap_or_else(Ptr::null)
+        let Some(value) = Self::read_c_string(env, string) else {
+            set_errno(env, EFAULT);
+            return Ptr::null();
+        };
+        if char == Self::null() {
+            return string + value.len() as GuestUSize;
+        }
+        value
+            .iter()
+            .rposition(|ch| *ch == char)
+            .map(|offset| string + offset as GuestUSize)
+            .unwrap_or_else(Ptr::null)
     }
 
     pub(super) fn strpbrk(
Diff in /Users/builder/clone/src/libc/generic_char.rs:395:
-        env: &mut Environment, string: ConstPtr<T>, charset: ConstPtr<T>,
+        env: &mut Environment,
+        string: ConstPtr<T>,
+        charset: ConstPtr<T>,
     ) -> ConstPtr<T> {
-        let (Some(value), Some(set)) = (Self::read_c_string(env, string), Self::read_c_string(env, charset)) else {
-            set_errno(env, EFAULT); return Ptr::null();
+        let (Some(value), Some(set)) = (
+            Self::read_c_string(env, string),
+            Self::read_c_string(env, charset),
+        ) else {
+            set_errno(env, EFAULT);
+            return Ptr::null();
         };
-        value.iter().position(|ch| set.contains(ch))
-            .map(|offset| string + offset as GuestUSize).unwrap_or_else(Ptr::null)
+        value
+            .iter()
+            .position(|ch| set.contains(ch))
+            .map(|offset| string + offset as GuestUSize)
+            .unwrap_or_else(Ptr::null)
     }
 
     pub(super) fn strlcpy(
Diff in /Users/builder/clone/src/libc/generic_char.rs:405:
-        env: &mut Environment, dst: MutPtr<T>, src: ConstPtr<T>, size: GuestUSize,
+        env: &mut Environment,
+        dst: MutPtr<T>,
+        src: ConstPtr<T>,
+        size: GuestUSize,
     ) -> GuestUSize {
-        let Some(source) = Self::read_c_string(env, src) else { set_errno(env, EFAULT); return 0; };
-        let Ok(source_len) = GuestUSize::try_from(source.len()) else { set_errno(env, EOVERFLOW); return 0; };
-        if size == 0 { return source_len; }
+        let Some(source) = Self::read_c_string(env, src) else {
+            set_errno(env, EFAULT);
+            return 0;
+        };
+        let Ok(source_len) = GuestUSize::try_from(source.len()) else {
+            set_errno(env, EOVERFLOW);
+            return 0;
+        };
+        if size == 0 {
+            return source_len;
+        }
         let Some(bytes) = size.checked_mul(guest_size_of::<T>()) else {
-            set_errno(env, EOVERFLOW); return 0;
+            set_errno(env, EOVERFLOW);
+            return 0;
         };
-        if !env.mem.is_valid_guest_range(dst.cast_const().cast_void(), bytes) {
-            set_errno(env, EFAULT); return 0;
+        if !env
+            .mem
+            .is_valid_guest_range(dst.cast_const().cast_void(), bytes)
+        {
+            set_errno(env, EFAULT);
+            return 0;
         }
-        let count = source.len().min(usize::try_from(size - 1).unwrap_or(usize::MAX));
-        for (i, value) in source.iter().take(count).copied().chain(std::iter::once(Self::null())).enumerate() {
+        let count = source
+            .len()
+            .min(usize::try_from(size - 1).unwrap_or(usize::MAX));
+        for (i, value) in source
+            .iter()
+            .take(count)
+            .copied()
+            .chain(std::iter::once(Self::null()))
+            .enumerate()
+        {
             if env.mem.try_write(dst + i as GuestUSize, value).is_none() {
-                set_errno(env, EFAULT); return 0;
+                set_errno(env, EFAULT);
+                return 0;
             }
         }
         source_len
Diff in /Users/builder/clone/src/libc/glob.rs:47:
     pglob: MutPtr<glob_t>,
 ) -> i32 {
     set_errno(env, 0);
-    if pattern.is_null() || pglob.is_null()
-        || !env.mem.is_valid_guest_range(pglob.cast_const().cast_void(), guest_size_of::<glob_t>())
+    if pattern.is_null()
+        || pglob.is_null()
+        || !env
+            .mem
+            .is_valid_guest_range(pglob.cast_const().cast_void(), guest_size_of::<glob_t>())
     {
         set_errno(env, EFAULT);
         return -1;
Diff in /Users/builder/clone/src/libc/glob.rs:73:
         return -1;
     };
     let directory = if directory.is_empty() { "/" } else { directory };
-    if directory.contains('*') || directory.contains('?') || directory.contains('[')
-        || subpattern.contains('?') || subpattern.contains('[') || subpattern.contains('/')
+    if directory.contains('*')
+        || directory.contains('?')
+        || directory.contains('[')
+        || subpattern.contains('?')
+        || subpattern.contains('[')
+        || subpattern.contains('/')
     {
         set_errno(env, EINVAL);
         return -1;
Diff in /Users/builder/clone/src/libc/glob.rs:82:
     let has_star_wildcard = subpattern.contains('*');
     let mut tmp_glob = match env.mem.try_read(pglob) {
         Some(value) => value,
-        None => { set_errno(env, EFAULT); return -1; }
+        None => {
+            set_errno(env, EFAULT);
+            return -1;
+        }
     };
-    let offs = if flags & GLOB_DOOFFS != 0 { tmp_glob.gl_offs } else { 0 };
+    let offs = if flags & GLOB_DOOFFS != 0 {
+        tmp_glob.gl_offs
+    } else {
+        0
+    };
 
     let dir_len = match GuestUSize::try_from(directory.len()) {
         Ok(value) => value,
Diff in /Users/builder/clone/src/libc/glob.rs:91:
-        Err(_) => { set_errno(env, EOVERFLOW); return -1; }
+        Err(_) => {
+            set_errno(env, EOVERFLOW);
+            return -1;
+        }
     };
     let Some(dir_cstr_size) = dir_len.checked_add(1) else {
-        set_errno(env, EOVERFLOW); return -1;
+        set_errno(env, EOVERFLOW);
+        return -1;
     };
     let directory_c_str = env.mem.alloc(dir_cstr_size).cast::<u8>();
-    if directory_c_str.is_null() { set_errno(env, ENOMEM); return -1; }
-    if env.mem.copy_to_guest(directory_c_str.cast(), directory.as_bytes()).is_none()
+    if directory_c_str.is_null() {
+        set_errno(env, ENOMEM);
+        return -1;
+    }
+    if env
+        .mem
+        .copy_to_guest(directory_c_str.cast(), directory.as_bytes())
+        .is_none()
         || env.mem.try_write(directory_c_str + dir_len, 0u8).is_none()
     {
         env.mem.free(directory_c_str.cast());
Diff in /Users/builder/clone/src/libc/glob.rs:104:
     }
     let dirp: MutPtr<DIR> = opendir(env, directory_c_str.cast_const());
     env.mem.free(directory_c_str.cast());
-    if dirp.is_null() { return -1; }
+    if dirp.is_null() {
+        return -1;
+    }
 
     let subpattern_len = match GuestUSize::try_from(subpattern.len()) {
         Ok(value) => value,
Diff in /Users/builder/clone/src/libc/glob.rs:111:
-        Err(_) => { closedir(env, dirp); set_errno(env, EOVERFLOW); return -1; }
+        Err(_) => {
+            closedir(env, dirp);
+            set_errno(env, EOVERFLOW);
+            return -1;
+        }
     };
     let Some(subpattern_size) = subpattern_len.checked_add(1) else {
-        closedir(env, dirp); set_errno(env, EOVERFLOW); return -1;
+        closedir(env, dirp);
+        set_errno(env, EOVERFLOW);
+        return -1;
     };
     let subpattern_c_str = env.mem.alloc(subpattern_size).cast::<u8>();
     if subpattern_c_str.is_null() {
Diff in /Users/builder/clone/src/libc/glob.rs:118:
-        closedir(env, dirp); set_errno(env, ENOMEM); return -1;
+        closedir(env, dirp);
+        set_errno(env, ENOMEM);
+        return -1;
     }
-    if env.mem.copy_to_guest(subpattern_c_str.cast(), subpattern.as_bytes()).is_none()
-        || env.mem.try_write(subpattern_c_str + subpattern_len, 0u8).is_none()
+    if env
+        .mem
+        .copy_to_guest(subpattern_c_str.cast(), subpattern.as_bytes())
+        .is_none()
+        || env
+            .mem
+            .try_write(subpattern_c_str + subpattern_len, 0u8)
+            .is_none()
     {
         env.mem.free(subpattern_c_str.cast());
         closedir(env, dirp);
Diff in /Users/builder/clone/src/libc/glob.rs:143:
         };
         if fnmatch(env, subpattern_c_str.cast_const(), name_ptr, 0) == 0 {
             let Some(name_len) = GuestUSize::try_from(name_bytes.len()).ok() else {
-                set_errno(env, EOVERFLOW); read_error = EOVERFLOW; break;
+                set_errno(env, EOVERFLOW);
+                read_error = EOVERFLOW;
+                break;
             };
             let separator_len: GuestUSize = if directory == "/" { 0 } else { 1 };
-            let Some(path_size) = dir_len.checked_add(separator_len).and_then(|v| v.checked_add(name_len)).and_then(|v| v.checked_add(1)) else {
-                set_errno(env, EOVERFLOW); read_error = EOVERFLOW; break;
+            let Some(path_size) = dir_len
+                .checked_add(separator_len)
+                .and_then(|v| v.checked_add(name_len))
+                .and_then(|v| v.checked_add(1))
+            else {
+                set_errno(env, EOVERFLOW);
+                read_error = EOVERFLOW;
+                break;
             };
             let path = env.mem.alloc(path_size).cast::<u8>();
-            if path.is_null() { set_errno(env, ENOMEM); read_error = ENOMEM; break; }
+            if path.is_null() {
+                set_errno(env, ENOMEM);
+                read_error = ENOMEM;
+                break;
+            }
             let mut path_bytes = Vec::new();
             let Ok(host_size) = usize::try_from(path_size - 1) else {
-                env.mem.free(path.cast()); set_errno(env, EOVERFLOW); read_error = EOVERFLOW; break;
+                env.mem.free(path.cast());
+                set_errno(env, EOVERFLOW);
+                read_error = EOVERFLOW;
+                break;
             };
             if path_bytes.try_reserve_exact(host_size).is_err() {
-                env.mem.free(path.cast()); set_errno(env, ENOMEM); read_error = ENOMEM; break;
+                env.mem.free(path.cast());
+                set_errno(env, ENOMEM);
+                read_error = ENOMEM;
+                break;
             }
             path_bytes.extend_from_slice(directory.as_bytes());
-            if directory != "/" { path_bytes.push(b'/'); }
+            if directory != "/" {
+                path_bytes.push(b'/');
+            }
             path_bytes.extend_from_slice(&name_bytes);
             if env.mem.copy_to_guest(path.cast(), &path_bytes).is_none()
                 || env.mem.try_write(path + (path_size - 1), 0u8).is_none()
Diff in /Users/builder/clone/src/libc/glob.rs:166:
             {
-                env.mem.free(path.cast()); set_errno(env, EFAULT); read_error = EFAULT; break;
+                env.mem.free(path.cast());
+                set_errno(env, EFAULT);
+                read_error = EFAULT;
+                break;
             }
             if matches.try_reserve(1).is_err() {
-                env.mem.free(path.cast()); set_errno(env, ENOMEM); read_error = ENOMEM; break;
+                env.mem.free(path.cast());
+                set_errno(env, ENOMEM);
+                read_error = ENOMEM;
+                break;
             }
             matches.push(path);
         }
Diff in /Users/builder/clone/src/libc/glob.rs:175:
     env.mem.free(subpattern_c_str.cast());
     closedir(env, dirp);
     if read_error != 0 {
-        for path in matches { env.mem.free(path.cast()); }
+        for path in matches {
+            env.mem.free(path.cast());
+        }
         set_errno(env, read_error);
         return -1;
     }
Diff in /Users/builder/clone/src/libc/glob.rs:182:
 
     let Ok(out_count) = GuestUSize::try_from(matches.len()) else {
-        for path in matches { env.mem.free(path.cast()); }
+        for path in matches {
+            env.mem.free(path.cast());
+        }
         set_errno(env, EOVERFLOW);
         return -1;
     };
Diff in /Users/builder/clone/src/libc/glob.rs:188:
     let Some(total_count) = out_count.checked_add(offs) else {
-        for path in matches { env.mem.free(path.cast()); }
+        for path in matches {
+            env.mem.free(path.cast());
+        }
         set_errno(env, EOVERFLOW);
         return -1;
     };
Diff in /Users/builder/clone/src/libc/glob.rs:193:
     let Some(pointer_count) = total_count.checked_add(1) else {
-        for path in matches { env.mem.free(path.cast()); }
+        for path in matches {
+            env.mem.free(path.cast());
+        }
         set_errno(env, EOVERFLOW);
         return -1;
     };
Diff in /Users/builder/clone/src/libc/glob.rs:198:
     let Some(pointer_bytes) = pointer_count.checked_mul(guest_size_of::<MutPtr<u8>>()) else {
-        for path in matches { env.mem.free(path.cast()); }
+        for path in matches {
+            env.mem.free(path.cast());
+        }
         set_errno(env, EOVERFLOW);
         return -1;
     };
Diff in /Users/builder/clone/src/libc/glob.rs:203:
     let list_out: MutPtr<MutPtr<u8>> = env.mem.calloc(pointer_bytes).cast();
     if list_out.is_null() {
-        for path in matches { env.mem.free(path.cast()); }
+        for path in matches {
+            env.mem.free(path.cast());
+        }
         set_errno(env, ENOMEM);
         return -1;
     }
Diff in /Users/builder/clone/src/libc/glob.rs:210:
     for (idx, path) in matches.iter().copied().enumerate() {
         if env.mem.try_write(start + idx as GuestUSize, path).is_none() {
             env.mem.free(list_out.cast());
-            for path in matches.iter().copied() { env.mem.free(path.cast()); }
+            for path in matches.iter().copied() {
+                env.mem.free(path.cast());
+            }
             set_errno(env, EFAULT);
             return -1;
         }
Diff in /Users/builder/clone/src/libc/glob.rs:217:
     }
     let Ok(match_count) = i32::try_from(out_count) else {
         env.mem.free(list_out.cast());
-        for path in matches { env.mem.free(path.cast()); }
+        for path in matches {
+            env.mem.free(path.cast());
+        }
         set_errno(env, EOVERFLOW);
         return -1;
     };
Diff in /Users/builder/clone/src/libc/glob.rs:224:
     tmp_glob.gl_pathc = out_count;
     tmp_glob.gl_matchc = match_count;
-    tmp_glob.gl_flags = if has_star_wildcard { flags | GLOB_MAGCHAR } else { flags & !GLOB_MAGCHAR };
+    tmp_glob.gl_flags = if has_star_wildcard {
+        flags | GLOB_MAGCHAR
+    } else {
+        flags & !GLOB_MAGCHAR
+    };
     tmp_glob.gl_pathv = list_out;
     if env.mem.try_write(pglob, tmp_glob).is_none() {
         env.mem.free(list_out.cast());
Diff in /Users/builder/clone/src/libc/glob.rs:230:
-        for path in matches { env.mem.free(path.cast()); }
+        for path in matches {
+            env.mem.free(path.cast());
+        }
         set_errno(env, EFAULT);
         return -1;
     }
Diff in /Users/builder/clone/src/libc/glob.rs:234:
-    if out_count > 0 { 0 } else { GLOB_NOMATCH }
+    if out_count > 0 {
+        0
+    } else {
+        GLOB_NOMATCH
+    }
 }
 
 fn globfree(env: &mut Environment, pglob: MutPtr<glob_t>) {
Diff in /Users/builder/clone/src/libc/glob.rs:238:
-    if pglob.is_null() || !env.mem.is_valid_guest_range(pglob.cast_const().cast_void(), guest_size_of::<glob_t>()) {
+    if pglob.is_null()
+        || !env
+            .mem
+            .is_valid_guest_range(pglob.cast_const().cast_void(), guest_size_of::<glob_t>())
+    {
         set_errno(env, EFAULT);
         return;
     }
Diff in /Users/builder/clone/src/libc/glob.rs:243:
         set_errno(env, EFAULT);
         return;
     };
-    if tmp_glob.gl_pathv.is_null() { return; }
-    let offs = if tmp_glob.gl_flags & GLOB_DOOFFS != 0 { tmp_glob.gl_offs } else { 0 };
+    if tmp_glob.gl_pathv.is_null() {
+        return;
+    }
+    let offs = if tmp_glob.gl_flags & GLOB_DOOFFS != 0 {
+        tmp_glob.gl_offs
+    } else {
+        0
+    };
     for i in 0..tmp_glob.gl_pathc {
-        let Some(index) = offs.checked_add(i) else { set_errno(env, EOVERFLOW); break; };
+        let Some(index) = offs.checked_add(i) else {
+            set_errno(env, EOVERFLOW);
+            break;
+        };
         let Some(match_) = env.mem.try_read(tmp_glob.gl_pathv + index) else {
             set_errno(env, EFAULT);
             break;
Diff in /Users/builder/clone/src/libc/glob.rs:253:
         };
-        if !match_.is_null() { env.mem.free(match_.cast()); }
+        if !match_.is_null() {
+            env.mem.free(match_.cast());
+        }
     }
     env.mem.free(tmp_glob.gl_pathv.cast());
 }
Diff in /Users/builder/clone/src/libc/keymgr.rs:18:
 }
 
 fn get_and_lock_processwide_ptr_inner(env: &mut Environment, key: i32) -> Result<MutVoidPtr, i32> {
-    log!("KeyMgr get-and-lock: key={}, thread={}", key, env.current_thread);
+    log!(
+        "KeyMgr get-and-lock: key={}, thread={}",
+        key,
+        env.current_thread
+    );
     match env.libc_state.keymgr.processwide_ptrs.entry(key) {
         Entry::Vacant(entry) => {
             entry.insert((Ptr::null(), Some(env.current_thread)));
Diff in /Users/builder/clone/src/libc/keymgr.rs:25:
-            log!("KeyMgr key {} first access: returning NULL with lock held", key);
+            log!(
+                "KeyMgr key {} first access: returning NULL with lock held",
+                key
+            );
             Ok(Ptr::null())
         }
         Entry::Occupied(mut entry) => {
Diff in /Users/builder/clone/src/libc/keymgr.rs:33:
             assert!(entry.1.is_none());
 
             entry.1 = Some(env.current_thread);
-            log!("KeyMgr key {} existing pointer {:?}: lock acquired", key, entry.0);
+            log!(
+                "KeyMgr key {} existing pointer {:?}: lock acquired",
+                key,
+                entry.0
+            );
             Ok(entry.0)
         }
     }
Diff in /Users/builder/clone/src/libc/mach/arm/task.rs:9:
 use crate::libc::mach::core_types::natural_t;
 use crate::libc::mach::init::MACH_TASK_SELF;
 use crate::libc::mach::port::mach_port_t;
-use crate::libc::mach::thread_info::{kern_return_t, thread_state_flavor_t, KERN_INVALID_ARGUMENT, KERN_SUCCESS};
+use crate::libc::mach::thread_info::{
+    kern_return_t, thread_state_flavor_t, KERN_INVALID_ARGUMENT, KERN_SUCCESS,
+};
 use crate::libc::mach::vm_map::vm_allocate;
 use crate::mem::{guest_size_of, GuestUSize, MutPtr};
 use crate::Environment;
Diff in /Users/builder/clone/src/libc/mach/arm/task.rs:68:
         return KERN_INVALID_ARGUMENT;
     };
     if arr.is_null()
-        || !env.mem.is_valid_guest_range(arr.cast_const().cast_void(), size)
+        || !env
+            .mem
+            .is_valid_guest_range(arr.cast_const().cast_void(), size)
     {
         return KERN_INVALID_ARGUMENT;
     }
Diff in /Users/builder/clone/src/libc/mach/arm/thread_act.rs:78:
     };
 
     let state_size = guest_size_of::<arm_thread_state>();
-    if !env.mem.is_valid_guest_range(old_state.cast_const().cast_void(), state_size)
-        || !env.mem.is_valid_guest_range(old_state_count.cast_const().cast_void(), guest_size_of::<mach_msg_type_number_t>())
+    if !env
+        .mem
+        .is_valid_guest_range(old_state.cast_const().cast_void(), state_size)
+        || !env.mem.is_valid_guest_range(
+            old_state_count.cast_const().cast_void(),
+            guest_size_of::<mach_msg_type_number_t>(),
+        )
     {
         return KERN_INVALID_ARGUMENT;
     }
Diff in /Users/builder/clone/src/libc/mach/arm/thread_act.rs:108:
         cpsr: ctx.cpsr,
     };
     if env.mem.try_write(old_state.cast(), state).is_none()
-        || env.mem.try_write(old_state_count, out_size_expected).is_none()
+        || env
+            .mem
+            .try_write(old_state_count, out_size_expected)
+            .is_none()
     {
         return KERN_INVALID_ARGUMENT;
     }
Diff in /Users/builder/clone/src/libc/mach/host.rs:11:
 use crate::libc::mach::arm::vm_types::vm_size_t;
 use crate::libc::mach::core_types::natural_t;
 use crate::libc::mach::port::mach_port_t;
-use crate::libc::mach::thread_info::{kern_return_t, mach_msg_type_number_t, KERN_INVALID_ARGUMENT, KERN_SUCCESS};
+use crate::libc::mach::thread_info::{
+    kern_return_t, mach_msg_type_number_t, KERN_INVALID_ARGUMENT, KERN_SUCCESS,
+};
 use crate::mem::{guest_size_of, MutPtr, SafeRead, SafeWrite, PAGE_SIZE};
 use crate::{export_c_func, Environment};
 
Diff in /Users/builder/clone/src/libc/mach/host.rs:69:
 ) -> kern_return_t {
     if host != MACH_HOST_SELF
         || out_page_size.is_null()
-        || !env.mem.is_valid_guest_range(out_page_size.cast_const().cast_void(), guest_size_of::<vm_size_t>())
+        || !env.mem.is_valid_guest_range(
+            out_page_size.cast_const().cast_void(),
+            guest_size_of::<vm_size_t>(),
+        )
     {
         return KERN_INVALID_ARGUMENT;
     }
Diff in /Users/builder/clone/src/libc/mach/host.rs:118:
     // startup time longer.
     // TODO: approximate size of current memory allocations and return them?
     let statistics = vm_statistics {
-            free_count: FREE_COUNT,
-            active_count: ACTIVE_COUNT,
-            inactive_count: INACTIVE_COUNT,
-            wire_count: WIRE_COUNT,
-            zero_fill_count: 0,
-            reactivations: 0,
-            pageins: 0,
-            pageouts: 0,
-            faults: 0,
-            cow_faults: 0,
-            lookups: 0,
-            hits: 0,
-            purgeable_count: 0,
-            purges: 0,
-            speculative_count: 0,
-        };
-    if env.mem.try_write(host_info_out.cast(), statistics).is_none() {
+        free_count: FREE_COUNT,
+        active_count: ACTIVE_COUNT,
+        inactive_count: INACTIVE_COUNT,
+        wire_count: WIRE_COUNT,
+        zero_fill_count: 0,
+        reactivations: 0,
+        pageins: 0,
+        pageouts: 0,
+        faults: 0,
+        cow_faults: 0,
+        lookups: 0,
+        hits: 0,
+        purgeable_count: 0,
+        purges: 0,
+        speculative_count: 0,
+    };
+    if env
+        .mem
+        .try_write(host_info_out.cast(), statistics)
+        .is_none()
+    {
         return KERN_INVALID_ARGUMENT;
     }
     KERN_SUCCESS
Diff in /Users/builder/clone/src/libc/mach/message.rs:54:
 ) -> mach_msg_return_t {
     let buffer_size = send_size.max(rcv_size);
     if buffer_size != 0
-        && !env.mem.is_valid_guest_range(msg.cast_const().cast_void(), buffer_size)
+        && !env
+            .mem
+            .is_valid_guest_range(msg.cast_const().cast_void(), buffer_size)
     {
         return KERN_INVALID_ARGUMENT;
     }
Diff in /Users/builder/clone/src/libc/mach/semaphore.rs:14:
 use crate::export_c_func;
 use crate::libc::mach::arm::task::task_t;
 use crate::libc::mach::init::MACH_TASK_SELF;
-use crate::libc::mach::thread_info::{
-    kern_return_t, KERN_INVALID_ARGUMENT, KERN_SUCCESS,
-};
+use crate::libc::mach::thread_info::{kern_return_t, KERN_INVALID_ARGUMENT, KERN_SUCCESS};
 use crate::libc::semaphore::{sem_destroy, sem_init, sem_post, sem_t, sem_wait};
 use crate::mem::{guest_size_of, MutPtr};
 
Diff in /Users/builder/clone/src/libc/mach/semaphore.rs:95:
     KERN_SUCCESS
 }
 
-fn semaphore_destroy(
-    env: &mut Environment,
-    task: task_t,
-    semaphore: semaphore_t,
-) -> kern_return_t {
+fn semaphore_destroy(env: &mut Environment, task: task_t, semaphore: semaphore_t) -> kern_return_t {
     if task != MACH_TASK_SELF || !is_open_semaphore(env, semaphore) {
         return KERN_INVALID_ARGUMENT;
     }
Diff in /Users/builder/clone/src/libc/mach/thread_info.rs:113:
                 return KERN_INVALID_ARGUMENT;
             }
             let info = thread_basic_info {
-                    user_time: time_value_t {
-                        seconds: 0,
-                        microseconds: 0,
-                    },
-                    system_time: time_value_t {
-                        seconds: 0,
-                        microseconds: 0,
-                    },
-                    cpu_usage: 0,
-                    policy: POLICY_TIMESHARE, // no idea if this is realistic
-                    run_state: if thread.is_alive() {
-                        match thread.blocked_by {
-                            ThreadBlock::NotBlocked => TH_STATE_RUNNING,
-                            ThreadBlock::Suspended(count, _) => {
-                                if count == 0 {
-                                    return KERN_INVALID_ARGUMENT;
-                                }
-                                TH_STATE_WAITING
-                            }
-                            _ => TH_STATE_WAITING,
-                        }
-                    } else {
-                        TH_STATE_STOPPED
-                    },
-                    flags: 0, // FIXME
-                    suspend_count: match thread.blocked_by {
+                user_time: time_value_t {
+                    seconds: 0,
+                    microseconds: 0,
+                },
+                system_time: time_value_t {
+                    seconds: 0,
+                    microseconds: 0,
+                },
+                cpu_usage: 0,
+                policy: POLICY_TIMESHARE, // no idea if this is realistic
+                run_state: if thread.is_alive() {
+                    match thread.blocked_by {
+                        ThreadBlock::NotBlocked => TH_STATE_RUNNING,
                         ThreadBlock::Suspended(count, _) => {
-                            let Ok(count) = count.try_into() else {
-                                return KERN_INVALID_ARGUMENT;
-                            };
                             if count == 0 {
                                 return KERN_INVALID_ARGUMENT;
                             }
Diff in /Users/builder/clone/src/libc/mach/thread_info.rs:149:
-                            count
+                            TH_STATE_WAITING
                         }
-                        _ => 0,
-                    },
-                    sleep_time: 0,
-                };
+                        _ => TH_STATE_WAITING,
+                    }
+                } else {
+                    TH_STATE_STOPPED
+                },
+                flags: 0, // FIXME
+                suspend_count: match thread.blocked_by {
+                    ThreadBlock::Suspended(count, _) => {
+                        let Ok(count) = count.try_into() else {
+                            return KERN_INVALID_ARGUMENT;
+                        };
+                        if count == 0 {
+                            return KERN_INVALID_ARGUMENT;
+                        }
+                        count
+                    }
+                    _ => 0,
+                },
+                sleep_time: 0,
+            };
             if env.mem.try_write(thread_info_out.cast(), info).is_none()
-                || env.mem.try_write(thread_info_out_count, out_size_expected).is_none()
+                || env
+                    .mem
+                    .try_write(thread_info_out_count, out_size_expected)
+                    .is_none()
             {
                 return KERN_INVALID_ARGUMENT;
             }
Diff in /Users/builder/clone/src/libc/mach/thread_info.rs:171:
                 return KERN_INVALID_ARGUMENT;
             }
             let info = policy_timeshare_info {
-                    max_priority: 0,
-                    base_priority: 0,
-                    cur_priority: 0,
-                    depressed: 0,
-                    depress_priority: 0,
-                };
+                max_priority: 0,
+                base_priority: 0,
+                cur_priority: 0,
+                depressed: 0,
+                depress_priority: 0,
+            };
             if env.mem.try_write(thread_info_out.cast(), info).is_none()
-                || env.mem.try_write(thread_info_out_count, out_size_expected).is_none()
+                || env
+                    .mem
+                    .try_write(thread_info_out_count, out_size_expected)
+                    .is_none()
             {
                 return KERN_INVALID_ARGUMENT;
             }
Diff in /Users/builder/clone/src/libc/mach/thread_info.rs:209:
         || env.threads.get((thread - 1) as usize).is_none()
         || policy_info.is_null()
         || count == 0
-        || !env.mem.is_valid_guest_range(
-            policy_info.cast_const().cast_void(),
-            policy_size,
-        )
+        || !env
+            .mem
+            .is_valid_guest_range(policy_info.cast_const().cast_void(), policy_size)
     {
         return KERN_INVALID_ARGUMENT;
     }
Diff in /Users/builder/clone/src/libc/mach/time.rs:29:
 ) -> kern_return_t {
     if info.is_null()
         || !env.mem.is_valid_guest_range(
-        info.cast_const().cast_void(),
-        guest_size_of::<struct_mach_timebase_info>(),
-    ) {
+            info.cast_const().cast_void(),
+            guest_size_of::<struct_mach_timebase_info>(),
+        )
+    {
         return KERN_INVALID_ARGUMENT;
     }
-    if env.mem.try_write(
-        info,
-        struct_mach_timebase_info {
-            numerator: 1,
-            denominator: 1,
-        },
-    ).is_none() {
+    if env
+        .mem
+        .try_write(
+            info,
+            struct_mach_timebase_info {
+                numerator: 1,
+                denominator: 1,
+            },
+        )
+        .is_none()
+    {
         return KERN_INVALID_ARGUMENT;
     }
     KERN_SUCCESS
Diff in /Users/builder/clone/src/libc/mach/vm_map.rs:43:
         return KERN_INVALID_TASK;
     }
     if address_ptr.is_null()
-        || !env.mem.is_valid_guest_range(address_ptr.cast_const().cast_void(), guest_size_of::<mach_vm_address_t>())
+        || !env.mem.is_valid_guest_range(
+            address_ptr.cast_const().cast_void(),
+            guest_size_of::<mach_vm_address_t>(),
+        )
         || size == 0
         || flags & !VM_FLAGS_ANYWHERE != 0
     {
Diff in /Users/builder/clone/src/libc/mach/vm_map.rs:88:
         return KERN_INVALID_ARGUMENT;
     }
 
-    env.libc_state.mach_vm.allocations.insert(address, mapped_size);
+    env.libc_state
+        .mach_vm
+        .allocations
+        .insert(address, mapped_size);
     if env.mem.try_write(address_ptr, address).is_none() {
         env.libc_state.mach_vm.allocations.remove(&address);
         env.mem.vm_free(allocated, mapped_size);
Diff in /Users/builder/clone/src/libc/mach/vm_map.rs:155:
         .filter_map(|(base, allocation_size)| {
             let allocation_start = u64::from(*base);
             let allocation_end = allocation_start + u64::from(*allocation_size);
-            (allocation_start < end && start < allocation_end)
-                .then_some((*base, *allocation_size))
+            (allocation_start < end && start < allocation_end).then_some((*base, *allocation_size))
         })
         .collect();
 
Diff in /Users/builder/clone/src/libc/mach/vm_map.rs:166:
         env.libc_state.mach_vm.allocations.remove(&base);
 
         if allocation_start < start {
-            env.libc_state.mach_vm.allocations.insert(
-                base,
-                (start - allocation_start) as mach_vm_size_t,
-            );
+            env.libc_state
+                .mach_vm
+                .allocations
+                .insert(base, (start - allocation_start) as mach_vm_size_t);
         }
         if allocation_end > end {
             env.libc_state.mach_vm.allocations.insert(
Diff in /Users/builder/clone/src/libc/netdb.rs:88:
         return EAI_FAIL;
     };
     let ai_flags = hint.ai_flags;
-    if ai_flags != AI_PASSIVE || hint.ai_family != AF_INET
+    if ai_flags != AI_PASSIVE
+        || hint.ai_family != AF_INET
         || (hint.ai_socktype != SOCK_STREAM && hint.ai_socktype != SOCK_DGRAM)
-        || (hint.ai_protocol != IPPROTO_TCP && hint.ai_protocol != IPPROTO_UDP && hint.ai_protocol != 0)
+        || (hint.ai_protocol != IPPROTO_TCP
+            && hint.ai_protocol != IPPROTO_UDP
+            && hint.ai_protocol != 0)
         || hint.ai_addrlen != 0
         || !hint.ai_canonname.is_null()
         || !hint.ai_addr.is_null()
Diff in /Users/builder/clone/src/libc/netdb.rs:119:
     addr_info.ai_addr = tmp_addr;
     addr_info.ai_addrlen = guest_size_of::<sockaddr>();
 
-    let tmp_addr_info: MutPtr<addrinfo> =
-        env.mem.alloc(guest_size_of::<addrinfo>()).cast();
+    let tmp_addr_info: MutPtr<addrinfo> = env.mem.alloc(guest_size_of::<addrinfo>()).cast();
     if tmp_addr_info.is_null() || env.mem.try_write(tmp_addr_info, addr_info).is_none() {
         if !tmp_addr_info.is_null() {
             env.mem.free(tmp_addr_info.cast());
Diff in /Users/builder/clone/src/libc/netdb.rs:183:
     if env.mem.try_write(aliases, Ptr::null()).is_none()
         || env.mem.try_write(addr_list, addr).is_none()
         || env.mem.try_write(addr_list + 1, Ptr::null()).is_none()
-        || env.mem.copy_to_guest(addr.cast_void(), &ip.octets()).is_none()
+        || env
+            .mem
+            .copy_to_guest(addr.cast_void(), &ip.octets())
+            .is_none()
         || env.mem.fill_guest(h_name.cast(), 16, 0).is_none()
-        || env.mem.copy_to_guest(h_name.cast_void(), name_str.as_bytes()).is_none()
+        || env
+            .mem
+            .copy_to_guest(h_name.cast_void(), name_str.as_bytes())
+            .is_none()
     {
         return Ptr::null();
     }
Diff in /Users/builder/clone/src/libc/posix_io.rs:13:
 use crate::dyld::{export_c_func, FunctionExports};
 use crate::fs::{FsError, GuestFile, GuestOpenOptions, GuestPath};
 use crate::libc::errno::{
-    set_errno, EACCES, EAGAIN, EBADF, EEXIST, EFAULT, EINTR, EINVAL, EIO, EISDIR, ENOENT, ENOTDIR,
-    ENOMEM, EOVERFLOW, EPIPE, ESPIPE,
+    set_errno, EACCES, EAGAIN, EBADF, EEXIST, EFAULT, EINTR, EINVAL, EIO, EISDIR, ENOENT, ENOMEM,
+    ENOTDIR, EOVERFLOW, EPIPE, ESPIPE,
 };
 use crate::libc::sys::socket::close_socket;
 use crate::libc::unistd::pid_t;
Diff in /Users/builder/clone/src/libc/posix_io.rs:158:
 pub fn open_direct(env: &mut Environment, path: ConstPtr<u8>, flags: i32) -> FileDescriptor {
     // Reject unsupported flags rather than letting guest input panic the host.
     if flags
-        & !(O_ACCMODE
-            | O_NONBLOCK
-            | O_APPEND
-            | O_SHLOCK
-            | O_NOFOLLOW
-            | O_CREAT
-            | O_TRUNC
-            | O_EXCL)
+        & !(O_ACCMODE | O_NONBLOCK | O_APPEND | O_SHLOCK | O_NOFOLLOW | O_CREAT | O_TRUNC | O_EXCL)
         != 0
     {
         set_errno(env, EINVAL);
Diff in /Users/builder/clone/src/libc/posix_io.rs:214:
 
     let Some(path_string) = env.mem.try_cstr_at_utf8_owned(path) else {
         set_errno(env, EFAULT);
-        log!("open() error, invalid or non-UTF-8 guest path at {:?}", path);
+        log!(
+            "open() error, invalid or non-UTF-8 guest path at {:?}",
+            path
+        );
         return -1;
     };
     // TODO: symlinks don't exist in the FS yet, so we can't "not follow" them.
Diff in /Users/builder/clone/src/libc/posix_io.rs:275:
     // TODO: handle errno properly
     set_errno(env, 0);
 
-    if size != 0
-        && !env.mem.is_valid_guest_range(buffer.cast(), size)
-    {
+    if size != 0 && !env.mem.is_valid_guest_range(buffer.cast(), size) {
         set_errno(env, EFAULT);
         return -1;
     }
Diff in /Users/builder/clone/src/libc/posix_io.rs:302:
     };
     match file.file.read(&mut buffer_copy) {
         Ok(bytes_read) => {
-            if env.mem.copy_to_guest(buffer.cast(), &buffer_copy[..bytes_read]).is_none() {
+            if env
+                .mem
+                .copy_to_guest(buffer.cast(), &buffer_copy[..bytes_read])
+                .is_none()
+            {
                 set_errno(env, EFAULT);
                 return -1;
             }
Diff in /Users/builder/clone/src/libc/posix_io.rs:390:
     let bytes_read = read(env, fd, buffer, size);
 
     if lseek(env, fd, original_position, SEEK_SET) == -1 {
-        log!("pread({}, ...) could not restore the original file position", fd);
+        log!(
+            "pread({}, ...) could not restore the original file position",
+            fd
+        );
         return -1;
     }
 
Diff in /Users/builder/clone/src/libc/posix_io.rs:466:
         set_errno(env, ENOMEM);
         return -1;
     };
-    if env.mem.copy_from_guest(buffer.cast(), &mut buffer_copy).is_none() {
+    if env
+        .mem
+        .copy_from_guest(buffer.cast(), &mut buffer_copy)
+        .is_none()
+    {
         set_errno(env, EFAULT);
         return -1;
     }
Diff in /Users/builder/clone/src/libc/posix_io.rs:498:
             }
         }
         Err(e) => {
-            set_errno(env, match e.kind() {
-                std::io::ErrorKind::Interrupted => EINTR,
-                std::io::ErrorKind::BrokenPipe => EPIPE,
-                std::io::ErrorKind::PermissionDenied => EACCES,
-                _ => EIO,
-            });
+            set_errno(
+                env,
+                match e.kind() {
+                    std::io::ErrorKind::Interrupted => EINTR,
+                    std::io::ErrorKind::BrokenPipe => EPIPE,
+                    std::io::ErrorKind::PermissionDenied => EACCES,
+                    _ => EIO,
+                },
+            );
             log!(
                 "Warning: write({:?}, {:?}, {:#x}) encountered error {:?}, returning -1",
                 fd,
Diff in /Users/builder/clone/src/libc/posix_io.rs:542:
     let bytes_written = write(env, fd, buffer, size);
 
     if lseek(env, fd, original_position, SEEK_SET) == -1 {
-        log!("pwrite({}, ...) could not restore the original file position", fd);
+        log!(
+            "pwrite({}, ...) could not restore the original file position",
+            fd
+        );
         return -1;
     }
 
Diff in /Users/builder/clone/src/libc/posix_io.rs:577:
         SEEK_CUR => match file.file.stream_position() {
             Ok(pos) => pos,
             Err(seek_error) => {
-                set_errno(env, match seek_error.kind() {
-                    std::io::ErrorKind::IsADirectory => EISDIR,
-                    std::io::ErrorKind::InvalidInput => EINVAL,
-                    std::io::ErrorKind::Interrupted => EINTR,
-                    _ => EIO,
-                });
+                set_errno(
+                    env,
+                    match seek_error.kind() {
+                        std::io::ErrorKind::IsADirectory => EISDIR,
+                        std::io::ErrorKind::InvalidInput => EINVAL,
+                        std::io::ErrorKind::Interrupted => EINTR,
+                        _ => EIO,
+                    },
+                );
                 return -1;
             }
         },
Diff in /Users/builder/clone/src/libc/posix_io.rs:589:
         SEEK_END => match file.file.stream_len() {
             Ok(len) => len,
             Err(seek_error) => {
-                set_errno(env, match seek_error.kind() {
-                    std::io::ErrorKind::IsADirectory => EISDIR,
-                    std::io::ErrorKind::InvalidInput => EINVAL,
-                    std::io::ErrorKind::Interrupted => EINTR,
-                    _ => EIO,
-                });
+                set_errno(
+                    env,
+                    match seek_error.kind() {
+                        std::io::ErrorKind::IsADirectory => EISDIR,
+                        std::io::ErrorKind::InvalidInput => EINVAL,
+                        std::io::ErrorKind::Interrupted => EINTR,
+                        _ => EIO,
+                    },
+                );
                 return -1;
             }
         },
Diff in /Users/builder/clone/src/libc/posix_io.rs:1062:
         GuestFile::File(host_file) => match host_file.set_len(len as u64) {
             Ok(()) => 0,
             Err(error) => {
-                set_errno(env, match error.kind() {
-                    std::io::ErrorKind::PermissionDenied => EACCES,
-                    std::io::ErrorKind::Interrupted => EINTR,
-                    _ => EIO,
-                });
+                set_errno(
+                    env,
+                    match error.kind() {
+                        std::io::ErrorKind::PermissionDenied => EACCES,
+                        std::io::ErrorKind::Interrupted => EINTR,
+                        _ => EIO,
+                    },
+                );
                 -1
             }
         },
Diff in /Users/builder/clone/src/libc/posix_io.rs:1188:
         set_errno(env, ENOMEM);
         return -1;
     }
-    if env.mem.try_write(fds, read_fd).is_none()
-        || env.mem.try_write(fds + 1, write_fd).is_none()
-    {
+    if env.mem.try_write(fds, read_fd).is_none() || env.mem.try_write(fds + 1, write_fd).is_none() {
         close(env, read_fd);
         close(env, write_fd);
         set_errno(env, EFAULT);
Diff in /Users/builder/clone/src/libc/posix_io.rs:1226:
         };
         match result {
             (_, Ok(count)) => {
-                if env.mem.copy_to_guest(buffer.cast(), &buffer_copy[..count]).is_none() {
+                if env
+                    .mem
+                    .copy_to_guest(buffer.cast(), &buffer_copy[..count])
+                    .is_none()
+                {
                     set_errno(env, EFAULT);
                     return -1;
                 }
Diff in /Users/builder/clone/src/libc/posix_io.rs:1242:
                 set_errno(env, EAGAIN);
                 return -1;
             }
-            (false, Err(e)) if e.kind() == ErrorKind::WouldBlock => env.sleep(Duration::from_millis(1)),
+            (false, Err(e)) if e.kind() == ErrorKind::WouldBlock => {
+                env.sleep(Duration::from_millis(1))
+            }
             (_, Err(error)) => {
                 log!("read() from pipe {fd} failed: {error}");
                 set_errno(env, EIO);
Diff in /Users/builder/clone/src/libc/posix_io.rs:1264:
         set_errno(env, ENOMEM);
         return -1;
     };
-    if env.mem.copy_from_guest(buffer.cast(), &mut input_copy).is_none() {
+    if env
+        .mem
+        .copy_from_guest(buffer.cast(), &mut input_copy)
+        .is_none()
+    {
         set_errno(env, EFAULT);
         return -1;
     }
Diff in /Users/builder/clone/src/libc/posix_io.rs:1375:
             let Some(file) = env.libc_state.posix_io.file_for_fd(fd) else {
                 return Err(EBADF);
             };
-            let file_position = file.file.stream_position().map_err(|error| match error.kind() {
-                std::io::ErrorKind::Interrupted => EINTR,
-                _ => EIO,
-            })?;
+            let file_position =
+                file.file
+                    .stream_position()
+                    .map_err(|error| match error.kind() {
+                        std::io::ErrorKind::Interrupted => EINTR,
+                        _ => EIO,
+                    })?;
             let file_position = i64::try_from(file_position).map_err(|_| EOVERFLOW)?;
             file_position.checked_add(lock.start).ok_or(EOVERFLOW)?
         }
Diff in /Users/builder/clone/src/libc/pthread/cond.rs:78:
 }
 
 fn pthread_condattr_init(env: &mut Environment, attr: MutPtr<pthread_condattr_t>) -> i32 {
-    if env.mem.try_write(
-        attr,
-        pthread_condattr_t {
-            signature: MAGIC_CONDATTR,
-            pshared: PTHREAD_PROCESS_PRIVATE,
-        },
-    ).is_none() {
+    if env
+        .mem
+        .try_write(
+            attr,
+            pthread_condattr_t {
+                signature: MAGIC_CONDATTR,
+                pshared: PTHREAD_PROCESS_PRIVATE,
+            },
+        )
+        .is_none()
+    {
         return EINVAL;
     }
     0
Diff in /Users/builder/clone/src/libc/pthread/cond.rs:151:
             return EINVAL;
         };
         if value.signature != MAGIC_CONDATTR
-            || (value.pshared != PTHREAD_PROCESS_PRIVATE
-                && value.pshared != PTHREAD_PROCESS_SHARED)
+            || (value.pshared != PTHREAD_PROCESS_PRIVATE && value.pshared != PTHREAD_PROCESS_SHARED)
         {
             return EINVAL;
         }
Diff in /Users/builder/clone/src/libc/pthread/cond.rs:382:
     #[test]
     fn timespec_deadline_rejects_invalid_values_without_panicking() {
         assert_eq!(
-            timespec_to_duration(timespec { tv_sec: 12, tv_nsec: 345_000_000 }),
+            timespec_to_duration(timespec {
+                tv_sec: 12,
+                tv_nsec: 345_000_000
+            }),
             Some(Duration::from_millis(12_345))
         );
-        assert_eq!(timespec_to_duration(timespec { tv_sec: -1, tv_nsec: 0 }), None);
-        assert_eq!(timespec_to_duration(timespec { tv_sec: 0, tv_nsec: -1 }), None);
-        assert_eq!(timespec_to_duration(timespec { tv_sec: 0, tv_nsec: 1_000_000_000 }), None);
+        assert_eq!(
+            timespec_to_duration(timespec {
+                tv_sec: -1,
+                tv_nsec: 0
+            }),
+            None
+        );
+        assert_eq!(
+            timespec_to_duration(timespec {
+                tv_sec: 0,
+                tv_nsec: -1
+            }),
+            None
+        );
+        assert_eq!(
+            timespec_to_duration(timespec {
+                tv_sec: 0,
+                tv_nsec: 1_000_000_000
+            }),
+            None
+        );
     }
 
     #[test]
Diff in /Users/builder/clone/src/libc/pthread/mutex.rs:217:
     };
     let mutex_data = env.mem.read(mutex);
     let mutex_id = mutex_data.mutex_id;
-    log!("pthread_mutex_lock: address={:?}, id={}, thread={}", mutex, mutex_id, env.current_thread);
+    log!(
+        "pthread_mutex_lock: address={:?}, id={}, thread={}",
+        mutex,
+        mutex_id,
+        env.current_thread
+    );
     log_dbg!("About to lock mutex #{} ({:#x})", mutex_id, mutex.to_bits());
     env.lock_mutex(mutex_id).err().unwrap_or(0)
 }
Diff in /Users/builder/clone/src/libc/pthread/thread.rs:8:
 use crate::abi::GuestFunction;
 use crate::dyld::{export_c_func, FunctionExports};
 use crate::libc::errno::{EAGAIN, EDEADLK, EINVAL, ESRCH};
-use crate::mem::{self, ConstPtr, GuestUSize, MutPtr, MutVoidPtr, Ptr, SafeRead, SafeWrite, PAGE_SIZE};
+use crate::mem::{
+    self, ConstPtr, GuestUSize, MutPtr, MutVoidPtr, Ptr, SafeRead, SafeWrite, PAGE_SIZE,
+};
 use crate::{Environment, ThreadId};
 use std::collections::HashMap;
 
Diff in /Users/builder/clone/src/libc/pthread/thread.rs:104:
 const PTHREAD_STACK_MIN: GuestUSize = 2 * PAGE_SIZE;
 
 pub fn pthread_attr_init(env: &mut Environment, attr: MutPtr<pthread_attr_t>) -> i32 {
-    if env.mem.try_write(attr, DEFAULT_ATTR).is_none() { return EINVAL; }
+    if env.mem.try_write(attr, DEFAULT_ATTR).is_none() {
+        return EINVAL;
+    }
     0 // success
 }
 fn pthread_attr_getdetachstate(
Diff in /Users/builder/clone/src/libc/pthread/thread.rs:113:
     detachstate_ptr: MutPtr<DetachState>,
 ) -> i32 {
     check_magic!(env, attr, MAGIC_ATTR);
-    let Some(attr_value) = env.mem.try_read(attr) else { return EINVAL; };
+    let Some(attr_value) = env.mem.try_read(attr) else {
+        return EINVAL;
+    };
     let detachstate = attr_value.detachstate;
-    if detachstate != PTHREAD_CREATE_JOINABLE && detachstate != PTHREAD_CREATE_DETACHED { return EINVAL; }
-    if env.mem.try_write(detachstate_ptr, detachstate).is_none() { return EINVAL; }
+    if detachstate != PTHREAD_CREATE_JOINABLE && detachstate != PTHREAD_CREATE_DETACHED {
+        return EINVAL;
+    }
+    if env.mem.try_write(detachstate_ptr, detachstate).is_none() {
+        return EINVAL;
+    }
     0 // success
 }
 pub fn pthread_attr_setdetachstate(
Diff in /Users/builder/clone/src/libc/pthread/thread.rs:128:
     if detachstate != PTHREAD_CREATE_JOINABLE && detachstate != PTHREAD_CREATE_DETACHED {
         return EINVAL;
     }
-    let Some(mut attr_copy) = env.mem.try_read(attr) else { return EINVAL; };
+    let Some(mut attr_copy) = env.mem.try_read(attr) else {
+        return EINVAL;
+    };
     attr_copy.detachstate = detachstate;
-    if env.mem.try_write(attr, attr_copy).is_none() { return EINVAL; }
+    if env.mem.try_write(attr, attr_copy).is_none() {
+        return EINVAL;
+    }
     0 // success
 }
 fn pthread_attr_getstacksize(
Diff in /Users/builder/clone/src/libc/pthread/thread.rs:142:
         return EINVAL;
     }
     check_magic!(env, attr, MAGIC_ATTR);
-    let Some(attr_value) = env.mem.try_read(attr) else { return EINVAL; };
+    let Some(attr_value) = env.mem.try_read(attr) else {
+        return EINVAL;
+    };
     let size = attr_value.stacksize;
-    if env.mem.try_write(stacksize, size).is_none() { return EINVAL; }
+    if env.mem.try_write(stacksize, size).is_none() {
+        return EINVAL;
+    }
     0 // success
 }
 pub fn pthread_attr_setstacksize(
Diff in /Users/builder/clone/src/libc/pthread/thread.rs:156:
         return EINVAL;
     }
     check_magic!(env, attr, MAGIC_ATTR);
-    let Some(mut attr_copy) = env.mem.try_read(attr) else { return EINVAL; };
+    let Some(mut attr_copy) = env.mem.try_read(attr) else {
+        return EINVAL;
+    };
     attr_copy.stacksize = stacksize;
-    if env.mem.try_write(attr, attr_copy).is_none() { return EINVAL; }
+    if env.mem.try_write(attr, attr_copy).is_none() {
+        return EINVAL;
+    }
     0 // success
 }
 fn pthread_attr_setinheritsched(
Diff in /Users/builder/clone/src/libc/pthread/thread.rs:170:
     if inheritsched != PTHREAD_INHERIT_SCHED && inheritsched != PTHREAD_EXPLICIT_SCHED {
         return EINVAL;
     }
-    let Some(mut attr_copy) = env.mem.try_read(attr) else { return EINVAL; };
+    let Some(mut attr_copy) = env.mem.try_read(attr) else {
+        return EINVAL;
+    };
     attr_copy._unused[0] = inheritsched as u32;
-    if env.mem.try_write(attr, attr_copy).is_none() { return EINVAL; }
+    if env.mem.try_write(attr, attr_copy).is_none() {
+        return EINVAL;
+    }
     0 // success
 }
 fn pthread_attr_getinheritsched(
Diff in /Users/builder/clone/src/libc/pthread/thread.rs:181:
     inheritsched_ptr: MutPtr<i32>,
 ) -> i32 {
     check_magic!(env, attr, MAGIC_ATTR);
-    let Some(attr_value) = env.mem.try_read(attr) else { return EINVAL; };
+    let Some(attr_value) = env.mem.try_read(attr) else {
+        return EINVAL;
+    };
     let inheritsched = attr_value._unused[0] as i32;
     if inheritsched != PTHREAD_INHERIT_SCHED && inheritsched != PTHREAD_EXPLICIT_SCHED {
         return EINVAL;
Diff in /Users/builder/clone/src/libc/pthread/thread.rs:188:
     }
-    if env.mem.try_write(inheritsched_ptr, inheritsched).is_none() { return EINVAL; }
+    if env.mem.try_write(inheritsched_ptr, inheritsched).is_none() {
+        return EINVAL;
+    }
     0
 }
 
Diff in /Users/builder/clone/src/libc/pthread/thread.rs:196:
     policy_ptr: MutPtr<i32>,
 ) -> i32 {
     check_magic!(env, attr, MAGIC_ATTR);
-    let Some(attr_value) = env.mem.try_read(attr) else { return EINVAL; };
+    let Some(attr_value) = env.mem.try_read(attr) else {
+        return EINVAL;
+    };
     let policy = attr_value.policy;
-    if env.mem.try_write(policy_ptr, policy).is_none() { return EINVAL; }
+    if env.mem.try_write(policy_ptr, policy).is_none() {
+        return EINVAL;
+    }
     0 // success
 }
 fn pthread_attr_setschedpolicy(
Diff in /Users/builder/clone/src/libc/pthread/thread.rs:210:
     if policy != SCHED_OTHER && policy != SCHED_RR && policy != SCHED_FIFO {
         return EINVAL;
     }
-    let Some(mut attr_copy) = env.mem.try_read(attr) else { return EINVAL; };
+    let Some(mut attr_copy) = env.mem.try_read(attr) else {
+        return EINVAL;
+    };
     attr_copy.policy = policy;
-    if env.mem.try_write(attr, attr_copy).is_none() { return EINVAL; }
+    if env.mem.try_write(attr, attr_copy).is_none() {
+        return EINVAL;
+    }
     0 // success
 }
 fn pthread_attr_getschedparam(
Diff in /Users/builder/clone/src/libc/pthread/thread.rs:221:
     param_ptr: MutPtr<sched_param>,
 ) -> i32 {
     check_magic!(env, attr, MAGIC_ATTR);
-    let Some(attr_value) = env.mem.try_read(attr) else { return EINVAL; };
+    let Some(attr_value) = env.mem.try_read(attr) else {
+        return EINVAL;
+    };
     let param = attr_value.schedparam;
-    if env.mem.try_write(param_ptr, param).is_none() { return EINVAL; }
+    if env.mem.try_write(param_ptr, param).is_none() {
+        return EINVAL;
+    }
     0 // success
 }
 fn pthread_attr_setschedparam(
Diff in /Users/builder/clone/src/libc/pthread/thread.rs:232:
     param: ConstPtr<sched_param>,
 ) -> i32 {
     check_magic!(env, attr, MAGIC_ATTR);
-    let Some(sched_param) = env.mem.try_read(param) else { return EINVAL; };
-    let Some(mut attr_copy) = env.mem.try_read(attr) else { return EINVAL; };
+    let Some(sched_param) = env.mem.try_read(param) else {
+        return EINVAL;
+    };
+    let Some(mut attr_copy) = env.mem.try_read(attr) else {
+        return EINVAL;
+    };
     attr_copy.schedparam = sched_param;
-    if env.mem.try_write(attr, attr_copy).is_none() { return EINVAL; }
+    if env.mem.try_write(attr, attr_copy).is_none() {
+        return EINVAL;
+    }
     0 // success
 }
 fn pthread_attr_destroy(env: &mut Environment, attr: MutPtr<pthread_attr_t>) -> i32 {
Diff in /Users/builder/clone/src/libc/pthread/thread.rs:242:
     check_magic!(env, attr, MAGIC_ATTR);
-    if env.mem.try_write(
-        attr,
-        pthread_attr_t {
-            magic: 0,
-            detachstate: 0,
-            stacksize: 0,
-            policy: 0,
-            schedparam: Default::default(),
-            _unused: Default::default(),
-        },
-    ).is_none() {
+    if env
+        .mem
+        .try_write(
+            attr,
+            pthread_attr_t {
+                magic: 0,
+                detachstate: 0,
+                stacksize: 0,
+                policy: 0,
+                schedparam: Default::default(),
+                _unused: Default::default(),
+            },
+        )
+        .is_none()
+    {
         return EINVAL;
     }
     0 // success
Diff in /Users/builder/clone/src/libc/pthread/thread.rs:263:
     start_routine: GuestFunction, // (*void)(void *)
     user_data: MutVoidPtr,
 ) -> i32 {
-    if thread.is_null() || !env.mem.is_valid_guest_range(thread.cast_const().cast_void(), mem::guest_size_of::<pthread_t>()) {
+    if thread.is_null()
+        || !env.mem.is_valid_guest_range(
+            thread.cast_const().cast_void(),
+            mem::guest_size_of::<pthread_t>(),
+        )
+    {
         return EINVAL;
     }
     let attr = if !attr.is_null() {
Diff in /Users/builder/clone/src/libc/pthread/thread.rs:270:
         check_magic!(env, attr, MAGIC_ATTR);
-        let Some(attr_value) = env.mem.try_read(attr) else { return EINVAL; };
+        let Some(attr_value) = env.mem.try_read(attr) else {
+            return EINVAL;
+        };
         attr_value
     } else {
         DEFAULT_ATTR
Diff in /Users/builder/clone/src/libc/pthread/thread.rs:338:
             cleanup_stack: 0,
             _opaque: [0; 4088],
         });
-        assert!(!opaque.is_null(), "failed to allocate the main pthread object");
+        assert!(
+            !opaque.is_null(),
+            "failed to allocate the main pthread object"
+        );
 
         assert!(!State::get(env).threads.contains_key(&opaque));
         State::get(env).threads.insert(
Diff in /Users/builder/clone/src/libc/pthread/thread.rs:380:
     let current_thread = env.current_thread;
     let curr_pthread_t = pthread_self(env);
     // The joinee is the thread that is being waited on.
-    let Some(joinee_thread) = State::get(env).threads.get(&thread).map(|host| host.thread_id) else {
+    let Some(joinee_thread) = State::get(env)
+        .threads
+        .get(&thread)
+        .map(|host| host.thread_id)
+    else {
         return ESRCH;
     };
 
Diff in /Users/builder/clone/src/libc/pthread/thread.rs:539:
     let schedparam = host_object.attr.schedparam;
 
     if !policy_ptr.is_null() {
-        if env.mem.try_write(policy_ptr, policy).is_none() { return EINVAL; }
+        if env.mem.try_write(policy_ptr, policy).is_none() {
+            return EINVAL;
+        }
     }
     if !param_ptr.is_null() {
-        if env.mem.try_write(param_ptr, schedparam).is_none() { return EINVAL; }
+        if env.mem.try_write(param_ptr, schedparam).is_none() {
+            return EINVAL;
+        }
     }
     0
 }
Diff in /Users/builder/clone/src/libc/pthread/thread.rs:553:
     policy: i32,
     param_ptr: ConstPtr<sched_param>,
 ) -> i32 {
-    let Some(param) = env.mem.try_read(param_ptr) else { return EINVAL; };
+    let Some(param) = env.mem.try_read(param_ptr) else {
+        return EINVAL;
+    };
     let Some(host_object) = State::get(env).threads.get_mut(&thread) else {
         return ESRCH;
     };
Diff in /Users/builder/clone/src/libc/semaphore.rs:90:
 
     let sem_name = env.mem.cstr_at_utf8_owned(name).unwrap();
     let sem_name_str = sem_name.clone();
-    let host_sem_rc =
-        if let Some(existing_host_sem_rc) = State::get(env).named_semaphores.get(sem_name.as_str()) {
-            if (oflag & O_EXCL) == 0 {
-                // TODO: set errno
-                return SEM_FAILED;
-            }
-            let existing_host_sem = (*existing_host_sem_rc).borrow();
-            if let Some(existing_sem) = existing_host_sem.guest_sem {
-                return existing_sem;
-            }
-            existing_host_sem_rc.clone()
-        } else {
-            if (oflag & O_CREAT) == 0 {
-                // TODO: set errno
-                return SEM_FAILED;
-            }
-            let host_sem_rc = Rc::new(RefCell::new(SemaphoreHostObject {
-                value: value as i32,
-                waiting: HashSet::new(),
-                guest_sem: None,
-                named: true,
-            }));
-            State::get_mut(env)
-                .named_semaphores
-                .insert(sem_name_str, Rc::clone(&host_sem_rc));
-            host_sem_rc
-        };
+    let host_sem_rc = if let Some(existing_host_sem_rc) =
+        State::get(env).named_semaphores.get(sem_name.as_str())
+    {
+        if (oflag & O_EXCL) == 0 {
+            // TODO: set errno
+            return SEM_FAILED;
+        }
+        let existing_host_sem = (*existing_host_sem_rc).borrow();
+        if let Some(existing_sem) = existing_host_sem.guest_sem {
+            return existing_sem;
+        }
+        existing_host_sem_rc.clone()
+    } else {
+        if (oflag & O_CREAT) == 0 {
+            // TODO: set errno
+            return SEM_FAILED;
+        }
+        let host_sem_rc = Rc::new(RefCell::new(SemaphoreHostObject {
+            value: value as i32,
+            waiting: HashSet::new(),
+            guest_sem: None,
+            named: true,
+        }));
+        State::get_mut(env)
+            .named_semaphores
+            .insert(sem_name_str, Rc::clone(&host_sem_rc));
+        host_sem_rc
+    };
 
     let sem = env.mem.alloc_and_write(0);
     (*host_sem_rc).borrow_mut().guest_sem = Some(sem);
Diff in /Users/builder/clone/src/libc/semaphore.rs:174:
     set_errno(env, 0);
 
     let sem_name = env.mem.cstr_at_utf8_owned(name).unwrap();
-    env.libc_state.semaphore.named_semaphores.remove(sem_name.as_str());
+    env.libc_state
+        .semaphore
+        .named_semaphores
+        .remove(sem_name.as_str());
     0 // success
 }
 
Diff in /Users/builder/clone/src/libc/stdio/printf.rs:237:
                         if let Some(precision) = precision {
                             let str_len = strlen(env, c_string);
                             let mut bytes = vec![0; str_len.min(precision as _) as usize];
-                            if env.mem.copy_from_guest(c_string.cast(), &mut bytes).is_none() {
+                            if env
+                                .mem
+                                .copy_from_guest(c_string.cast(), &mut bytes)
+                                .is_none()
+                            {
                                 set_errno(env, EFAULT);
                                 return res;
                             }
Diff in /Users/builder/clone/src/libc/stdio/printf.rs:567:
     arg: VaList,
 ) -> i32 {
     if ret.is_null()
-        || !env.mem.is_valid_guest_range(
-            ret.cast_const().cast_void(),
-            guest_size_of::<MutPtr<u8>>(),
-        )
+        || !env
+            .mem
+            .is_valid_guest_range(ret.cast_const().cast_void(), guest_size_of::<MutPtr<u8>>())
     {
         set_errno(env, EFAULT);
         return -1;
Diff in /Users/builder/clone/src/libc/stdio/printf.rs:582:
         env.mem.cstr_at_utf8_owned(format)
     );
 
-    let res = printf_inner::<false, _>(env, |mem, idx| mem.try_read(format + idx).unwrap_or(0), arg);
+    let res =
+        printf_inner::<false, _>(env, |mem, idx| mem.try_read(format + idx).unwrap_or(0), arg);
     let count: GuestUSize = (res.len() + 1).try_into().unwrap();
 
     let Some(byte_count) = count.checked_mul(guest_size_of::<u8>()) else {
Diff in /Users/builder/clone/src/libc/stdio/printf.rs:596:
     }
 
     let output: Vec<u8> = res.iter().copied().chain(b"\0".iter().copied()).collect();
-    if !env.mem.is_valid_guest_range(dest.cast(), output.len() as GuestUSize)
+    if !env
+        .mem
+        .is_valid_guest_range(dest.cast(), output.len() as GuestUSize)
         || env.mem.copy_to_guest(dest.cast(), &output).is_none()
         || env.mem.try_write(ret, dest).is_none()
     {
Diff in /Users/builder/clone/src/libc/stdio/printf.rs:618:
         env.mem.cstr_at_utf8_owned(format)
     );
 
-    let res = printf_inner::<false, _>(env, |mem, idx| mem.try_read(format + idx).unwrap_or(0), arg);
+    let res =
+        printf_inner::<false, _>(env, |mem, idx| mem.try_read(format + idx).unwrap_or(0), arg);
     // TODO: I/O error handling
     let _ = std::io::stdout().write_all(&res);
     res.len().try_into().unwrap()
Diff in /Users/builder/clone/src/libc/stdio/printf.rs:641:
         env.mem.cstr_at_utf8_owned(format)
     );
 
-    let res = printf_inner::<false, _>(env, |mem, idx| mem.try_read(format + idx).unwrap_or(0), arg);
+    let res =
+        printf_inner::<false, _>(env, |mem, idx| mem.try_read(format + idx).unwrap_or(0), arg);
     if n == 0 {
         return res.len().try_into().unwrap();
     }
Diff in /Users/builder/clone/src/libc/stdio/printf.rs:651:
         &res[..]
     };
 
-    let output: Vec<u8> = middle.iter().copied().chain(b"\0".iter().copied()).collect();
-    if !env.mem.is_valid_guest_range(dest.cast(), output.len() as GuestUSize)
+    let output: Vec<u8> = middle
+        .iter()
+        .copied()
+        .chain(b"\0".iter().copied())
+        .collect();
+    if !env
+        .mem
+        .is_valid_guest_range(dest.cast(), output.len() as GuestUSize)
         || env.mem.copy_to_guest(dest.cast(), &output).is_none()
     {
         set_errno(env, EFAULT);
Diff in /Users/builder/clone/src/libc/stdio/printf.rs:673:
         env.mem.cstr_at_utf8_owned(format)
     );
 
-    let res = printf_inner::<false, _>(env, |mem, idx| mem.try_read(format + idx).unwrap_or(0), arg);
+    let res =
+        printf_inner::<false, _>(env, |mem, idx| mem.try_read(format + idx).unwrap_or(0), arg);
 
     let output: Vec<u8> = res.iter().copied().chain(b"\0".iter().copied()).collect();
-    if !env.mem.is_valid_guest_range(dest.cast(), output.len() as GuestUSize)
+    if !env
+        .mem
+        .is_valid_guest_range(dest.cast(), output.len() as GuestUSize)
         || env.mem.copy_to_guest(dest.cast(), &output).is_none()
     {
         set_errno(env, EFAULT);
Diff in /Users/builder/clone/src/libc/stdio/printf.rs:714:
         env.mem.cstr_at_utf8_owned(format)
     );
 
-    let res = printf_inner::<false, _>(env, |mem, idx| mem.try_read(format + idx).unwrap_or(0), args.start());
+    let res = printf_inner::<false, _>(
+        env,
+        |mem, idx| mem.try_read(format + idx).unwrap_or(0),
+        args.start(),
+    );
 
     let output: Vec<u8> = res.iter().copied().chain(b"\0".iter().copied()).collect();
-    if !env.mem.is_valid_guest_range(dest.cast(), output.len() as GuestUSize)
+    if !env
+        .mem
+        .is_valid_guest_range(dest.cast(), output.len() as GuestUSize)
         || env.mem.copy_to_guest(dest.cast(), &output).is_none()
     {
         set_errno(env, EFAULT);
Diff in /Users/builder/clone/src/libc/stdio/printf.rs:780:
     );
 
     let to_write = n.min(res.len() as GuestUSize);
-    let write_count = if to_write >= n { to_write } else { to_write + 1 };
+    let write_count = if to_write >= n {
+        to_write
+    } else {
+        to_write + 1
+    };
     let Some(write_size) = write_count.checked_mul(guest_size_of::<wchar_t>()) else {
         set_errno(env, EFAULT);
         return -1;
Diff in /Users/builder/clone/src/libc/stdio/printf.rs:787:
     };
     if write_size != 0
-        && !env.mem.is_valid_guest_range(ws.cast_const().cast_void(), write_size)
+        && !env
+            .mem
+            .is_valid_guest_range(ws.cast_const().cast_void(), write_size)
     {
         set_errno(env, EFAULT);
         return -1;
Diff in /Users/builder/clone/src/libc/stdio/printf.rs:793:
     }
     for i in 0..to_write {
-        if env.mem.try_write(ws + i, res[i as usize] as wchar_t).is_none() {
+        if env
+            .mem
+            .try_write(ws + i, res[i as usize] as wchar_t)
+            .is_none()
+        {
             set_errno(env, EFAULT);
             return -1;
         }
Diff in /Users/builder/clone/src/libc/stdio/printf.rs:801:
         // TODO: set errno
         return -1;
     }
-    if env.mem.try_write(ws + to_write, wchar_t::default()).is_none() {
+    if env
+        .mem
+        .try_write(ws + to_write, wchar_t::default())
+        .is_none()
+    {
         set_errno(env, EFAULT);
         return -1;
     }
Diff in /Users/builder/clone/src/libc/stdio/printf.rs:818:
         env.mem.cstr_at_utf8_owned(format)
     );
 
-    let res = printf_inner::<false, _>(env, |mem, idx| mem.try_read(format + idx).unwrap_or(0), args.start());
+    let res = printf_inner::<false, _>(
+        env,
+        |mem, idx| mem.try_read(format + idx).unwrap_or(0),
+        args.start(),
+    );
     // TODO: I/O error handling
     let _ = std::io::stdout().write_all(&res);
     res.len().try_into().unwrap()
Diff in /Users/builder/clone/src/libc/stdio/printf.rs:1007:
                         match length_modifier {
                             Some("hh") => {
                                 let c_char_ptr: ConstPtr<i8> = args.next(env);
-                                if env.mem.try_write(c_char_ptr.cast_mut(), val as i8).is_none() { set_errno(env, EFAULT); return -1; }
+                                if env
+                                    .mem
+                                    .try_write(c_char_ptr.cast_mut(), val as i8)
+                                    .is_none()
+                                {
+                                    set_errno(env, EFAULT);
+                                    return -1;
+                                }
                             }
                             Some("h") => {
                                 let c_short_ptr: ConstPtr<i16> = args.next(env);
Diff in /Users/builder/clone/src/libc/stdio/printf.rs:1014:
-                                if env.mem.try_write(c_short_ptr.cast_mut(), val as i16).is_none() { set_errno(env, EFAULT); return -1; }
+                                if env
+                                    .mem
+                                    .try_write(c_short_ptr.cast_mut(), val as i16)
+                                    .is_none()
+                                {
+                                    set_errno(env, EFAULT);
+                                    return -1;
+                                }
                             }
                             None => {
                                 let c_int_ptr: ConstPtr<i32> = args.next(env);
Diff in /Users/builder/clone/src/libc/stdio/printf.rs:1018:
-                                if env.mem.try_write(c_int_ptr.cast_mut(), val as i32).is_none() { set_errno(env, EFAULT); return -1; }
+                                if env
+                                    .mem
+                                    .try_write(c_int_ptr.cast_mut(), val as i32)
+                                    .is_none()
+                                {
+                                    set_errno(env, EFAULT);
+                                    return -1;
+                                }
                             }
                             _ => unimplemented!("length_modifier {:?}", length_modifier),
                         }
Diff in /Users/builder/clone/src/libc/stdio/printf.rs:1037:
                 match length_modifier {
                     None => {
                         let c_int_ptr: ConstPtr<f32> = args.next(env);
-                        if env.mem.try_write(c_int_ptr.cast_mut(), val as f32).is_none() { set_errno(env, EFAULT); return -1; }
+                        if env
+                            .mem
+                            .try_write(c_int_ptr.cast_mut(), val as f32)
+                            .is_none()
+                        {
+                            set_errno(env, EFAULT);
+                            return -1;
+                        }
                     }
                     Some("l") => {
                         let c_int_ptr: ConstPtr<f64> = args.next(env);
Diff in /Users/builder/clone/src/libc/stdio/printf.rs:1044:
-                        if env.mem.try_write(c_int_ptr.cast_mut(), val).is_none() { set_errno(env, EFAULT); return -1; }
+                        if env.mem.try_write(c_int_ptr.cast_mut(), val).is_none() {
+                            set_errno(env, EFAULT);
+                            return -1;
+                        }
                     }
                     Some(modifier) => {
                         unimplemented!("Length formater '{}' for f", modifier)
Diff in /Users/builder/clone/src/libc/stdio/printf.rs:1078:
                         match length_modifier {
                             Some("hh") => {
                                 let c_char_ptr: ConstPtr<u8> = args.next(env);
-                                if env.mem.try_write(c_char_ptr.cast_mut(), val as u8).is_none() { set_errno(env, EFAULT); return -1; }
+                                if env
+                                    .mem
+                                    .try_write(c_char_ptr.cast_mut(), val as u8)
+                                    .is_none()
+                                {
+                                    set_errno(env, EFAULT);
+                                    return -1;
+                                }
                             }
                             Some("h") => {
                                 let c_short_ptr: ConstPtr<u16> = args.next(env);
Diff in /Users/builder/clone/src/libc/stdio/printf.rs:1085:
-                                if env.mem.try_write(c_short_ptr.cast_mut(), val as u16).is_none() { set_errno(env, EFAULT); return -1; }
+                                if env
+                                    .mem
+                                    .try_write(c_short_ptr.cast_mut(), val as u16)
+                                    .is_none()
+                                {
+                                    set_errno(env, EFAULT);
+                                    return -1;
+                                }
                             }
                             None => {
                                 let c_u32_ptr: ConstPtr<u32> = args.next(env);
Diff in /Users/builder/clone/src/libc/stdio/printf.rs:1089:
-                                if env.mem.try_write(c_u32_ptr.cast_mut(), val as u32).is_none() { set_errno(env, EFAULT); return -1; }
+                                if env
+                                    .mem
+                                    .try_write(c_u32_ptr.cast_mut(), val as u32)
+                                    .is_none()
+                                {
+                                    set_errno(env, EFAULT);
+                                    return -1;
+                                }
                             }
                             Some("ll") => {
                                 let c_u64_ptr: ConstPtr<u64> = args.next(env);
Diff in /Users/builder/clone/src/libc/stdio/printf.rs:1093:
-                                if env.mem.try_write(c_u64_ptr.cast_mut(), val).is_none() { set_errno(env, EFAULT); return -1; }
+                                if env.mem.try_write(c_u64_ptr.cast_mut(), val).is_none() {
+                                    set_errno(env, EFAULT);
+                                    return -1;
+                                }
                             }
                             _ => unimplemented!("length_modifier {:?}", length_modifier),
                         }
Diff in /Users/builder/clone/src/libc/stdio/printf.rs:1102:
             b'[' => {
                 assert!(length_modifier.is_none());
                 // [set] case
-                assert_ne!(env.mem.try_read(format + format_char_idx).unwrap_or(0), b']');
+                assert_ne!(
+                    env.mem.try_read(format + format_char_idx).unwrap_or(0),
+                    b']'
+                );
                 let mut c: u8;
                 let inverted = if env.mem.try_read(format + format_char_idx).unwrap_or(0) == b'^' {
                     format_char_idx += 1;
Diff in /Users/builder/clone/src/libc/stdio/printf.rs:1109:
-                    assert_ne!(env.mem.try_read(format + format_char_idx).unwrap_or(0), b']');
+                    assert_ne!(
+                        env.mem.try_read(format + format_char_idx).unwrap_or(0),
+                        b']'
+                    );
                     true
                 } else {
                     false
Diff in /Users/builder/clone/src/libc/stdio/printf.rs:1115:
                 let mut set: HashSet<u8> = HashSet::new();
                 c = env.mem.try_read(format + format_char_idx).unwrap_or(0);
                 format_char_idx += 1;
-                if c == 0 { break 'outer; }
+                if c == 0 {
+                    break 'outer;
+                }
                 while c != b']' && c != 0 {
                     if env.mem.try_read(format + format_char_idx).unwrap_or(0) == b'-' {
-                        assert_ne!(env.mem.try_read(format + format_char_idx + 1).unwrap_or(0), b']');
+                        assert_ne!(
+                            env.mem.try_read(format + format_char_idx + 1).unwrap_or(0),
+                            b']'
+                        );
                         let cc = env.mem.try_read(format + format_char_idx + 1).unwrap_or(0);
                         for x in c..=cc {
                             set.insert(x);
Diff in /Users/builder/clone/src/libc/stdio/printf.rs:1142:
                 let mut match_count = 0;
                 while set.contains(&cc) ^ inverted && cc != b'\0' {
                     matched = true;
-                    if env.mem.try_write(dst_ptr, cc).is_none() { set_errno(env, EFAULT); return -1; }
+                    if env.mem.try_write(dst_ptr, cc).is_none() {
+                        set_errno(env, EFAULT);
+                        return -1;
+                    }
                     dst_ptr += 1;
                     match_count += 1;
                     if max_width > 0 && match_count == max_width {
Diff in /Users/builder/clone/src/libc/stdio/printf.rs:1160:
                     src_char_idx -= 1;
                 }
                 if matched {
-                    if env.mem.try_write(dst_ptr, b'\0').is_none() { set_errno(env, EFAULT); return -1; }
+                    if env.mem.try_write(dst_ptr, b'\0').is_none() {
+                        set_errno(env, EFAULT);
+                        return -1;
+                    }
                     matched_args += 1;
                 } else {
                     break 'outer;
Diff in /Users/builder/clone/src/libc/stdio/printf.rs:1186:
                             break;
                         }
                         matched = true;
-                        if env.mem.try_write(dst_ptr, cc).is_none() { set_errno(env, EFAULT); return -1; }
+                        if env.mem.try_write(dst_ptr, cc).is_none() {
+                            set_errno(env, EFAULT);
+                            return -1;
+                        }
                         src_char_idx += 1;
                         dst_ptr += 1;
                         written += 1;
Diff in /Users/builder/clone/src/libc/stdio/printf.rs:1198:
                 if !matched {
                     break 'outer;
                 }
-                if env.mem.try_write(dst_ptr, b'\0').is_none() { set_errno(env, EFAULT); return -1; }
+                if env.mem.try_write(dst_ptr, b'\0').is_none() {
+                    set_errno(env, EFAULT);
+                    return -1;
+                }
                 matched_args += 1;
                 log_dbg!(
                     "sscanf_common_generic read %s '{:?}'",
Diff in /Users/builder/clone/src/libc/stdio/printf.rs:1349:
         env.mem.cstr_at_utf8_owned(format)
     );
 
-    let res = printf_inner::<false, _>(env, |mem, idx| mem.try_read(format + idx).unwrap_or(0), arg);
+    let res =
+        printf_inner::<false, _>(env, |mem, idx| mem.try_read(format + idx).unwrap_or(0), arg);
     // TODO: I/O error handling
     let Some(stream_value) = env.mem.try_read(stream) else {
         set_errno(env, EFAULT);
Diff in /Users/builder/clone/src/libc/stdio.rs:12:
 use crate::dyld::{export_c_func, ConstantExports, FunctionExports, HostConstant};
 use crate::fs::GuestPath;
 use crate::libc::errno::{set_errno, EBUSY, EFAULT, EINVAL, ENOMEM, EOVERFLOW};
-use crate::mem::{guest_size_of, ConstPtr, ConstVoidPtr, GuestUSize, Mem, MutPtr, MutVoidPtr, Ptr, SafeRead, SafeWrite};
+use crate::mem::{
+    guest_size_of, ConstPtr, ConstVoidPtr, GuestUSize, Mem, MutPtr, MutVoidPtr, Ptr, SafeRead,
+    SafeWrite,
+};
 use crate::Environment;
 
 use crate::environment::{ThreadBlock, ThreadId};
Diff in /Users/builder/clone/src/libc/stdio.rs:57:
         file_ptr: MutPtr<FILE>,
     ) -> Option<&mut FILEHostObject> {
         if file_ptr.is_null()
-            || !mem.is_valid_guest_range(file_ptr.cast_const().cast_void(), crate::mem::guest_size_of::<FILE>())
+            || !mem.is_valid_guest_range(
+                file_ptr.cast_const().cast_void(),
+                crate::mem::guest_size_of::<FILE>(),
+            )
         {
             return None;
         }
Diff in /Users/builder/clone/src/libc/stdio.rs:95:
             lock_count,
             owning_thread,
             ..
-        }) = self.try_get_file_host_obj_mut(mem, file_ptr) else {
+        }) = self.try_get_file_host_obj_mut(mem, file_ptr)
+        else {
             return false;
         };
         if *lock_count == 0 {
Diff in /Users/builder/clone/src/libc/stdio.rs:116:
         lock_count,
         owning_thread,
         ..
-    }) = env.libc_state.stdio.try_get_file_host_obj_mut(&mut env.mem, file_ptr) else {
+    }) = env
+        .libc_state
+        .stdio
+        .try_get_file_host_obj_mut(&mut env.mem, file_ptr)
+    else {
         set_errno(env, EFAULT);
         return false;
     };
Diff in /Users/builder/clone/src/libc/stdio.rs:214:
     // TODO: handle errno properly
     set_errno(env, 0);
 
-    if !_touchHLE_check_file_object_lock(env, file_ptr) { return 0; }
+    if !_touchHLE_check_file_object_lock(env, file_ptr) {
+        return 0;
+    }
 
     if item_size == 0 {
         return 0;
Diff in /Users/builder/clone/src/libc/stdio.rs:227:
         set_errno(env, EOVERFLOW);
         return 0;
     };
-    if total_size > 0 && !env.mem.is_valid_guest_range(buffer.cast_const().cast_void(), total_size) {
+    if total_size > 0
+        && !env
+            .mem
+            .is_valid_guest_range(buffer.cast_const().cast_void(), total_size)
+    {
         set_errno(env, EFAULT);
         return 0;
     }
Diff in /Users/builder/clone/src/libc/stdio.rs:243:
 
         pushbacks[offset..].reverse();
         let to_copy = to_copy as GuestUSize;
-        if env.mem.copy_to_guest(buffer.cast(), &pushbacks[offset..]).is_none() {
+        if env
+            .mem
+            .copy_to_guest(buffer.cast(), &pushbacks[offset..])
+            .is_none()
+        {
             // Restore pushback order if the guest destination is not writable.
             pushbacks[offset..].reverse();
             set_errno(env, EFAULT);
Diff in /Users/builder/clone/src/libc/stdio.rs:283:
     // TODO: handle errno properly
     set_errno(env, 0);
 
-    if !_touchHLE_check_file_object_lock(env, file_ptr) { return EOF; }
+    if !_touchHLE_check_file_object_lock(env, file_ptr) {
+        return EOF;
+    }
     let FILE { fd } = env.mem.read(file_ptr);
     let FILEHostObject {
         ref mut pushbacks, ..
Diff in /Users/builder/clone/src/libc/stdio.rs:341:
         set_errno(env, EINVAL);
         return EOF;
     }
-    if !_touchHLE_check_file_object_lock(env, file_ptr) { return EOF; }
+    if !_touchHLE_check_file_object_lock(env, file_ptr) {
+        return EOF;
+    }
     let FILE { fd } = env.mem.read(file_ptr);
     let curr_offset = posix_io::lseek(env, fd, 0, SEEK_CUR);
     if curr_offset <= 0 {
Diff in /Users/builder/clone/src/libc/stdio.rs:373:
         set_errno(env, EINVAL);
         return Ptr::null();
     }
-    if str.is_null() || !env.mem.is_valid_guest_range(str.cast_const().cast_void(), size) {
+    if str.is_null()
+        || !env
+            .mem
+            .is_valid_guest_range(str.cast_const().cast_void(), size)
+    {
         set_errno(env, EFAULT);
         return Ptr::null();
     }
Diff in /Users/builder/clone/src/libc/stdio.rs:455:
         return 0;
     }
 
-    if !_touchHLE_check_file_object_lock(env, file_ptr) { return 0; }
+    if !_touchHLE_check_file_object_lock(env, file_ptr) {
+        return 0;
+    }
     let FILE { fd } = env.mem.read(file_ptr);
 
     let Some(total_size) = item_size.checked_mul(n_items) else {
Diff in /Users/builder/clone/src/libc/stdio.rs:529:
     // TODO: handle errno properly
     set_errno(env, 0);
 
-    if !_touchHLE_check_file_object_lock(env, file_ptr) { return -1; }
+    if !_touchHLE_check_file_object_lock(env, file_ptr) {
+        return -1;
+    }
     let FILE { fd } = env.mem.read(file_ptr);
 
     if ![SEEK_SET, SEEK_CUR, SEEK_END].contains(&whence) {
Diff in /Users/builder/clone/src/libc/stdio.rs:565:
     // TODO: handle errno properly
     set_errno(env, 0);
 
-    if !_touchHLE_check_file_object_lock(env, file_ptr) { return -1; }
+    if !_touchHLE_check_file_object_lock(env, file_ptr) {
+        return -1;
+    }
     let FILE { fd } = env.mem.read(file_ptr);
     posix_io::lseek(env, fd, 0, posix_io::SEEK_CUR)
 }
Diff in /Users/builder/clone/src/libc/stdio.rs:589:
         return EOF;
     }
 
-    if !_touchHLE_check_file_object_lock(env, file_ptr) { return EOF; }
+    if !_touchHLE_check_file_object_lock(env, file_ptr) {
+        return EOF;
+    }
 
     // This is needed in order to force lazy instantiation
     // of stdin-like host object.
Diff in /Users/builder/clone/src/libc/stdio.rs:626:
     // TODO: handle errno properly
     set_errno(env, 0);
 
-    if !_touchHLE_check_file_object_lock(env, file_ptr) { return 0; }
+    if !_touchHLE_check_file_object_lock(env, file_ptr) {
+        return 0;
+    }
 
     log!("TODO: ferror() support.");
     0
Diff in /Users/builder/clone/src/libc/stdio.rs:636:
     // TODO: handle errno properly
     set_errno(env, 0);
 
-    if !_touchHLE_check_file_object_lock(env, file_ptr) { return -1; }
+    if !_touchHLE_check_file_object_lock(env, file_ptr) {
+        return -1;
+    }
     let FILE { fd } = env.mem.read(file_ptr);
     let Some(position) = env.mem.try_read(pos) else {
         set_errno(env, EFAULT);
Diff in /Users/builder/clone/src/libc/stdio.rs:662:
     // TODO: handle errno properly
     set_errno(env, 0);
 
-    if !_touchHLE_check_file_object_lock(env, file_ptr) { return -1; }
+    if !_touchHLE_check_file_object_lock(env, file_ptr) {
+        return -1;
+    }
     let FILE { fd } = env.mem.read(file_ptr);
 
     let res = posix_io::lseek(env, fd, 0, posix_io::SEEK_CUR);
Diff in /Users/builder/clone/src/libc/stdio.rs:680:
     // TODO: handle errno properly
     set_errno(env, 0);
 
-    if !_touchHLE_check_file_object_lock(env, file_ptr) { return 0; }
+    if !_touchHLE_check_file_object_lock(env, file_ptr) {
+        return 0;
+    }
     let FILE { fd } = env.mem.read(file_ptr);
     posix_io::eof(env, fd)
 }
Diff in /Users/builder/clone/src/libc/stdio.rs:689:
     // TODO: handle errno properly
     set_errno(env, 0);
 
-    if !_touchHLE_check_file_object_lock(env, file_ptr) { return; }
+    if !_touchHLE_check_file_object_lock(env, file_ptr) {
+        return;
+    }
     let FILE { fd } = env.mem.read(file_ptr);
     posix_io::clearerr(env, fd)
 }
Diff in /Users/builder/clone/src/libc/stdio.rs:698:
     // TODO: handle errno properly
     set_errno(env, 0);
 
-    if !_touchHLE_check_file_object_lock(env, file_ptr) { return -1; }
+    if !_touchHLE_check_file_object_lock(env, file_ptr) {
+        return -1;
+    }
     let FILE { fd } = env.mem.read(file_ptr);
     posix_io::fflush(env, fd)
 }
Diff in /Users/builder/clone/src/libc/stdio.rs:737:
         return -1;
     };
 
-    match env.fs.remove(GuestPath::new(&path_string))
-    {
+    match env.fs.remove(GuestPath::new(&path_string)) {
         Ok(()) => {
             log_dbg!("remove({:?}) => 0", path);
             0
Diff in /Users/builder/clone/src/libc/stdio.rs:755:
     // TODO: handle errno properly
     set_errno(env, 0);
 
-    if !_touchHLE_check_file_object_lock(env, file_ptr) { return; }
+    if !_touchHLE_check_file_object_lock(env, file_ptr) {
+        return;
+    }
 
     if !buf.is_null() {
         set_errno(env, EINVAL);
Diff in /Users/builder/clone/src/libc/stdio.rs:788:
         set_errno(env, ENOMEM);
         return Ptr::null();
     }
-    if env.mem.copy_to_guest(tmp_filename.cast_void(), filename_bytes).is_none()
-        || env.mem.try_write(tmp_filename + filename_len, b'\0').is_none()
+    if env
+        .mem
+        .copy_to_guest(tmp_filename.cast_void(), filename_bytes)
+        .is_none()
+        || env
+            .mem
+            .try_write(tmp_filename + filename_len, b'\0')
+            .is_none()
     {
         env.mem.free(tmp_filename.cast());
         set_errno(env, EFAULT);
Diff in /Users/builder/clone/src/libc/stdio.rs:839:
 // POSIX-specific functions
 
 fn fileno(env: &mut Environment, file_ptr: MutPtr<FILE>) -> posix_io::FileDescriptor {
-    if !_touchHLE_check_file_object_lock(env, file_ptr) { return -1; }
+    if !_touchHLE_check_file_object_lock(env, file_ptr) {
+        return -1;
+    }
     let FILE { fd } = env.mem.read(file_ptr);
     fd
 }
Diff in /Users/builder/clone/src/libc/stdio.rs:849:
         lock_count,
         owning_thread,
         ..
-    }) = env.libc_state.stdio.try_get_file_host_obj_mut(&mut env.mem, file_ptr) else {
+    }) = env
+        .libc_state
+        .stdio
+        .try_get_file_host_obj_mut(&mut env.mem, file_ptr)
+    else {
         set_errno(env, EFAULT);
         return;
     };
Diff in /Users/builder/clone/src/libc/stdio.rs:873:
         lock_count,
         owning_thread,
         ..
-    }) = env.libc_state.stdio.try_get_file_host_obj_mut(&mut env.mem, file_ptr) else {
+    }) = env
+        .libc_state
+        .stdio
+        .try_get_file_host_obj_mut(&mut env.mem, file_ptr)
+    else {
         set_errno(env, EFAULT);
         return EFAULT;
     };
Diff in /Users/builder/clone/src/libc/stdio.rs:897:
         lock_count,
         owning_thread,
         ..
-    }) = env.libc_state.stdio.try_get_file_host_obj_mut(&mut env.mem, file_ptr) else {
+    }) = env
+        .libc_state
+        .stdio
+        .try_get_file_host_obj_mut(&mut env.mem, file_ptr)
+    else {
         set_errno(env, EFAULT);
         return;
     };
Diff in /Users/builder/clone/src/libc/stdlib/qsort.rs:23:
     let Some(total_size) = nitems.checked_mul(size) else {
         return;
     };
-    if !env.mem.is_valid_guest_range(base.cast_const().cast_void(), total_size) {
+    if !env
+        .mem
+        .is_valid_guest_range(base.cast_const().cast_void(), total_size)
+    {
         return;
     }
     qsort_generic(
Diff in /Users/builder/clone/src/libc/stdlib/qsort.rs:48:
                 return;
             }
             item.resize(size as usize, 0);
-            if env.mem.copy_from_guest(ConstVoidPtr::from_bits(i_ptr.to_bits()), &mut item).is_none() {
+            if env
+                .mem
+                .copy_from_guest(ConstVoidPtr::from_bits(i_ptr.to_bits()), &mut item)
+                .is_none()
+            {
                 return;
             }
-            env.mem.memmove(
-                i_ptr.cast(),
-                ConstVoidPtr::from_bits(j_ptr.to_bits()),
-                size,
-            );
+            env.mem
+                .memmove(i_ptr.cast(), ConstVoidPtr::from_bits(j_ptr.to_bits()), size);
             let _ = env.mem.copy_to_guest(j_ptr.cast(), &item);
         },
     );
Diff in /Users/builder/clone/src/libc/stdlib.rs:11:
 };
 use crate::fs::{resolve_path, GuestPath};
 use crate::libc::clocale::{setlocale, LC_CTYPE};
-use crate::libc::errno::{set_errno, EEXIST, EFAULT, EINVAL, ENAMETOOLONG, ENOMEM, ENOTDIR, ENOTSUP, EOVERFLOW};
+use crate::libc::errno::{
+    set_errno, EEXIST, EFAULT, EINVAL, ENAMETOOLONG, ENOMEM, ENOTDIR, ENOTSUP, EOVERFLOW,
+};
 use crate::libc::string::strlen;
 use crate::libc::wchar::wchar_t;
 use crate::mem::{ConstPtr, ConstVoidPtr, GuestUSize, MutPtr, MutVoidPtr, Ptr, SafeRead};
Diff in /Users/builder/clone/src/libc/stdlib.rs:189:
         set_errno(env, EFAULT);
         return 0.0;
     };
-    if !endptr.is_null() && !env.mem.is_valid_guest_range(endptr.cast_const().cast_void(), crate::mem::guest_size_of::<MutPtr<u8>>()) {
+    if !endptr.is_null()
+        && !env.mem.is_valid_guest_range(
+            endptr.cast_const().cast_void(),
+            crate::mem::guest_size_of::<MutPtr<u8>>(),
+        )
+    {
         set_errno(env, EFAULT);
         return 0.0;
     }
Diff in /Users/builder/clone/src/libc/stdlib.rs:342:
         set_errno(env, ENOMEM);
         return -1;
     }
-    if env.mem.copy_to_guest(value_ptr.cast_void(), &value_bytes).is_none()
+    if env
+        .mem
+        .copy_to_guest(value_ptr.cast_void(), &value_bytes)
+        .is_none()
         || env.mem.try_write(value_ptr + value_len, 0u8).is_none()
     {
         env.mem.free(value_ptr.cast());
Diff in /Users/builder/clone/src/libc/stdlib.rs:456:
 fn strtof(env: &mut Environment, nptr: ConstPtr<u8>, endptr: MutPtr<ConstPtr<u8>>) -> f32 {
     set_errno(env, 0);
     if env.mem.try_cstr_at_owned(nptr).is_none()
-        || (!endptr.is_null() && !env.mem.is_valid_guest_range(endptr.cast_const().cast_void(), crate::mem::guest_size_of::<ConstPtr<u8>>()))
+        || (!endptr.is_null()
+            && !env.mem.is_valid_guest_range(
+                endptr.cast_const().cast_void(),
+                crate::mem::guest_size_of::<ConstPtr<u8>>(),
+            ))
     {
         set_errno(env, EFAULT);
         return 0.0;
Diff in /Users/builder/clone/src/libc/stdlib.rs:468:
     }
     number as f32
 }
-pub fn strtoul(env: &mut Environment, str: ConstPtr<u8>, endptr: MutPtr<MutPtr<u8>>, base: i32) -> u32 {
+pub fn strtoul(
+    env: &mut Environment,
+    str: ConstPtr<u8>,
+    endptr: MutPtr<MutPtr<u8>>,
+    base: i32,
+) -> u32 {
     set_errno(env, 0);
     if env.mem.try_cstr_at_owned(str).is_none()
-        || (!endptr.is_null() && !env.mem.is_valid_guest_range(endptr.cast_const().cast_void(), crate::mem::guest_size_of::<MutPtr<u8>>()))
+        || (!endptr.is_null()
+            && !env.mem.is_valid_guest_range(
+                endptr.cast_const().cast_void(),
+                crate::mem::guest_size_of::<MutPtr<u8>>(),
+            ))
     {
         set_errno(env, EFAULT);
         return 0;
Diff in /Users/builder/clone/src/libc/stdlib.rs:478:
     }
     if base != 0 && !(2..=36).contains(&base) {
         set_errno(env, EINVAL);
-        if !endptr.is_null() { let _ = env.mem.try_write(endptr, str.cast_mut()); }
+        if !endptr.is_null() {
+            let _ = env.mem.try_write(endptr, str.cast_mut());
+        }
         return 0;
     }
     let parse_res = str_to_int_inner_generic(
Diff in /Users/builder/clone/src/libc/stdlib.rs:514:
     let mut offset: GuestUSize = 0;
     loop {
         let ch = env.mem.try_read(ptr + offset)?;
-        if ch == 0 { return Some(bytes); }
+        if ch == 0 {
+            return Some(bytes);
+        }
         let byte = u8::try_from(ch).ok()?;
-        if !byte.is_ascii() { return None; }
+        if !byte.is_ascii() {
+            return None;
+        }
         bytes.try_reserve(1).ok()?;
         bytes.push(byte);
         offset = offset.checked_add(1)?;
Diff in /Users/builder/clone/src/libc/stdlib.rs:532:
     set_errno(env, 0);
     let locale = setlocale(env, LC_CTYPE, Ptr::null());
     if env.mem.try_read(locale) != Some(b'C') {
-        set_errno(env, EINVAL); return 0;
+        set_errno(env, EINVAL);
+        return 0;
     }
     let Some(bytes) = try_wide_c_string_ascii(env, nptr) else {
-        set_errno(env, EFAULT); return 0;
+        set_errno(env, EFAULT);
+        return 0;
     };
-    if !endptr.is_null() && !env.mem.is_valid_guest_range(endptr.cast_const().cast_void(), crate::mem::guest_size_of::<MutPtr<wchar_t>>()) {
-        set_errno(env, EFAULT); return 0;
+    if !endptr.is_null()
+        && !env.mem.is_valid_guest_range(
+            endptr.cast_const().cast_void(),
+            crate::mem::guest_size_of::<MutPtr<wchar_t>>(),
+        )
+    {
+        set_errno(env, EFAULT);
+        return 0;
     }
     if base != 0 && !(2..=36).contains(&base) {
         set_errno(env, EINVAL);
Diff in /Users/builder/clone/src/libc/stdlib.rs:545:
-        if !endptr.is_null() { let _ = env.mem.try_write(endptr, nptr.cast_mut()); }
+        if !endptr.is_null() {
+            let _ = env.mem.try_write(endptr, nptr.cast_mut());
+        }
         return 0;
     }
-    let Some(size) = GuestUSize::try_from(bytes.len()).ok().and_then(|n| n.checked_add(1)) else {
-        set_errno(env, EOVERFLOW); return 0;
+    let Some(size) = GuestUSize::try_from(bytes.len())
+        .ok()
+        .and_then(|n| n.checked_add(1))
+    else {
+        set_errno(env, EOVERFLOW);
+        return 0;
     };
     let temp = env.mem.alloc(size).cast::<u8>();
-    if temp.is_null() { set_errno(env, ENOMEM); return 0; }
-    if env.mem.copy_to_guest(temp.cast(), &bytes).is_none() || env.mem.try_write(temp + (size - 1), 0u8).is_none() {
-        env.mem.free(temp.cast()); set_errno(env, EFAULT); return 0;
+    if temp.is_null() {
+        set_errno(env, ENOMEM);
+        return 0;
     }
+    if env.mem.copy_to_guest(temp.cast(), &bytes).is_none()
+        || env.mem.try_write(temp + (size - 1), 0u8).is_none()
+    {
+        env.mem.free(temp.cast());
+        set_errno(env, EFAULT);
+        return 0;
+    }
     let parsed = str_to_int_inner_generic(
         env,
         |env, s, idx| env.mem.try_read(s + idx).ok_or(()),
Diff in /Users/builder/clone/src/libc/stdlib.rs:567:
     env.mem.free(temp.cast());
     match parsed {
         Ok((value, length)) => {
-            if !endptr.is_null() && env.mem.try_write(endptr, (nptr + length).cast_mut()).is_none() {
-                set_errno(env, EFAULT); return 0;
+            if !endptr.is_null()
+                && env
+                    .mem
+                    .try_write(endptr, (nptr + length).cast_mut())
+                    .is_none()
+            {
+                set_errno(env, EFAULT);
+                return 0;
             }
             value
         }
Diff in /Users/builder/clone/src/libc/stdlib.rs:575:
         Err(_) => {
-            if !endptr.is_null() { let _ = env.mem.try_write(endptr, nptr.cast_mut()); }
+            if !endptr.is_null() {
+                let _ = env.mem.try_write(endptr, nptr.cast_mut());
+            }
             0
         }
     }
Diff in /Users/builder/clone/src/libc/stdlib.rs:580:
 }
-fn strtoull(env: &mut Environment, str: ConstPtr<u8>, endptr: MutPtr<MutPtr<u8>>, base: i32) -> u64 {
+fn strtoull(
+    env: &mut Environment,
+    str: ConstPtr<u8>,
+    endptr: MutPtr<MutPtr<u8>>,
+    base: i32,
+) -> u64 {
     set_errno(env, 0);
     if env.mem.try_cstr_at_owned(str).is_none()
-        || (!endptr.is_null() && !env.mem.is_valid_guest_range(endptr.cast_const().cast_void(), crate::mem::guest_size_of::<MutPtr<u8>>()))
+        || (!endptr.is_null()
+            && !env.mem.is_valid_guest_range(
+                endptr.cast_const().cast_void(),
+                crate::mem::guest_size_of::<MutPtr<u8>>(),
+            ))
     {
         set_errno(env, EFAULT);
         return 0;
Diff in /Users/builder/clone/src/libc/stdlib.rs:588:
     }
     if base != 0 && !(2..=36).contains(&base) {
         set_errno(env, EINVAL);
-        if !endptr.is_null() { let _ = env.mem.try_write(endptr, str.cast_mut()); }
+        if !endptr.is_null() {
+            let _ = env.mem.try_write(endptr, str.cast_mut());
+        }
         return 0;
     }
     let parse_res = str_to_int_inner_generic(
Diff in /Users/builder/clone/src/libc/stdlib.rs:623:
     set_errno(env, 0);
     if env.mem.try_cstr_at_owned(str).is_none()
         || (!endptr.is_null()
-            && !env.mem.is_valid_guest_range(endptr.cast_const().cast_void(), crate::mem::guest_size_of::<MutPtr<u8>>()))
+            && !env.mem.is_valid_guest_range(
+                endptr.cast_const().cast_void(),
+                crate::mem::guest_size_of::<MutPtr<u8>>(),
+            ))
     {
         set_errno(env, EFAULT);
         return 0;
Diff in /Users/builder/clone/src/libc/stdlib.rs:632:
         Ok((value, length)) => (value, length),
         Err(_) => (0, 0),
     };
-    if !endptr.is_null() && env.mem.try_write(endptr, (str + consumed).cast_mut()).is_none() {
+    if !endptr.is_null()
+        && env
+            .mem
+            .try_write(endptr, (str + consumed).cast_mut())
+            .is_none()
+    {
         set_errno(env, EFAULT);
         return 0;
     }
Diff in /Users/builder/clone/src/libc/stdlib.rs:642:
 fn strtoll(env: &mut Environment, str: ConstPtr<u8>, endptr: MutPtr<MutPtr<u8>>, base: i32) -> i64 {
     set_errno(env, 0);
     if env.mem.try_cstr_at_owned(str).is_none()
-        || (!endptr.is_null() && !env.mem.is_valid_guest_range(endptr.cast_const().cast_void(), crate::mem::guest_size_of::<MutPtr<u8>>()))
+        || (!endptr.is_null()
+            && !env.mem.is_valid_guest_range(
+                endptr.cast_const().cast_void(),
+                crate::mem::guest_size_of::<MutPtr<u8>>(),
+            ))
     {
         set_errno(env, EFAULT);
         return 0;
Diff in /Users/builder/clone/src/libc/stdlib.rs:649:
     }
     if base != 0 && !(2..=36).contains(&base) {
         set_errno(env, EINVAL);
-        if !endptr.is_null() { let _ = env.mem.try_write(endptr, str.cast_mut()); }
+        if !endptr.is_null() {
+            let _ = env.mem.try_write(endptr, str.cast_mut());
+        }
         return 0;
     }
     let parse_res = str_to_int_inner_generic(
Diff in /Users/builder/clone/src/libc/stdlib.rs:689:
     set_errno(env, 0);
     let locale = setlocale(env, LC_CTYPE, Ptr::null());
     if env.mem.try_read(locale) != Some(b'C') {
-        set_errno(env, EINVAL); return 0;
+        set_errno(env, EINVAL);
+        return 0;
     }
     let Some(bytes) = try_wide_c_string_ascii(env, nptr) else {
-        set_errno(env, EFAULT); return 0;
+        set_errno(env, EFAULT);
+        return 0;
     };
-    if !endptr.is_null() && !env.mem.is_valid_guest_range(endptr.cast_const().cast_void(), crate::mem::guest_size_of::<MutPtr<wchar_t>>()) {
-        set_errno(env, EFAULT); return 0;
+    if !endptr.is_null()
+        && !env.mem.is_valid_guest_range(
+            endptr.cast_const().cast_void(),
+            crate::mem::guest_size_of::<MutPtr<wchar_t>>(),
+        )
+    {
+        set_errno(env, EFAULT);
+        return 0;
     }
     if base != 0 && !(2..=36).contains(&base) {
         set_errno(env, EINVAL);
Diff in /Users/builder/clone/src/libc/stdlib.rs:702:
-        if !endptr.is_null() { let _ = env.mem.try_write(endptr, nptr.cast_mut()); }
+        if !endptr.is_null() {
+            let _ = env.mem.try_write(endptr, nptr.cast_mut());
+        }
         return 0;
     }
-    let Some(size) = GuestUSize::try_from(bytes.len()).ok().and_then(|n| n.checked_add(1)) else {
-        set_errno(env, EOVERFLOW); return 0;
+    let Some(size) = GuestUSize::try_from(bytes.len())
+        .ok()
+        .and_then(|n| n.checked_add(1))
+    else {
+        set_errno(env, EOVERFLOW);
+        return 0;
     };
     let temp = env.mem.alloc(size).cast::<u8>();
-    if temp.is_null() { set_errno(env, ENOMEM); return 0; }
-    if env.mem.copy_to_guest(temp.cast(), &bytes).is_none() || env.mem.try_write(temp + (size - 1), 0u8).is_none() {
-        env.mem.free(temp.cast()); set_errno(env, EFAULT); return 0;
+    if temp.is_null() {
+        set_errno(env, ENOMEM);
+        return 0;
     }
+    if env.mem.copy_to_guest(temp.cast(), &bytes).is_none()
+        || env.mem.try_write(temp + (size - 1), 0u8).is_none()
+    {
+        env.mem.free(temp.cast());
+        set_errno(env, EFAULT);
+        return 0;
+    }
     let parsed = strtol_inner(env, temp.cast_const(), base as u32);
     env.mem.free(temp.cast());
     match parsed {
Diff in /Users/builder/clone/src/libc/stdlib.rs:716:
         Ok((value, length)) => {
-            if !endptr.is_null() && env.mem.try_write(endptr, (nptr + length).cast_mut()).is_none() {
-                set_errno(env, EFAULT); return 0;
+            if !endptr.is_null()
+                && env
+                    .mem
+                    .try_write(endptr, (nptr + length).cast_mut())
+                    .is_none()
+            {
+                set_errno(env, EFAULT);
+                return 0;
             }
             value
         }
Diff in /Users/builder/clone/src/libc/stdlib.rs:722:
         Err(_) => {
-            if !endptr.is_null() { let _ = env.mem.try_write(endptr, nptr.cast_mut()); }
+            if !endptr.is_null() {
+                let _ = env.mem.try_write(endptr, nptr.cast_mut());
+            }
             0
         }
     }
Diff in /Users/builder/clone/src/libc/stdlib.rs:752:
         set_errno(env, EOVERFLOW);
         return Ptr::null();
     };
-    if !env.mem.is_valid_guest_range(resolve_name.cast_const().cast_void(), required) {
+    if !env
+        .mem
+        .is_valid_guest_range(resolve_name.cast_const().cast_void(), required)
+    {
         set_errno(env, EFAULT);
         return Ptr::null();
     }
Diff in /Users/builder/clone/src/libc/stdlib.rs:759:
-    if env.mem.copy_to_guest(resolve_name.cast_void(), result.as_bytes()).is_none()
-        || env.mem.try_write(resolve_name + result_len, b'\0').is_none()
+    if env
+        .mem
+        .copy_to_guest(resolve_name.cast_void(), result.as_bytes())
+        .is_none()
+        || env
+            .mem
+            .try_write(resolve_name + result_len, b'\0')
+            .is_none()
     {
         set_errno(env, EFAULT);
         return Ptr::null();
Diff in /Users/builder/clone/src/libc/stdlib.rs:795:
             set_errno(env, EOVERFLOW);
             return GuestUSize::MAX;
         };
-        if !env.mem.is_valid_guest_range(pwcs.cast_const().cast_void(), bytes) {
+        if !env
+            .mem
+            .is_valid_guest_range(pwcs.cast_const().cast_void(), bytes)
+        {
             set_errno(env, EFAULT);
             return GuestUSize::MAX;
         }
Diff in /Users/builder/clone/src/libc/stdlib.rs:802:
         for (i, byte) in source.iter().take(to_write as usize).enumerate() {
-            if env.mem.try_write(pwcs + i as GuestUSize, *byte as wchar_t).is_none() {
+            if env
+                .mem
+                .try_write(pwcs + i as GuestUSize, *byte as wchar_t)
+                .is_none()
+            {
                 set_errno(env, EFAULT);
                 return GuestUSize::MAX;
             }
Diff in /Users/builder/clone/src/libc/stdlib.rs:807:
         }
-        if to_write < n && env.mem.try_write(pwcs + to_write, wchar_t::default()).is_none() {
+        if to_write < n
+            && env
+                .mem
+                .try_write(pwcs + to_write, wchar_t::default())
+                .is_none()
+        {
             set_errno(env, EFAULT);
             return GuestUSize::MAX;
         }
Diff in /Users/builder/clone/src/libc/stdlib.rs:866:
         set_errno(env, EOVERFLOW);
         return GuestUSize::MAX;
     };
-    if required > 0 && !env.mem.is_valid_guest_range(s.cast_mut().cast_void(), required) {
+    if required > 0
+        && !env
+            .mem
+            .is_valid_guest_range(s.cast_mut().cast_void(), required)
+    {
         set_errno(env, EFAULT);
         return GuestUSize::MAX;
     }
Diff in /Users/builder/clone/src/libc/stdlib.rs:873:
-    if env.mem.copy_to_guest(s.cast_mut().cast_void(), &bytes[..written as usize]).is_none() {
+    if env
+        .mem
+        .copy_to_guest(s.cast_mut().cast_void(), &bytes[..written as usize])
+        .is_none()
+    {
         set_errno(env, EFAULT);
         return GuestUSize::MAX;
     }
Diff in /Users/builder/clone/src/libc/stdlib.rs:909:
 
     if decpt.is_null()
         || sign.is_null()
-        || !env.mem.is_valid_guest_range(decpt.cast_const().cast_void(), crate::mem::guest_size_of::<i32>())
-        || !env.mem.is_valid_guest_range(sign.cast_const().cast_void(), crate::mem::guest_size_of::<i32>())
+        || !env.mem.is_valid_guest_range(
+            decpt.cast_const().cast_void(),
+            crate::mem::guest_size_of::<i32>(),
+        )
+        || !env.mem.is_valid_guest_range(
+            sign.cast_const().cast_void(),
+            crate::mem::guest_size_of::<i32>(),
+        )
     {
         set_errno(env, EFAULT);
         return Ptr::null();
Diff in /Users/builder/clone/src/libc/stdlib.rs:969:
     } else {
         dot_idx as i32 - leading_zeros_idx as i32
     };
-    if env.mem.try_write(sign, if value.is_sign_negative() { 1 } else { 0 }).is_none()
+    if env
+        .mem
+        .try_write(sign, if value.is_sign_negative() { 1 } else { 0 })
+        .is_none()
         || env.mem.try_write(decpt, decimal_position).is_none()
-        || env.mem.copy_to_guest(buffer.cast_void(), digits.as_bytes()).is_none()
+        || env
+            .mem
+            .copy_to_guest(buffer.cast_void(), digits.as_bytes())
+            .is_none()
         || env.mem.try_write(buffer + len, b'\0').is_none()
     {
         set_errno(env, EFAULT);
Diff in /Users/builder/clone/src/libc/stdlib.rs:1044:
     } else if trimmed.is_empty() {
         b"/".to_vec()
     } else {
-        let start = trimmed.iter().rposition(|&c| c == b'/').map_or(0, |i| i + 1);
+        let start = trimmed
+            .iter()
+            .rposition(|&c| c == b'/')
+            .map_or(0, |i| i + 1);
         trimmed[start..].to_vec()
     };
     if result.len() as GuestUSize >= MAXPATHLEN {
Diff in /Users/builder/clone/src/libc/stdlib.rs:1260:
 /// A simple wrapper around [str_to_int_inner_generic]
 /// for the case of C string and i32.
 pub fn strtol_inner(env: &mut Environment, str: ConstPtr<u8>, base: u32) -> Result<(i32, u32), ()> {
-    if base != 0 && !(2..=36).contains(&base) { return Err(()); }
+    if base != 0 && !(2..=36).contains(&base) {
+        return Err(());
+    }
     str_to_int_inner_generic(
         env,
         |env, s, idx| env.mem.try_read(s + idx).ok_or(()),
Diff in /Users/builder/clone/src/libc/stdlib.rs:1432:
         Ok(())
     }();
 
-    let Ok(s) = std::str::from_utf8(&chars) else { return Err(()); };
+    let Ok(s) = std::str::from_utf8(&chars) else {
+        return Err(());
+    };
     log_dbg!("strtol_inner_generic('{}', {})", s, base);
 
     if !(2..=36).contains(&base) {
Diff in /Users/builder/clone/src/libc/string.rs:45:
             env.libc_state.string.strtok = None;
             return Ptr::null();
         }
-        if !separators.contains(&ch) { break; }
+        if !separators.contains(&ch) {
+            break;
+        }
         token += 1;
     }
     let mut end = token;
Diff in /Users/builder/clone/src/libc/string.rs:118:
         set_errno(env, EFAULT);
         return;
     }
-    if len == 0 { return; }
+    if len == 0 {
+        return;
+    }
     if !env.mem.is_valid_guest_range(pattern, pattern_len)
         || !env.mem.is_valid_guest_range(b.cast_const(), len)
     {
Diff in /Users/builder/clone/src/libc/string.rs:126:
         return;
     }
     let mut tmp = [0; 16];
-    if env.mem.copy_from_guest(pattern, &mut tmp[..pattern_len as usize]).is_none() {
+    if env
+        .mem
+        .copy_from_guest(pattern, &mut tmp[..pattern_len as usize])
+        .is_none()
+    {
         set_errno(env, EFAULT);
         return;
     }
Diff in /Users/builder/clone/src/libc/string.rs:133:
     let mut target: MutPtr<u8> = b.cast();
     let full = len / pattern_len;
     for _ in 0..full {
-        if env.mem.copy_to_guest(target.cast_void(), &tmp[..pattern_len as usize]).is_none() {
+        if env
+            .mem
+            .copy_to_guest(target.cast_void(), &tmp[..pattern_len as usize])
+            .is_none()
+        {
             set_errno(env, EFAULT);
             return;
         }
Diff in /Users/builder/clone/src/libc/string.rs:241:
         set_errno(env, EFAULT);
         return Ptr::null();
     };
-    if orig.is_null() { return Ptr::null(); }
+    if orig.is_null() {
+        return Ptr::null();
+    }
     let Some(delimiters) = env.mem.try_cstr_at_owned(delim) else {
         set_errno(env, EFAULT);
         return Ptr::null();
Diff in /Users/builder/clone/src/libc/string.rs:290:
         set_errno(env, EFAULT);
         return 0;
     };
-    match a.iter().map(u8::to_ascii_lowercase).cmp(b.iter().map(u8::to_ascii_lowercase)) {
+    match a
+        .iter()
+        .map(u8::to_ascii_lowercase)
+        .cmp(b.iter().map(u8::to_ascii_lowercase))
+    {
         Ordering::Less => -1,
         Ordering::Equal => 0,
         Ordering::Greater => 1,
Diff in /Users/builder/clone/src/libc/string.rs:299:
 
 fn strncasecmp(env: &mut Environment, a: ConstPtr<u8>, b: ConstPtr<u8>, n: GuestUSize) -> i32 {
     for offset in 0..n {
-        let (Some(char_a), Some(char_b)) = (env.mem.try_read(a + offset), env.mem.try_read(b + offset)) else {
+        let (Some(char_a), Some(char_b)) =
+            (env.mem.try_read(a + offset), env.mem.try_read(b + offset))
+        else {
             set_errno(env, EFAULT);
             return 0;
         };
Diff in /Users/builder/clone/src/libc/string.rs:306:
-        match char_a.to_ascii_lowercase().cmp(&char_b.to_ascii_lowercase()) {
+        match char_a
+            .to_ascii_lowercase()
+            .cmp(&char_b.to_ascii_lowercase())
+        {
             Ordering::Less => return -1,
             Ordering::Greater => return 1,
             Ordering::Equal if char_a == 0 => return 0,
Diff in /Users/builder/clone/src/libc/sys/mman.rs:8:
 use crate::dyld::FunctionExports;
 use crate::environment::Environment;
 use crate::export_c_func;
-use crate::libc::errno::{get_errno, set_errno, EBADF, EFAULT, EIO, EINVAL, ENOMEM, ENOTSUP};
+use crate::libc::errno::{get_errno, set_errno, EBADF, EFAULT, EINVAL, EIO, ENOMEM, ENOTSUP};
 use crate::libc::posix_io;
 use crate::libc::posix_io::{off_t, FileDescriptor};
 use crate::mem::VMAllocError;
Diff in /Users/builder/clone/src/libc/sys/mman.rs:93:
     let ptr = match allocation {
         Ok(ptr) => ptr,
         Err(_) => {
-            set_errno(env, if flags & MAP_FIXED != 0 { EINVAL } else { ENOMEM });
+            set_errno(
+                env,
+                if flags & MAP_FIXED != 0 {
+                    EINVAL
+                } else {
+                    ENOMEM
+                },
+            );
             return MutVoidPtr::null();
         }
     };
Diff in /Users/builder/clone/src/libc/sys/mman.rs:166:
             .filter_map(|(base, size)| {
                 let mapping_start = u64::from(base.to_bits());
                 let mapping_end = mapping_start + u64::from(*size);
-                (mapping_start <= cursor && cursor < mapping_end)
-                    .then_some(mapping_end.min(end))
+                (mapping_start <= cursor && cursor < mapping_end).then_some(mapping_end.min(end))
             })
             .max();
         let Some(next) = next else {
Diff in /Users/builder/clone/src/libc/sys/mman.rs:216:
         env.libc_state.mman.mmap_allocations.remove(&base);
 
         if mapping_start < start {
-            env.libc_state.mman.mmap_allocations.insert(
-                base,
-                (start - mapping_start) as GuestUSize,
-            );
+            env.libc_state
+                .mman
+                .mmap_allocations
+                .insert(base, (start - mapping_start) as GuestUSize);
         }
         if mapping_end > end {
             let right_base = MutVoidPtr::from_bits(end as GuestUSize);
Diff in /Users/builder/clone/src/libc/sys/mman.rs:226:
-            env.libc_state.mman.mmap_allocations.insert(
-                right_base,
-                (mapping_end - end) as GuestUSize,
-            );
+            env.libc_state
+                .mman
+                .mmap_allocations
+                .insert(right_base, (mapping_end - end) as GuestUSize);
         }
     }
 
Diff in /Users/builder/clone/src/libc/sys/socket.rs:241:
     if !env.mem.is_valid_guest_range(
         option_len.cast_const().cast_void(),
         guest_size_of::<socklen_t>(),
-    ) || !env.mem.is_valid_guest_range(
-        option_value.cast(),
-        guest_size_of::<i32>(),
-    ) {
+    ) || !env
+        .mem
+        .is_valid_guest_range(option_value.cast(), guest_size_of::<i32>())
+    {
         set_errno(env, EFAULT);
         return -1;
     }
Diff in /Users/builder/clone/src/libc/sys/socket.rs:308:
         // TODO: SO_REUSEADDR is not supported in std::net (and not so portable)
         (SOL_SOCKET, SO_REUSEADDR | SO_BROADCAST) => {
             if option_len < guest_size_of::<i32>()
-                || !env.mem.is_valid_guest_range(option_value, guest_size_of::<i32>())
+                || !env
+                    .mem
+                    .is_valid_guest_range(option_value, guest_size_of::<i32>())
             {
                 set_errno(env, EFAULT);
                 return -1;
Diff in /Users/builder/clone/src/libc/sys/socket.rs:384:
     };
     let write_size = buffer_size.min(size);
     if write_size != 0
-        && !env.mem.is_valid_guest_range(address.cast_const().cast_void(), write_size)
+        && !env
+            .mem
+            .is_valid_guest_range(address.cast_const().cast_void(), write_size)
     {
         return false;
     }
Diff in /Users/builder/clone/src/libc/sys/socket.rs:394:
         }
     } else {
         let bytes: [u8; 16] = unsafe { std::mem::transmute(value) };
-        if env.mem.copy_to_guest(address.cast_void(), &bytes[..write_size as usize]).is_none() {
+        if env
+            .mem
+            .copy_to_guest(address.cast_void(), &bytes[..write_size as usize])
+            .is_none()
+        {
             return false;
         }
     }
Diff in /Users/builder/clone/src/libc/sys/socket.rs:401:
     env.mem.try_write(address_len, size).is_some()
 }
 
-
 fn read_sockaddr(
     env: &Environment,
     address: ConstPtr<sockaddr>,
Diff in /Users/builder/clone/src/libc/sys/socket.rs:712:
     let set_ptrs = [read_fds, write_fds, error_fds];
     for set in set_ptrs {
         if !set.is_null()
-            && !env.mem.is_valid_guest_range(
-                set.cast_const().cast_void(),
-                guest_size_of::<fd_set>(),
-            )
+            && !env
+                .mem
+                .is_valid_guest_range(set.cast_const().cast_void(), guest_size_of::<fd_set>())
         {
             set_errno(env, EFAULT);
             return -1;
Diff in /Users/builder/clone/src/libc/sys/socket.rs:722:
         }
     }
     if !timeout.is_null()
-        && !env.mem.is_valid_guest_range(
-            timeout.cast_const().cast_void(),
-            guest_size_of::<timeval>(),
-        )
+        && !env
+            .mem
+            .is_valid_guest_range(timeout.cast_const().cast_void(), guest_size_of::<timeval>())
     {
         set_errno(env, EFAULT);
         return -1;
Diff in /Users/builder/clone/src/libc/sys/socket.rs:766:
             set_errno(env, EFAULT);
             return -1;
         };
-        let (Ok(seconds), Ok(microseconds)) =
-            (u64::try_from(timeval.tv_sec), u64::try_from(timeval.tv_usec))
-        else {
+        let (Ok(seconds), Ok(microseconds)) = (
+            u64::try_from(timeval.tv_sec),
+            u64::try_from(timeval.tv_usec),
+        ) else {
             set_errno(env, EINVAL);
             return -1;
         };
Diff in /Users/builder/clone/src/libc/sys/socket.rs:781:
             env.mem.try_read(set)
         }
     });
-    if set_ptrs.iter().zip(sets.iter()).any(|(ptr, value)| !ptr.is_null() && value.is_none()) {
+    if set_ptrs
+        .iter()
+        .zip(sets.iter())
+        .any(|(ptr, value)| !ptr.is_null() && value.is_none())
+    {
         set_errno(env, EFAULT);
         return -1;
     }
Diff in /Users/builder/clone/src/libc/sys/socket.rs:1238:
             return -1;
         };
         if capacity != 0
-            && !env.mem.is_valid_guest_range(address.cast_const().cast_void(), capacity.min(guest_size_of::<sockaddr>()))
+            && !env.mem.is_valid_guest_range(
+                address.cast_const().cast_void(),
+                capacity.min(guest_size_of::<sockaddr>()),
+            )
         {
             set_errno(env, EFAULT);
             return -1;
Diff in /Users/builder/clone/src/libc/sys/socket.rs:1344:
         }
         _ => unreachable!(),
     };
-    if env.mem.copy_to_guest(buffer.cast(), &received_bytes[..num_bytes_read]).is_none() {
+    if env
+        .mem
+        .copy_to_guest(buffer.cast(), &received_bytes[..num_bytes_read])
+        .is_none()
+    {
         set_errno(env, EFAULT);
         return -1;
     }
Diff in /Users/builder/clone/src/libc/sys/socket.rs:1372:
 
     assert_eq!(flags, 0); // TODO
 
-    if length != 0 && !env.mem.is_valid_guest_range(buffer.cast_const().cast(), length) {
+    if length != 0
+        && !env
+            .mem
+            .is_valid_guest_range(buffer.cast_const().cast(), length)
+    {
         set_errno(env, EFAULT);
         return -1;
     }
Diff in /Users/builder/clone/src/libc/sys/socket.rs:1379:
     let mut guest_bytes = vec![0; length as usize];
-    if length != 0 && env.mem.copy_from_guest(buffer.cast_const().cast(), &mut guest_bytes).is_none() {
+    if length != 0
+        && env
+            .mem
+            .copy_from_guest(buffer.cast_const().cast(), &mut guest_bytes)
+            .is_none()
+    {
         set_errno(env, EFAULT);
         return -1;
     }
Diff in /Users/builder/clone/src/libc/sys/socket.rs:1465:
         return -1;
     }
 
-    if length != 0 && !env.mem.is_valid_guest_range(buffer.cast_const().cast(), length) {
+    if length != 0
+        && !env
+            .mem
+            .is_valid_guest_range(buffer.cast_const().cast(), length)
+    {
         set_errno(env, EFAULT);
         return -1;
     }
Diff in /Users/builder/clone/src/libc/sys/socket.rs:1472:
     let mut guest_bytes = vec![0; length as usize];
-    if length != 0 && env.mem.copy_from_guest(buffer.cast_const().cast(), &mut guest_bytes).is_none() {
+    if length != 0
+        && env
+            .mem
+            .copy_from_guest(buffer.cast_const().cast(), &mut guest_bytes)
+            .is_none()
+    {
         set_errno(env, EFAULT);
         return -1;
     }
Diff in /Users/builder/clone/src/libc/unistd.rs:153:
         set_errno(env, EINVAL);
         return -1;
     }
-    if name.is_null() || !env.mem.is_valid_guest_range(name.cast_const().cast_void(), required) {
+    if name.is_null()
+        || !env
+            .mem
+            .is_valid_guest_range(name.cast_const().cast_void(), required)
+    {
         set_errno(env, EFAULT);
         return -1;
     }
Diff in /Users/builder/clone/src/libc/unistd.rs:160:
-    if env.mem.copy_to_guest(name.cast_void(), hostname.as_bytes()).is_none()
+    if env
+        .mem
+        .copy_to_guest(name.cast_void(), hostname.as_bytes())
+        .is_none()
         || env.mem.try_write(name + len, b'\0').is_none()
     {
         set_errno(env, EFAULT);
Diff in /Users/builder/clone/src/libc/wchar.rs:249:
         set_errno(env, EOVERFLOW);
         return 0;
     };
-    if max_size > 0 && !env.mem.is_valid_guest_range(wcs.cast_const().cast_void(), wide_bytes) {
+    if max_size > 0
+        && !env
+            .mem
+            .is_valid_guest_range(wcs.cast_const().cast_void(), wide_bytes)
+    {
         set_errno(env, EFAULT);
         return 0;
     }
Diff in /Users/builder/clone/src/libc/wchar.rs:256:
     if !time_ptr.is_null()
-        && !env.mem.is_valid_guest_range(time_ptr.cast_void(), guest_size_of::<tm>())
+        && !env
+            .mem
+            .is_valid_guest_range(time_ptr.cast_void(), guest_size_of::<tm>())
     {
         set_errno(env, EFAULT);
         return 0;
Diff in /Users/builder/clone/src/libc/wchar.rs:264:
         set_errno(env, ENOMEM);
         return 0;
     }
-    if env.mem.copy_to_guest(c_format.cast_void(), &format_bytes).is_none()
+    if env
+        .mem
+        .copy_to_guest(c_format.cast_void(), &format_bytes)
+        .is_none()
         || env.mem.try_write(c_format + format_len, 0u8).is_none()
     {
         env.mem.free(c_format.cast());
Diff in /Users/builder/clone/src/mem/allocator.rs:158:
         let freed = vm.deallocate(final_page, 0x1000);
         assert_eq!(freed.base, final_page);
         assert_eq!(freed.size.get(), 0x1000);
-        assert_eq!(vm.allocate(Some(final_page), 0x1000).unwrap().base, final_page);
+        assert_eq!(
+            vm.allocate(Some(final_page), 0x1000).unwrap().base,
+            final_page
+        );
     }
 
     #[test]
Diff in /Users/builder/clone/src/mem/host.rs:99:
             };
 
             if result == libc::KERN_SUCCESS {
-                let free_result = unsafe {
-                    libc::vm_deallocate(current_task_port(), address, probe_size)
-                };
+                let free_result =
+                    unsafe { libc::vm_deallocate(current_task_port(), address, probe_size) };
                 probe_results.push(format!(
                     "{} MiB: Mach vm_allocate succeeded at {address:#x}; vm_deallocate={free_result}",
                     probe_size / 1024 / 1024
Diff in /Users/builder/clone/src/mem/host.rs:143:
                 continue;
             }
 
-            let protect_result = unsafe {
-                libc::mprotect(probe, probe_size, PROT_READ | PROT_WRITE)
-            };
+            let protect_result =
+                unsafe { libc::mprotect(probe, probe_size, PROT_READ | PROT_WRITE) };
             if protect_result == -1 {
                 let error = std::io::Error::last_os_error();
                 probe_results.push(format!(
Diff in /Users/builder/clone/src/mem/host.rs:183:
 
             if probe == libc::MAP_FAILED {
                 let error = std::io::Error::last_os_error();
-                probe_results.push(format!("{} MiB: failed ({error})", probe_size / 1024 / 1024));
+                probe_results.push(format!(
+                    "{} MiB: failed ({error})",
+                    probe_size / 1024 / 1024
+                ));
             } else {
                 let free_result = unsafe { libc::munmap(probe, probe_size) };
                 if free_result == -1 {
Diff in /Users/builder/clone/src/mem/sparse.rs:81:
         self.ensure_page_numbers(&required_pages)
     }
 
-
     pub(super) fn allocated_page_count(&self) -> usize {
         self.pages.len()
     }
Diff in /Users/builder/clone/src/mem/sparse.rs:94:
         while cursor < end {
             let page_number = (cursor / u64::from(PAGE_SIZE)) as GuestUSize;
             let page_offset = (cursor % u64::from(PAGE_SIZE)) as usize;
-            let count = ((PAGE_SIZE as usize - page_offset) as u64)
-                .min(end - cursor) as usize;
+            let count = ((PAGE_SIZE as usize - page_offset) as u64).min(end - cursor) as usize;
             let output = &mut dest[written..written + count];
 
             if let Some(page) = self.pages.get(&page_number) {
Diff in /Users/builder/clone/src/mem/sparse.rs:128:
                 let chunk_end = end.min(page_start + page_size);
                 let source_start = usize::try_from(chunk_start - start).ok()?;
                 let source_end = usize::try_from(chunk_end - start).ok()?;
-                if source[source_start..source_end].iter().any(|byte| *byte != 0) {
+                if source[source_start..source_end]
+                    .iter()
+                    .any(|byte| *byte != 0)
+                {
                     required_pages.push(page as GuestUSize);
                 }
             }
Diff in /Users/builder/clone/src/mem/sparse.rs:140:
         while cursor < end {
             let page_number = (cursor / u64::from(PAGE_SIZE)) as GuestUSize;
             let page_offset = (cursor % u64::from(PAGE_SIZE)) as usize;
-            let count = ((PAGE_SIZE as usize - page_offset) as u64)
-                .min(end - cursor) as usize;
+            let count = ((PAGE_SIZE as usize - page_offset) as u64).min(end - cursor) as usize;
             let input = &source[consumed..consumed + count];
 
             if let Some(page) = self.pages.get_mut(&page_number) {
Diff in /Users/builder/clone/src/mem/sparse.rs:168:
         while cursor < end {
             let page_number = (cursor / u64::from(PAGE_SIZE)) as GuestUSize;
             let page_offset = (cursor % u64::from(PAGE_SIZE)) as usize;
-            let count = ((PAGE_SIZE as usize - page_offset) as u64)
-                .min(end - cursor) as usize;
+            let count = ((PAGE_SIZE as usize - page_offset) as u64).min(end - cursor) as usize;
             let input = &source[consumed..consumed + count];
 
             if let Some(page) = self.pages.get_mut(&page_number) {
Diff in /Users/builder/clone/src/mem/sparse.rs:206:
         while cursor < end {
             let page_number = (cursor / u64::from(PAGE_SIZE)) as GuestUSize;
             let page_offset = (cursor % u64::from(PAGE_SIZE)) as usize;
-            let count = ((PAGE_SIZE as usize - page_offset) as u64)
-                .min(end - cursor) as usize;
+            let count = ((PAGE_SIZE as usize - page_offset) as u64).min(end - cursor) as usize;
 
             if let Some(page) = self.pages.get_mut(&page_number) {
                 page[page_offset..page_offset + count].fill(value);
Diff in /Users/builder/clone/src/mem/sparse.rs:250:
     pub(super) fn write<T: SafeWrite>(&mut self, addr: GuestUSize, value: T) -> Option<()> {
         assert!(std::mem::size_of::<T>() > 0);
         let input = unsafe {
-            std::slice::from_raw_parts(
-                (&value as *const T).cast::<u8>(),
-                std::mem::size_of::<T>(),
-            )
+            std::slice::from_raw_parts((&value as *const T).cast::<u8>(), std::mem::size_of::<T>())
         };
         self.copy_to_guest(addr, input)
     }
Diff in /Users/builder/clone/src/mem/sparse.rs:283:
         let mut scan_offset = 0u64;
         while scan_offset < u64::from(len) {
             let count = (u64::from(len) - scan_offset).min(CHUNK_SIZE as u64) as usize;
-            self.copy_from_guest((src_start + scan_offset) as GuestUSize, &mut staged[..count])?;
+            self.copy_from_guest(
+                (src_start + scan_offset) as GuestUSize,
+                &mut staged[..count],
+            )?;
             if staged[..count].iter().any(|byte| *byte != 0) {
                 let dest_chunk_start = dest_start + scan_offset;
                 let dest_chunk_end = dest_chunk_start + count as u64;
Diff in /Users/builder/clone/src/mem/sparse.rs:410:
     #[test]
     fn partial_zero_fill_preserves_neighboring_bytes_in_sparse_page() {
         let mut memory = SparsePageStore::new();
-        memory.copy_to_guest(0x4000, &vec![0xa5; PAGE_SIZE as usize]).unwrap();
+        memory
+            .copy_to_guest(0x4000, &vec![0xa5; PAGE_SIZE as usize])
+            .unwrap();
 
         memory.fill_guest(0x4064, 200, 0).unwrap();
 
Diff in /Users/builder/clone/src/mem/sparse.rs:434:
         memory.copy_to_guest(0x1000, &input).unwrap();
 
         expected.copy_within(0..length - 17, 17);
-        memory.memmove(0x1011, 0x1000, (length - 17) as u32).unwrap();
+        memory
+            .memmove(0x1011, 0x1000, (length - 17) as u32)
+            .unwrap();
 
         let mut output = vec![0; length];
         memory.copy_from_guest(0x1000, &mut output).unwrap();
Diff in /Users/builder/clone/src/mem/sparse.rs:441:
         assert_eq!(output, expected);
 
         expected.copy_within(17..length, 0);
-        memory.memmove(0x1000, 0x1011, (length - 17) as u32).unwrap();
+        memory
+            .memmove(0x1000, 0x1011, (length - 17) as u32)
+            .unwrap();
         memory.copy_from_guest(0x1000, &mut output).unwrap();
         assert_eq!(output, expected);
     }
Diff in /Users/builder/clone/src/mem.rs:332:
                 return Self::new_sparse();
             }
             Err(error) => {
-                log!("Could not reserve contiguous guest memory; using sparse guest memory: {error}");
+                log!(
+                    "Could not reserve contiguous guest memory; using sparse guest memory: {error}"
+                );
                 return Self::new_sparse();
             }
         };
Diff in /Users/builder/clone/src/mem.rs:419:
     ///
     /// This API deliberately does not expose a borrowed guest-memory slice,
     /// so it works with both contiguous and non-contiguous guest pages.
-    pub fn copy_from_guest<const MUT: bool>(&self, addr: Ptr<std::ffi::c_void, MUT>, dest: &mut [u8]) -> Option<()> {
+    pub fn copy_from_guest<const MUT: bool>(
+        &self,
+        addr: Ptr<std::ffi::c_void, MUT>,
+        dest: &mut [u8],
+    ) -> Option<()> {
         if addr.to_bits() < self.null_segment_size {
             return None;
         }
Diff in /Users/builder/clone/src/mem.rs:600:
     /// space and does not overlap the protected null segment. This validates
     /// address arithmetic and the backing-store boundary; it is not a page
     /// protection or allocation-map check.
-    pub fn is_valid_guest_range<const MUT: bool>(&self, addr: Ptr<std::ffi::c_void, MUT>, size: GuestUSize) -> bool {
+    pub fn is_valid_guest_range<const MUT: bool>(
+        &self,
+        addr: Ptr<std::ffi::c_void, MUT>,
+        size: GuestUSize,
+    ) -> bool {
         let start = addr.to_bits();
         if start < self.null_segment_size {
             return false;
Diff in /Users/builder/clone/src/mem.rs:647:
         if size == 0 {
             return None;
         }
-        let input = unsafe {
-            std::slice::from_raw_parts((&value as *const T).cast::<u8>(), size as usize)
-        };
+        let input =
+            unsafe { std::slice::from_raw_parts((&value as *const T).cast::<u8>(), size as usize) };
         self.copy_to_guest(ptr.cast_void(), input)
     }
 
Diff in /Users/builder/clone/src/mem.rs:808:
 
         // VM allocations are always 0 initialized.
         // TODO: Can this be done with vm_advise/equivalents
-        self.fill_guest(ptr.cast(), allocation.size.get(), 0).unwrap();
+        self.fill_guest(ptr.cast(), allocation.size.get(), 0)
+            .unwrap();
 
         Ok(ptr)
     }
Diff in /Users/builder/clone/src/mem.rs:976:
 
         loop {
             let remaining = (u32::MAX as u64 + 1 - u64::from(cursor)) as usize;
-            assert!(remaining != 0, "Unterminated C string reaches end of guest address space");
+            assert!(
+                remaining != 0,
+                "Unterminated C string reaches end of guest address space"
+            );
             let count = remaining.min(CHUNK_SIZE);
             self.copy_from_guest(ConstVoidPtr::from_bits(cursor), &mut chunk[..count])
                 .unwrap_or_else(|| Self::null_check_fail(cursor, count as GuestUSize));
Diff in /Users/builder/clone/src/mem.rs:987:
                 return result;
             }
 
-            result.try_reserve(count).expect("C string allocation failed");
+            result
+                .try_reserve(count)
+                .expect("C string allocation failed");
             result.extend_from_slice(&chunk[..count]);
             cursor = cursor.checked_add(count as GuestUSize).unwrap_or_else(|| {
                 panic!("Unterminated C string reaches end of guest address space")
Diff in /Users/builder/clone/src/mem.rs:1013:
                 return None;
             }
             let count = remaining.min(CHUNK_SIZE);
-            self.copy_from_guest(crate::mem::ConstVoidPtr::from_bits(cursor), &mut chunk[..count])?;
+            self.copy_from_guest(
+                crate::mem::ConstVoidPtr::from_bits(cursor),
+                &mut chunk[..count],
+            )?;
             if let Some(end) = chunk[..count].iter().position(|byte| *byte == 0) {
                 result.try_reserve(end).ok()?;
                 result.extend_from_slice(&chunk[..end]);
Diff in /Users/builder/clone/src/mem.rs:1026:
     }
 
     /// Fallibly copy and decode a null-terminated guest C string as UTF-8.
-    pub fn try_cstr_at_utf8_owned<const MUT: bool>(
-        &self,
-        ptr: Ptr<u8, MUT>,
-    ) -> Option<String> {
+    pub fn try_cstr_at_utf8_owned<const MUT: bool>(&self, ptr: Ptr<u8, MUT>) -> Option<String> {
         String::from_utf8(self.try_cstr_at_owned(ptr)?).ok()
     }
 
Diff in /Users/builder/clone/src/mem.rs:1069:
 
         loop {
             let remaining_bytes = (u32::MAX as u64 + 1 - u64::from(cursor)) as usize;
-            assert!(remaining_bytes >= 4, "Unterminated wide string reaches end of guest address space");
+            assert!(
+                remaining_bytes >= 4,
+                "Unterminated wide string reaches end of guest address space"
+            );
             let count = (remaining_bytes / 4).min(CHUNK_UNITS);
             let byte_count = count * 4;
             self.copy_from_guest(ConstVoidPtr::from_bits(cursor), &mut chunk[..byte_count])
Diff in /Users/builder/clone/src/mem.rs:1087:
             if terminated {
                 return result;
             }
-            cursor = cursor.checked_add(byte_count as GuestUSize).unwrap_or_else(|| {
-                panic!("Unterminated wide string reaches end of guest address space")
-            });
+            cursor = cursor
+                .checked_add(byte_count as GuestUSize)
+                .unwrap_or_else(|| {
+                    panic!("Unterminated wide string reaches end of guest address space")
+                });
         }
     }
 
Diff in /Users/builder/clone/src/mem.rs:1153:
         let bits = u32::MAX;
         let const_ptr =
             unsafe { ConstPtr::<u8>::read_from_guest_bytes((&bits as *const u32).cast()) };
-        let mut_ptr =
-            unsafe { MutPtr::<u8>::read_from_guest_bytes((&bits as *const u32).cast()) };
+        let mut_ptr = unsafe { MutPtr::<u8>::read_from_guest_bytes((&bits as *const u32).cast()) };
 
         assert_eq!(const_ptr.to_bits(), u32::MAX);
         assert_eq!(mut_ptr.to_bits(), u32::MAX);
Diff in /Users/builder/clone/src/mem.rs:1161:
-        assert_eq!(std::mem::size_of::<ConstPtr<u8>>(), std::mem::size_of::<u32>());
-        assert_eq!(std::mem::size_of::<MutPtr<u8>>(), std::mem::size_of::<u32>());
+        assert_eq!(
+            std::mem::size_of::<ConstPtr<u8>>(),
+            std::mem::size_of::<u32>()
+        );
+        assert_eq!(
+            std::mem::size_of::<MutPtr<u8>>(),
+            std::mem::size_of::<u32>()
+        );
     }
 
     #[test]
Diff in /Users/builder/clone/src/mem.rs:1226:
         assert_eq!(mem.read(ptr), 0x1234_abcd);
 
         let mut bytes = [0; 4];
-        mem.copy_from_guest(ptr.cast_const().cast(), &mut bytes).unwrap();
+        mem.copy_from_guest(ptr.cast_const().cast(), &mut bytes)
+            .unwrap();
         assert_eq!(bytes, 0x1234_abcd_u32.to_ne_bytes());
     }
 
Diff in /Users/builder/clone/src/mem.rs:1252:
         mem.set_null_segment_size(PAGE_SIZE);
 
         let null_page: MutPtr<u32> = Ptr::from_bits(PAGE_SIZE - 2);
-        assert!(!mem.is_valid_guest_range(
-            null_page.cast_const().cast_void(),
-            guest_size_of::<u32>(),
-        ));
+        assert!(
+            !mem.is_valid_guest_range(null_page.cast_const().cast_void(), guest_size_of::<u32>(),)
+        );
         assert!(mem.try_read(null_page).is_none());
         assert!(mem.try_write(null_page, 0x1234_u32).is_none());
 
Diff in /Users/builder/clone/src/mem.rs:1302:
         mem.reserve(reserved_base, PAGE_SIZE);
 
         let mut reserved = [0xff; 8];
-        mem.copy_from_guest(
-            ConstVoidPtr::from_bits(reserved_base),
-            &mut reserved,
-        )
-        .unwrap();
+        mem.copy_from_guest(ConstVoidPtr::from_bits(reserved_base), &mut reserved)
+            .unwrap();
         assert_eq!(reserved, [0; 8]);
         if let MemoryBacking::Sparse(store) = &mem.backing {
             assert_eq!(store.allocated_page_count(), 0);
Diff in /Users/builder/clone/src/mem.rs:1315:
         }
 
         let allocation_base = reserved_base + PAGE_SIZE;
-        let allocation = mem
-            .vm_alloc(Some(allocation_base), PAGE_SIZE)
-            .unwrap();
+        let allocation = mem.vm_alloc(Some(allocation_base), PAGE_SIZE).unwrap();
         mem.write(allocation.cast(), 0xdec0_adde_u32);
 
         if let MemoryBacking::Sparse(store) = &mem.backing {
Diff in /Users/builder/clone/src/objc/classes.rs:1157:
         log!("objc_getClass: invalid class name string");
         return nil;
     };
-    env.objc.get_class(&name_str, false, &env.mem).unwrap_or_else(|| {
-        log!("objc_getClass: class \"{}\" is not registered", name_str);
-        nil
-    })
+    env.objc
+        .get_class(&name_str, false, &env.mem)
+        .unwrap_or_else(|| {
+            log!("objc_getClass: class \"{}\" is not registered", name_str);
+            nil
+        })
 }
 
 pub(super) fn objc_getMetaClass(env: &mut Environment, name: ConstPtr<u8>) -> Class {
Diff in /Users/builder/clone/src/objc/classes.rs:1191:
     if guest_name.is_null() {
         return Ptr::null();
     }
-    if env.mem.copy_to_guest(guest_name.cast(), name.as_bytes()).is_none()
-        || env.mem.try_write(guest_name + name.len() as GuestUSize, 0).is_none()
+    if env
+        .mem
+        .copy_to_guest(guest_name.cast(), name.as_bytes())
+        .is_none()
+        || env
+            .mem
+            .try_write(guest_name + name.len() as GuestUSize, 0)
+            .is_none()
     {
         env.mem.free(guest_name.cast());
         return Ptr::null();
Diff in /Users/builder/clone/src/objc/classes.rs:1289:
     let Some(element_count) = count.checked_add(1) else {
         return Ptr::null();
     };
-    let Some(allocation_size) =
-        element_count.checked_mul(guest_size_of::<objc_property_t>())
+    let Some(allocation_size) = element_count.checked_mul(guest_size_of::<objc_property_t>())
     else {
         return Ptr::null();
     };
Diff in /Users/builder/clone/src/objc/classes.rs:1446:
             function_name.push(' ');
             function_name.push_str(&selector_name);
             function_name.push(']');
-            IMP::Guest(env.dyld.create_guest_function(
-                &mut env.mem,
-                function_name.leak(),
-                host_imp,
-            ))
+            IMP::Guest(
+                env.dyld
+                    .create_guest_function(&mut env.mem, function_name.leak(), host_imp),
+            )
         }
         guest_imp => guest_imp,
     };
Diff in /Users/builder/clone/src/objc/classes.rs:1458:
 }
 
 /// Returns whether a class or metaclass responds to a selector.
-pub(super) fn class_respondsToSelector(
-    env: &mut Environment,
-    cls: Class,
-    name: SEL,
-) -> bool {
+pub(super) fn class_respondsToSelector(env: &mut Environment, cls: Class, name: SEL) -> bool {
     let mut class = cls;
     while class != nil {
         let Some(host_object) = env.objc.get_host_object(class) else {
Diff in /Users/builder/clone/src/objc/classes.rs:1513:
         return Ptr::null();
     };
     if !host_object.as_any().is::<ClassHostObject>() {
-        log!("class_getClassMethod: object {:?} is not a runtime class", cls);
+        log!(
+            "class_getClassMethod: object {:?} is not a runtime class",
+            cls
+        );
         return Ptr::null();
     }
     let metaclass = object_getClass(env, cls);
Diff in /Users/builder/clone/src/objc/classes.rs:1547:
                 );
                 return Ptr::null();
             }
-            if let Some(unimplemented) =
-                host_object.as_any().downcast_ref::<UnimplementedClass>()
-            {
+            if let Some(unimplemented) = host_object.as_any().downcast_ref::<UnimplementedClass>() {
                 panic!(
                     "class_getInstanceMethod: class \"{}\" ({:?}) is unimplemented",
                     unimplemented.name, class
Diff in /Users/builder/clone/src/objc/classes.rs:1630:
             }
             let mut bytes = types_string.into_bytes();
             bytes.push(0);
-            if env.mem.copy_to_guest(types_copy.cast_void(), &bytes).is_none() {
+            if env
+                .mem
+                .copy_to_guest(types_copy.cast_void(), &bytes)
+                .is_none()
+            {
                 env.mem.free(types_copy.cast_void());
                 log!("class_getInstanceMethod: unable to write host method type encoding");
                 return Ptr::null();
Diff in /Users/builder/clone/src/objc/classes.rs:1699:
         return Ptr::null();
     };
     let Some(class_info) = host_object.as_any().downcast_ref::<ClassHostObject>() else {
-        log!("class_copyMethodList: object {:?} is not a runtime class", cls);
+        log!(
+            "class_copyMethodList: object {:?} is not a runtime class",
+            cls
+        );
         return Ptr::null();
     };
 
Diff in /Users/builder/clone/src/objc/classes.rs:1706:
     let mut selectors = Vec::new();
-    if selectors.try_reserve_exact(class_info.methods.len()).is_err() {
+    if selectors
+        .try_reserve_exact(class_info.methods.len())
+        .is_err()
+    {
         log!("class_copyMethodList: unable to reserve selector list");
         return Ptr::null();
     }
Diff in /Users/builder/clone/src/objc/classes.rs:1725:
     let Some(element_count) = count.checked_add(1) else {
         return Ptr::null();
     };
-    let Some(allocation_size) =
-        element_count.checked_mul(guest_size_of::<MutPtr<method_t>>())
+    let Some(allocation_size) = element_count.checked_mul(guest_size_of::<MutPtr<method_t>>())
     else {
         return Ptr::null();
     };
Diff in /Users/builder/clone/src/objc/classes.rs:1794:
                                 return IMP::guest_null();
                             }
                         }
-                    },
+                    }
                 };
             }
             class = superclass;
Diff in /Users/builder/clone/src/objc/messages.rs:139:
         // objects so a host allocation failure cannot leave the class marked
         // as initializing without a corresponding state record.
         if env.objc.initializer_threads.try_reserve(1).is_err() {
-            log!("Could not reserve class initializer state for {:?}", receiver);
+            log!(
+                "Could not reserve class initializer state for {:?}",
+                receiver
+            );
             return;
         }
 
Diff in /Users/builder/clone/src/objc/messages.rs:277:
                 selector, class, orig_class
             ));
 
-        if let Some(class_info) = host_object.as_any().downcast_ref::<super::ClassHostObject>() {
+        if let Some(class_info) = host_object
+            .as_any()
+            .downcast_ref::<super::ClassHostObject>()
+        {
             let superclass = class_info.superclass;
             let name = &class_info.name;
 
Diff in /Users/builder/clone/src/objc/messages.rs:294:
             } else {
                 class = superclass;
             }
-        } else if let Some(unimplemented) =
-            host_object.as_any().downcast_ref::<super::UnimplementedClass>()
+        } else if let Some(unimplemented) = host_object
+            .as_any()
+            .downcast_ref::<super::UnimplementedClass>()
         {
             panic!(
                 "Class \"{}\" ({:?}) is unimplemented. Lookup to {} method \"{}\".",
Diff in /Users/builder/clone/src/objc/messages.rs:302:
                 unimplemented.name,
                 class,
-                if unimplemented.is_metaclass { "class" } else { "instance" },
+                if unimplemented.is_metaclass {
+                    "class"
+                } else {
+                    "instance"
+                },
                 selector.as_str(&env.mem),
             );
         } else if let Some(fake) = host_object.as_any().downcast_ref::<super::FakeClass>() {
Diff in /Users/builder/clone/src/objc/messages.rs:542:
     // Preserve r0 (the structure-result pointer); rewrite the super pointer
     // in r1 to the receiver expected by the method implementation.
     let mut reg_offset = 1;
-    crate::abi::write_next_arg(
-        &mut reg_offset,
-        env.cpu.regs_mut(),
-        &mut env.mem,
-        receiver,
-    );
+    crate::abi::write_next_arg(&mut reg_offset, env.cpu.regs_mut(), &mut env.mem, receiver);
 
     objc_msgSend_inner(
         env,
Diff in /Users/builder/clone/src/objc/messages.rs:653:
     // Provide type info for dynamic type checking.
     env.objc.message_type_info = Some(<(R, P) as MsgSendSuperSignature>::WithoutSuper::type_info());
     if R::SIZE_IN_MEM.is_some() {
-        (objc_msgSendSuper2_stret
-            as fn(&mut Environment, MutVoidPtr, ConstPtr<objc_super>, SEL))
+        (objc_msgSendSuper2_stret as fn(&mut Environment, MutVoidPtr, ConstPtr<objc_super>, SEL))
             .call_from_host(env, args)
     } else {
         (objc_msgSendSuper2 as fn(&mut Environment, ConstPtr<objc_super>, SEL))
Diff in /Users/builder/clone/src/objc/methods.rs:15:
     TYPE_UNDEF, TYPE_USHORT, TYPE_VOID,
 };
 use crate::abi::{CallFromGuest, DotDotDot, GuestArg, GuestFunction, GuestRet};
-use crate::mem::{
-    guest_size_of, ConstPtr, GuestUSize, Mem, MutPtr, Ptr, SafeRead, SafeWrite,
-};
+use crate::mem::{guest_size_of, ConstPtr, GuestUSize, Mem, MutPtr, Ptr, SafeRead, SafeWrite};
 use crate::objc::messages::{lookup_imp_for_class, maybe_initialize_class};
 use crate::Environment;
 use std::any::TypeId;
Diff in /Users/builder/clone/src/objc/methods.rs:456:
     }
 }
 
-
 /// Parse one Objective-C type encoding token, including nested aggregate types.
 fn parse_type_encoding(bytes: &[u8], cursor: &mut usize) -> Option<std::ops::Range<usize>> {
     let start = *cursor;
Diff in /Users/builder/clone/src/objc/methods.rs:463:
-    while matches!(bytes.get(*cursor), Some(b'r' | b'n' | b'N' | b'o' | b'O' | b'R' | b'V')) {
+    while matches!(
+        bytes.get(*cursor),
+        Some(b'r' | b'n' | b'N' | b'o' | b'O' | b'R' | b'V')
+    ) {
         *cursor += 1;
     }
     let token_start = *cursor;
Diff in /Users/builder/clone/src/objc/methods.rs:588:
         return Ptr::null();
     }
     if mem.copy_to_guest(result.cast(), bytes).is_none()
-        || mem.try_write(result + bytes.len() as GuestUSize, 0).is_none()
+        || mem
+            .try_write(result + bytes.len() as GuestUSize, 0)
+            .is_none()
     {
         mem.free(result.cast());
         return Ptr::null();
Diff in /Users/builder/clone/src/objc/methods.rs:612:
 }
 
 /// Returns the number of encoded arguments, including self and _cmd.
-pub(super) fn method_getNumberOfArguments(env: &mut Environment, method: ConstPtr<method_t>) -> u32 {
+pub(super) fn method_getNumberOfArguments(
+    env: &mut Environment,
+    method: ConstPtr<method_t>,
+) -> u32 {
     let Some(method) = env.mem.try_read(method) else {
         return 0;
     };
Diff in /Users/builder/clone/src/objc/methods.rs:708:
             .collect();
         assert_eq!(
             parsed,
-            vec![b"@".as_slice(), b":", b"[4i]", b"b3", b"@\"NSString\"", b"@?"]
+            vec![
+                b"@".as_slice(),
+                b":",
+                b"[4i]",
+                b"b3",
+                b"@\"NSString\"",
+                b"@?"
+            ]
         );
     }
 
Diff in /Users/builder/clone/src/objc/methods.rs:787:
     let Some(second_host) = env.objc.get_host_object(second_class) else {
         return;
     };
-    if !first_host.as_any().is::<ClassHostObject>()
-        || !second_host.as_any().is::<ClassHostObject>()
+    if !first_host.as_any().is::<ClassHostObject>() || !second_host.as_any().is::<ClassHostObject>()
     {
         log!("method_exchangeImplementations: Method owner is not a runtime class");
         return;
Diff in /Users/builder/clone/src/objc/methods.rs:862:
         }
     }
 
-    env.objc.cached_guest_functions.retain(|&(_, selector), _| {
-        selector != first_selector && selector != second_selector
-    });
+    env.objc
+        .cached_guest_functions
+        .retain(|&(_, selector), _| selector != first_selector && selector != second_selector);
 }
 
 /// Replaces the implementation represented by a Method returned from
Diff in /Users/builder/clone/src/objc/methods.rs:885:
         .objc
         .method_handles
         .iter()
-        .find_map(|(&(class, selector), &handle)| {
-            (handle == method).then_some((class, selector))
-        })
+        .find_map(|(&(class, selector), &handle)| (handle == method).then_some((class, selector)))
     else {
         log!(
             "method_setImplementation: Method {:?} is not a runtime-managed method",
Diff in /Users/builder/clone/src/objc/selectors.rs:108:
         if selector_name.is_null() {
             return None;
         }
-        if mem.copy_to_guest(selector_name.cast(), name.as_bytes()).is_none()
+        if mem
+            .copy_to_guest(selector_name.cast(), name.as_bytes())
+            .is_none()
             || mem
                 .try_write(selector_name + name.len() as GuestUSize, 0)
                 .is_none()
Diff in /Users/builder/clone/src/objc.rs:52:
 use crate::mem::{ConstPtr, MutPtr};
 use classes::{
     class_copyMethodList, class_copyPropertyList, class_getClassMethod, class_getInstanceMethod,
-    class_getInstanceSize, class_getName, class_isMetaClass, class_respondsToSelector,
-    objc_getMetaClass,
-    class_getMethodImplementation, class_getProperty, class_getSuperclass, class_replaceMethod,
-    objc_getClass, property_getAttributes, property_getName, ClassHostObject, FakeClass,
-    UnimplementedClass,
+    class_getInstanceSize, class_getMethodImplementation, class_getName, class_getProperty,
+    class_getSuperclass, class_isMetaClass, class_replaceMethod, class_respondsToSelector,
+    objc_getClass, objc_getMetaClass, property_getAttributes, property_getName, ClassHostObject,
+    FakeClass, UnimplementedClass,
 };
 pub(crate) use messages::objc_msgSend;
 use messages::{
::warning::Rust formatting check reported differences; continuing to compile and test
    Updating git repository `https://github.com/iDared32bit-emu/cmake-rs`
    Updating crates.io index
    Updating git repository `https://github.com/iDared32bit-emu/rust-sdl2`
    Updating git submodule `https://github.com/iDared32bit-emu/SDL.git`
 Downloading crates ...
  Downloaded cargo-platform v0.1.9
  Downloaded crypto-common v0.1.7
  Downloaded adler2 v2.0.1
  Downloaded ab_glyph_rasterizer v0.1.10
  Downloaded atty v0.2.14
  Downloaded thiserror v1.0.69
  Downloaded symphonia-codec-alac v0.6.0
  Downloaded ecb v0.1.2
  Downloaded equivalent v1.0.2
  Downloaded cfg-if v1.0.4
  Downloaded cpufeatures v0.2.17
  Downloaded cargo-license v0.5.1
  Downloaded arrayref v0.3.9
  Downloaded block-buffer v0.10.4
  Downloaded block-padding v0.3.3
  Downloaded clap_lex v0.2.4
  Downloaded heck v0.4.1
  Downloaded md-5 v0.10.6
  Downloaded generic-array v0.14.7
  Downloaded version_check v0.9.5
  Downloaded gl_generator v0.14.0
  Downloaded cbc v0.1.2
  Downloaded scopeguard v1.2.0
  Downloaded strsim v0.10.0
  Downloaded strict-num v0.1.1
  Downloaded lazy_static v1.5.0
  Downloaded subtle v2.6.1
  Downloaded proc-macro-error-attr v1.0.4
  Downloaded powerfmt v0.2.0
  Downloaded inout v0.1.4
  Downloaded windows-link v0.2.1
  Downloaded nibarchive v0.1.0
  Downloaded symphonia-codec-pcm v0.6.0
  Downloaded itoa v1.0.18
  Downloaded extended v0.1.0
  Downloaded symphonia-codec-adpcm v0.6.0
  Downloaded num-conv v0.2.2
  Downloaded ansi_term v0.12.1
  Downloaded bitflags v1.3.2
  Downloaded time-core v0.1.8
  Downloaded find-msvc-tools v0.1.9
  Downloaded cargo_metadata v0.15.4
  Downloaded cipher v0.4.4
  Downloaded getopts v0.2.24
  Downloaded csv-core v0.1.13
  Downloaded shlex v2.0.1
  Downloaded num-complex v0.4.6
  Downloaded proc-macro-error v1.0.4
  Downloaded sha1 v0.10.6
  Downloaded sha2 v0.10.9
  Downloaded simd-adler32 v0.3.9
  Downloaded symphonia v0.6.0
  Downloaded symphonia-codec-aac v0.6.0
  Downloaded camino v1.2.2
  Downloaded deranged v0.5.8
  Downloaded rusttype v0.9.3
  Downloaded arrayvec v0.7.8
  Downloaded hmac v0.12.1
  Downloaded hound v3.5.1
  Downloaded semver v1.0.28
  Downloaded version-compare v0.1.1
  Downloaded autocfg v1.5.1
  Downloaded bitflags v2.11.1
  Downloaded clap_derive v3.2.25
  Downloaded crc32fast v1.5.0
  Downloaded digest v0.10.7
  Downloaded anyhow v1.0.102
  Downloaded symphonia-format-riff v0.6.0
  Downloaded quote v1.0.45
  Downloaded time-macros v0.2.27
  Downloaded once_cell v1.21.4
  Downloaded symphonia-common v0.6.0
  Downloaded symphonia-format-caf v0.6.0
  Downloaded termcolor v1.4.1
  Downloaded thiserror-impl v1.0.69
  Downloaded os_str_bytes v6.6.1
  Downloaded indexmap v1.9.3
  Downloaded bytemuck v1.25.0
  Downloaded getrandom v0.4.2
  Downloaded smallvec v1.15.1
  Downloaded plist v1.9.0
  Downloaded serde_core v1.0.228
  Downloaded base64 v0.22.1
  Downloaded num-traits v0.2.19
  Downloaded proc-macro2 v1.0.106
  Downloaded zmij v1.0.21
  Downloaded ryu v1.0.23
  Downloaded symphonia-bundle-mp3 v0.6.0
  Downloaded byteorder v1.5.0
  Downloaded cc v1.2.63
  Downloaded log v0.4.30
  Downloaded miniz_oxide v0.8.9
  Downloaded corosensei v0.3.4
  Downloaded flate2 v1.1.9
  Downloaded serde v1.0.228
  Downloaded serde_derive v1.0.228
  Downloaded hashbrown v0.12.3
  Downloaded memchr v2.8.1
  Downloaded regex-lite v0.1.9
  Downloaded indexmap v2.14.0
  Downloaded aes v0.8.4
  Downloaded tiny-skia-path v0.11.4
  Downloaded symphonia-core v0.6.0
  Downloaded serde_json v1.0.150
  Downloaded hashbrown v0.17.1
  Downloaded owned_ttf_parser v0.15.2
  Downloaded toml v0.5.11
  Downloaded unicode-ident v1.0.24
  Downloaded symphonia-metadata v0.6.0
  Downloaded mach_object v0.1.17
  Downloaded symphonia-format-isomp4 v0.6.0
  Downloaded clap v3.2.25
  Downloaded quick-xml v0.39.4
  Downloaded textwrap v0.16.2
  Downloaded quick-xml v0.38.4
  Downloaded uuid v1.23.2
  Downloaded xml-rs v0.8.28
  Downloaded khronos_api v3.1.0
  Downloaded zip v0.6.6
  Downloaded typenum v1.20.1
  Downloaded libc v0.2.186
  Downloaded csv v1.4.0
  Downloaded ttf-parser v0.15.2
  Downloaded encoding_rs v0.8.35
  Downloaded syn v1.0.109
  Downloaded tiny-skia v0.11.4
  Downloaded time v0.3.47
  Downloaded unicode-width v0.2.2
  Downloaded syn v2.0.117
  Downloaded windows-sys v0.61.2
   Compiling version_check v0.9.5
   Compiling autocfg v1.5.1
   Compiling log v0.4.30
   Compiling proc-macro2 v1.0.106
   Compiling quote v1.0.45
   Compiling cfg-if v1.0.4
   Compiling unicode-ident v1.0.24
   Compiling find-msvc-tools v0.1.9
   Compiling shlex v2.0.1
   Compiling lazy_static v1.5.0
   Compiling bytemuck v1.25.0
   Compiling cc v1.2.63
   Compiling generic-array v0.14.7
   Compiling typenum v1.20.1
   Compiling num-traits v0.2.19
   Compiling serde_core v1.0.228
   Compiling libc v0.2.186
   Compiling bitflags v2.11.1
   Compiling smallvec v1.15.1
   Compiling itoa v1.0.18
   Compiling proc-macro-error-attr v1.0.4
   Compiling regex-lite v0.1.9
   Compiling serde v1.0.228
   Compiling syn v1.0.109
   Compiling crypto-common v0.1.7
   Compiling khronos_api v3.1.0
   Compiling syn v2.0.117
   Compiling num-complex v0.4.6
   Compiling cmake v0.1.54 (https://github.com/iDared32bit-emu/cmake-rs?branch=fix-iphone-build#f846b13c)
   Compiling proc-macro-error v1.0.4
   Compiling memchr v2.8.1
   Compiling thiserror v1.0.69
   Compiling zmij v1.0.21
   Compiling symphonia-core v0.6.0
   Compiling indexmap v1.9.3
   Compiling bitflags v1.3.2
   Compiling version-compare v0.1.1
   Compiling xml-rs v0.8.28
   Compiling serde_json v1.0.150
   Compiling camino v1.2.2
   Compiling sdl2-sys v0.37.0 (https://github.com/iDared32bit-emu/rust-sdl2?branch=touchhle-ios-host#5e984f48)
   Compiling gl_generator v0.14.0
   Compiling block-padding v0.3.3
   Compiling block-buffer v0.10.4
   Compiling anyhow v1.0.102
   Compiling heck v0.4.1
   Compiling os_str_bytes v6.6.1
   Compiling hashbrown v0.12.3
   Compiling subtle v2.6.1
   Compiling clap_lex v0.2.4
   Compiling digest v0.10.7
   Compiling atty v0.2.14
   Compiling symphonia-metadata v0.6.0
   Compiling inout v0.1.4
   Compiling serde_derive v1.0.228
   Compiling thiserror-impl v1.0.69
   Compiling symphonia-common v0.6.0
   Compiling semver v1.0.28
   Compiling csv-core v0.1.13
   Compiling powerfmt v0.2.0
   Compiling num-conv v0.2.2
   Compiling time-core v0.1.8
   Compiling ryu v1.0.23
   Compiling crc32fast v1.5.0
   Compiling unicode-width v0.2.2
   Compiling getrandom v0.4.2
   Compiling once_cell v1.21.4
   Compiling strsim v0.10.0
   Compiling termcolor v1.4.1
   Compiling textwrap v0.16.2
   Compiling getopts v0.2.24
   Compiling csv v1.4.0
   Compiling time-macros v0.2.27
   Compiling deranged v0.5.8
   Compiling clap_derive v3.2.25
   Compiling cipher v0.4.4
   Compiling cpufeatures v0.2.17
   Compiling ansi_term v0.12.1
   Compiling adler2 v2.0.1
   Compiling simd-adler32 v0.3.9
   Compiling miniz_oxide v0.8.9
   Compiling time v0.3.47
   Compiling touchHLE_gl_bindings v0.3.0 (/Users/builder/clone/src/gles/gl_bindings)
   Compiling cargo-platform v0.1.9
   Compiling toml v0.5.11
   Compiling clap v3.2.25
   Compiling cargo_metadata v0.15.4
   Compiling touchHLE_pvrt_decompress_wrapper v0.3.0 (/Users/builder/clone/src/image/pvrt_decompress_wrapper)
   Compiling touchHLE_mgba_wrapper v0.3.0 (/Users/builder/clone/src/cpu/mgba_wrapper)
   Compiling touchHLE_stb_image_wrapper v0.3.0 (/Users/builder/clone/src/image/stb_image_wrapper)
   Compiling corosensei v0.3.4
   Compiling byteorder v1.5.0
   Compiling strict-num v0.1.1
   Compiling arrayref v0.3.9
   Compiling sdl2 v0.37.0 (https://github.com/iDared32bit-emu/rust-sdl2?branch=touchhle-ios-host#5e984f48)
   Compiling touchHLE_version v0.3.0 (/Users/builder/clone/src/version)
   Compiling extended v0.1.0
   Compiling ttf-parser v0.15.2
   Compiling equivalent v1.0.2
   Compiling hashbrown v0.17.1
   Compiling symphonia-format-riff v0.6.0
   Compiling tiny-skia-path v0.11.4
   Compiling indexmap v2.14.0
   Compiling cargo-license v0.5.1
   Compiling owned_ttf_parser v0.15.2
   Compiling flate2 v1.1.9
   Compiling touchHLE v0.3.0 (/Users/builder/clone)
   Compiling quick-xml v0.39.4
   Compiling uuid v1.23.2
   Compiling symphonia-codec-aac v0.6.0
   Compiling symphonia-format-caf v0.6.0
   Compiling symphonia-format-isomp4 v0.6.0
   Compiling symphonia-codec-alac v0.6.0
   Compiling symphonia-codec-pcm v0.6.0
   Compiling symphonia-bundle-mp3 v0.6.0
   Compiling symphonia-codec-adpcm v0.6.0
   Compiling base64 v0.22.1
   Compiling ab_glyph_rasterizer v0.1.10
   Compiling arrayvec v0.7.8
   Compiling windows-link v0.2.1
   Compiling scopeguard v1.2.0
   Compiling rusttype v0.9.3
   Compiling tiny-skia v0.11.4
   Compiling symphonia v0.6.0
   Compiling plist v1.9.0
   Compiling windows-sys v0.61.2
   Compiling mach_object v0.1.17
   Compiling zip v0.6.6
   Compiling quick-xml v0.38.4
   Compiling aes v0.8.4
   Compiling sha2 v0.10.9
   Compiling sha1 v0.10.6
   Compiling cbc v0.1.2
   Compiling ecb v0.1.2
   Compiling hmac v0.12.1
   Compiling md-5 v0.10.6
   Compiling encoding_rs v0.8.35
   Compiling hound v3.5.1
   Compiling nibarchive v0.1.0
warning: unused import: `MutPtr`
  --> src/abi.rs:15:59
   |
15 | use crate::mem::{ConstPtr, ConstVoidPtr, GuestUSize, Mem, MutPtr, MutVoidPtr, Ptr, SafeRead, SafeWrite};
   |                                                           ^^^^^^
   |
   = note: `#[warn(unused_imports)]` (part of `#[warn(unused)]`) on by default

warning: unused import: `AddrParseError`
  --> src/libc/arpa/inet.rs:15:16
   |
15 | use std::net::{AddrParseError, Ipv4Addr};
   |                ^^^^^^^^^^^^^^

warning: unused import: `crate::libc::string::strlen`
  --> src/libc/stdlib.rs:15:5
   |
15 | use crate::libc::string::strlen;
   |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: unnecessary parentheses around method argument
   --> src/libc/stdlib.rs:465:55
    |
465 |     if !endptr.is_null() && env.mem.try_write(endptr, (nptr + length)).is_none() {
    |                                                       ^             ^
    |
    = note: `#[warn(unused_parens)]` (part of `#[warn(unused)]`) on by default
help: remove these parentheses
    |
465 -     if !endptr.is_null() && env.mem.try_write(endptr, (nptr + length)).is_none() {
465 +     if !endptr.is_null() && env.mem.try_write(endptr, nptr + length).is_none() {
    |

warning: unused import: `EBADF`
  --> src/libc/sys/mman.rs:11:48
   |
11 | use crate::libc::errno::{get_errno, set_errno, EBADF, EFAULT, EIO, EINVAL, ENOMEM, ENOTSUP};
   |                                                ^^^^^

warning: unused import: `std::io::Read`
  --> src/environment/app_picker.rs:47:5
   |
47 | use std::io::Read;
   |     ^^^^^^^^^^^^^

warning: unused import: `std::io::Write`
  --> src/frameworks/foundation/ns_string.rs:39:5
   |
39 | use std::io::Write;
   |     ^^^^^^^^^^^^^^

warning: variable does not need to be mutable
    --> src/environment/app_picker.rs:1146:17
     |
1146 |             let mut host_obj = env.objc.borrow_mut::<AppPickerDelegateHostObject>(delegate);
     |                 ----^^^^^^^^
     |                 |
     |                 help: remove this `mut`
     |
     = note: `#[warn(unused_mut)]` (part of `#[warn(unused)]`) on by default

warning: variable does not need to be mutable
    --> src/environment/app_picker.rs:1157:17
     |
1157 |             let mut host_obj = env.objc.borrow_mut::<AppPickerDelegateHostObject>(delegate);
     |                 ----^^^^^^^^
     |                 |
     |                 help: remove this `mut`

warning: variable does not need to be mutable
    --> src/environment/app_picker.rs:1170:17
     |
1170 |             let mut host_obj = env.objc.borrow_mut::<AppPickerDelegateHostObject>(delegate);
     |                 ----^^^^^^^^
     |                 |
     |                 help: remove this `mut`

warning: variable does not need to be mutable
    --> src/environment/app_picker.rs:1183:25
     |
1183 |                     let mut host_obj = env.objc.borrow_mut::<AppPickerDelegateHostObject>(delegate);
     |                         ----^^^^^^^^
     |                         |
     |                         help: remove this `mut`

warning: variable does not need to be mutable
    --> src/environment/app_picker.rs:1199:25
     |
1199 |                     let mut host_obj = env.objc.borrow_mut::<AppPickerDelegateHostObject>(delegate);
     |                         ----^^^^^^^^
     |                         |
     |                         help: remove this `mut`

warning: variable does not need to be mutable
    --> src/environment/app_picker.rs:1216:33
     |
1216 | ...                   let mut host_obj = env.objc.borrow_mut::<AppPickerDelegateHostObject>(delegate);
     |                           ----^^^^^^^^
     |                           |
     |                           help: remove this `mut`

warning: unused variable: `len`
    --> src/frameworks/foundation/ns_string.rs:1015:9
     |
1015 |     let len: GuestUSize = guest_size_of::<unichar>() * utf16.len() as GuestUSize;
     |         ^^^ help: if this is intentional, prefix it with an underscore: `_len`
     |
     = note: `#[warn(unused_variables)]` (part of `#[warn(unused)]`) on by default

warning: variable does not need to be mutable
   --> src/libc/dirent.rs:182:13
    |
182 |         let mut dirent = dirent {
    |             ----^^^^^^
    |             |
    |             help: remove this `mut`

warning: value assigned to `read_error` is never read
   --> src/libc/glob.rs:131:26
    |
131 |     let mut read_error = 0;
    |                          ^ this value is reassigned later and never used
...
170 |                 env.mem.free(path.cast()); set_errno(env, ENOMEM); read_error = ENOMEM; break;
    |                                                                    ------------------- `read_error` is overwritten here before the previous value is read
    |
    = note: `#[warn(unused_assignments)]` (part of `#[warn(unused)]`) on by default

warning: unused variable: `files`
    --> src/libc/posix_io.rs:1135:9
     |
1135 |     let files = &mut env.libc_state.posix_io.files;
     |         ^^^^^ help: if this is intentional, prefix it with an underscore: `_files`

warning: variable does not need to be mutable
   --> src/objc/methods.rs:839:13
    |
839 |         let mut class = env.objc.borrow_mut::<ClassHostObject>(first_class);
    |             ----^^^^^
    |             |
    |             help: remove this `mut`

warning: method `set_len` is never used
   --> src/fs.rs:432:12
    |
388 | impl GuestFile {
    | -------------- method in this implementation
...
432 |     pub fn set_len(&self, len: u64) -> std::io::Result<()> {
    |            ^^^^^^^
    |
    = note: `#[warn(dead_code)]` (part of `#[warn(unused)]`) on by default

warning: function `assert_sockaddr_len` is never used
   --> src/libc/sys/socket.rs:420:4
    |
420 | fn assert_sockaddr_len(address_len: socklen_t) {
    |    ^^^^^^^^^^^^^^^^^^^

warning: multiple methods are never used
    --> src/mem.rs:390:12
     |
 304 | impl Mem {
     | -------- methods in this implementation
...
 390 |     pub fn null_segment_size(&self) -> VAddr {
     |            ^^^^^^^^^^^^^^^^^
...
 394 |     fn bytes(&self) -> &Bytes {
     |        ^^^^^
...
 402 |     fn bytes_mut(&mut self) -> &mut Bytes {
     |        ^^^^^^^^^
...
 512 |     pub fn bytes_at<const MUT: bool>(&self, ptr: Ptr<u8, MUT>, count: GuestUSize) -> &[u8] {
     |            ^^^^^^^^
...
 523 |     pub fn unchecked_bytes_at<const MUT: bool>(
     |            ^^^^^^^^^^^^^^^^^^
...
 537 |     pub fn bytes_at_mut(&mut self, ptr: MutPtr<u8>, count: GuestUSize) -> &mut [u8] {
     |            ^^^^^^^^^^^^
...
 557 |     pub fn ptr_at<T, const MUT: bool>(&self, ptr: Ptr<T, MUT>, count: GuestUSize) -> *const T
     |            ^^^^^^
...
 569 |     pub fn unchecked_ptr_at<T, const MUT: bool>(
     |            ^^^^^^^^^^^^^^^^
...
 591 |     pub fn ptr_at_mut<T>(&mut self, ptr: MutPtr<T>, count: GuestUSize) -> *mut T
     |            ^^^^^^^^^^
...
1047 |     pub fn cstr_at<const MUT: bool>(&self, ptr: Ptr<u8, MUT>) -> &[u8] {
     |            ^^^^^^^
...
1058 |     pub fn cstr_at_utf8<const MUT: bool>(&self, ptr: Ptr<u8, MUT>) -> Result<&str, &[u8]> {
     |            ^^^^^^^^^^^^

warning: calls to `std::mem::drop` with a reference instead of an owned value does nothing
    --> src/environment/app_picker.rs:1141:9
     |
1141 |         drop(host_obj);
     |         ^^^^^--------^
     |              |
     |              argument has type `&mut AppPickerDelegateHostObject`
     |
     = note: `#[warn(dropping_references)]` on by default
help: use `let _ = ...` to ignore the expression or result
     |
1141 -         drop(host_obj);
1141 +         let _ = host_obj;
     |

warning: calls to `std::mem::drop` with a reference instead of an owned value does nothing
    --> src/environment/app_picker.rs:1151:13
     |
1151 |             drop(host_obj);
     |             ^^^^^--------^
     |                  |
     |                  argument has type `&mut AppPickerDelegateHostObject`
     |
help: use `let _ = ...` to ignore the expression or result
     |
1151 -             drop(host_obj);
1151 +             let _ = host_obj;
     |

warning: calls to `std::mem::drop` with a reference instead of an owned value does nothing
    --> src/environment/app_picker.rs:1187:21
     |
1187 |                     drop(host_obj);
     |                     ^^^^^--------^
     |                          |
     |                          argument has type `&mut AppPickerDelegateHostObject`
     |
help: use `let _ = ...` to ignore the expression or result
     |
1187 -                     drop(host_obj);
1187 +                     let _ = host_obj;
     |

warning: calls to `std::mem::drop` with a reference instead of an owned value does nothing
    --> src/environment/app_picker.rs:1203:21
     |
1203 |                     drop(host_obj);
     |                     ^^^^^--------^
     |                          |
     |                          argument has type `&mut AppPickerDelegateHostObject`
     |
help: use `let _ = ...` to ignore the expression or result
     |
1203 -                     drop(host_obj);
1203 +                     let _ = host_obj;
     |

warning: calls to `std::mem::drop` with a reference instead of an owned value does nothing
    --> src/environment/app_picker.rs:1219:29
     |
1219 | ...                   drop(host_obj);
     |                       ^^^^^--------^
     |                            |
     |                            argument has type `&mut AppPickerDelegateHostObject`
     |
help: use `let _ = ...` to ignore the expression or result
     |
1219 -                             drop(host_obj);
1219 +                             let _ = host_obj;
     |

warning: `touchHLE` (lib test) generated 26 warnings (run `cargo fix --lib -p touchHLE --tests` to apply 15 suggestions)
warning: unused dependency `cmake`
  --> Cargo.toml:99:1
   |
99 | cmake = { workspace = true }
   | ^^^^^^^^^^^^^^^^^^^^^^^^^^^^
   |
   = note: `cargo::unused_dependencies` is set to `warn` by default
help: consider removing the dependency on `cmake`
warning: unused dependency `gl_generator`
   --> Cargo.toml:100:1
    |
100 | gl_generator = { workspace = true }
    | ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
    |
help: consider removing the dependency on `gl_generator`
warning: `touchHLE` (manifest) generated 2 warnings
    Finished `test` profile [unoptimized + debuginfo] target(s) in 1m 40s
     Running unittests src/lib.rs (target/debug/build/touchHLE/b8281ff1f3920d03/out/touchHLE-b8281ff1f3920d03)

running 184 tests
test abi::abi_argument_layout_tests::double_word_arguments_start_at_even_word_offsets ... ok
test abi::abi_argument_layout_tests::guest_stack_frame_slots_reject_stack_underflow ... ok
test abi::abi_argument_layout_tests::outgoing_stack_area_preserves_eight_byte_sp_alignment ... ok
test abi::abi_argument_layout_tests::stack_word_pointer_rejects_guest_address_overflow ... ok
test abi::abi_argument_layout_tests::struct_return_buffer_alignment_rejects_size_overflow ... ok
test audio::tests::file_types ... ok
test abi::abi_argument_layout_tests::argument_layout_accounts_for_alignment_padding ... FAILED
test audio::tests::compressed_packets ... ok
test abi::abi_argument_layout_tests::extending_guest_stack_detects_underflow_without_wrapping ... ok
test audio::tests::wav_24_bit_is_read_as_16_bit ... ok
test cpu::tests::keeps_armv5_flag_semantics ... FAILED
test cpu::tests::runs_basic_arm_program ... FAILED
test cpu::tests::bkpt_halts_execution ... FAILED
test cpu::tests::interworks_between_arm_and_thumb ... FAILED
test cpu::tests::honours_fpscr_controls ... FAILED
test cpu::tests::callback_data_access ... FAILED
test cpu::tests::runs_neon ... FAILED
test cpu::tests::runs_thumb2_program ... FAILED
test cpu::tests::runs_vfpv3 ... FAILED
test cpu::tests::thumb_neg_overflow_and_unaligned_ldrsh ... FAILED
test cpu::tests::svc_stops_block_translation_before_undecodable_data ... FAILED
test cpu::tests::unpredictable_forms_are_defined ... FAILED
test cpu::tests::undefined_instruction_halts_execution ... FAILED
test cpu::tests::runs_vfpv4 ... FAILED
test dyld::dylib_list::tests::no_duplicate_constants ... ok
test environment::app_picker::tests::quick_option_args_from_values ... ok
test dyld::dylib_list::tests::no_duplicate_classes ... ok
test dyld::dylib_list::tests::no_duplicate_functions ... ok
test environment::dylib_sorting_tests::test_cycle ... ok
test environment::dylib_sorting_tests::test_complex_dependency_graph ... ok
test environment::dylib_sorting_tests::test_diamond_dependencies ... ok
test environment::dylib_sorting_tests::test_linear_dependencies ... ok
test environment::dylib_sorting_tests::test_self_dependency ... ok
test environment::dylib_sorting_tests::test_no_dependencies ... ok
test environment::dylib_sorting_tests::test_single_bin ... ok
test environment::dylib_sorting_tests::test_with_external_dependencies ... ok
test frameworks::audio_toolbox::audio_components::safe_write_tests::packed_audio_component_records_are_safe_to_write ... ok
test environment::dylib_sorting_tests::test_with_isolated_nodes ... ok
test frameworks::audio_toolbox::audio_file::safe_write_tests::packed_audio_file_records_are_safe_to_write ... ok
test frameworks::audio_toolbox::audio_queue::safe_write_tests::packed_audio_queue_records_are_safe_to_write ... ok
test frameworks::audio_toolbox::audio_unit::safe_write_tests::packed_audio_buffer_lists_are_safe_to_write ... ok
test environment::app_picker::cache::tests::saved_and_loaded_exactly ... ok
test frameworks::audio_toolbox::extended_audio_file::safe_write_tests::packed_extended_audio_file_handle_is_safe_to_write ... ok
test frameworks::core_animation::animation::tests::transform_components_round_trip ... ok
test frameworks::core_animation::animation::tests::unwrap_angle_takes_shortest_way ... ok
test frameworks::core_animation::ca_media_timing_function::tests::test_ease_in_ease_out_solve_for_input ... ok
test frameworks::core_animation::ca_media_timing_function::tests::test_linear_solve_for_input ... ok
test frameworks::core_animation::ca_media_timing_function::tests::test_solve_for_input_out_of_range ... ok
test frameworks::core_animation::ca_transform_3d::safe_write_tests::packed_3d_transform_is_safe_to_write ... ok
test frameworks::core_animation::ca_transform_3d::tests::affine_round_trip ... ok
test frameworks::core_animation::ca_transform_3d::tests::rotation_matches_affine ... ok
test frameworks::core_animation::ca_transform_3d::tests::translate_then_scale ... ok
test frameworks::core_animation::composition::tests::flip_turn_in_perspective ... ok
test frameworks::core_foundation::time::safe_write_tests::packed_cf_calendar_records_are_safe_to_write ... ok
test frameworks::core_foundation::time::tests::test_add_gregorian_units ... ok
test frameworks::core_foundation::time::tests::test_difference_as_gregorian_units ... ok
test frameworks::core_foundation::time::tests::test_gregorian_date_to_absolute_time ... ok
test frameworks::core_graphics::cg_affine_transform::safe_write_tests::packed_affine_transform_is_safe_to_write ... ok
test frameworks::core_graphics::cg_geometry::tests::parse_with_or_without_spaces ... ok
test frameworks::core_graphics::cg_bitmap_context::test_iter_transformed_pixels ... ok
test frameworks::foundation::ns_calendar::test_civil_days ... ok
test frameworks::foundation::ns_date_formatter::tests::test_format_date ... ok
test frameworks::foundation::ns_decimal_number::tests::compare ... ok
test frameworks::foundation::ns_decimal_number::tests::parse_and_text ... ok
test frameworks::foundation::ns_index_set::tests::add_merges_overlapping_and_adjacent_ranges ... ok
test frameworks::foundation::ns_index_set::tests::neighbours ... ok
test frameworks::foundation::ns_index_set::tests::remove_splits_ranges ... ok
test frameworks::foundation::ns_string::ns_string_tests::linerange_tests ... ok
test frameworks::foundation::ns_string::path_algorithms::tests::test_split_last_path_component ... ok
test frameworks::foundation::ns_string::path_algorithms::tests::test_split_path_components ... ok
test frameworks::foundation::ns_string::path_algorithms::tests::test_split_path_extension ... ok
test frameworks::foundation::ns_string::path_algorithms::tests::test_string_by_appending_path_component ... ok
test frameworks::opengles::gles_guest::client_array_span_tests::packed_arrays_include_all_elements_before_first ... ok
test frameworks::opengles::gles_guest::client_array_span_tests::rejects_invalid_ranges_and_types ... ok
test frameworks::foundation::ns_url::tests::test_resolve_url_reference ... ok
test frameworks::opengles::gles_guest::client_array_span_tests::strided_arrays_include_final_element_payload ... ok
test frameworks::opengles::gles_guest::client_index_tests::finds_maximum_unsigned_byte_index ... ok
test frameworks::opengles::gles_guest::client_index_tests::finds_maximum_unsigned_short_index ... ok
test environment::dylib_sorting_tests::libstdcxx_static_initializers::trace_libstdcxx_static_initializers ... FAILED
test frameworks::opengles::gles_guest::client_index_tests::rejects_invalid_index_formats_and_empty_data ... ok
test environment::app_picker::cache::tests::changed_and_removed_games ... ok
test frameworks::opengles::gles_guest::element_buffer_range_tests::accepts_ranges_inside_buffer ... ok
test frameworks::opengles::gles_guest::element_buffer_range_tests::rejects_out_of_bounds_and_overflowing_ranges ... ok
test frameworks::opengles::gles_guest::pixel_transfer_size_tests::accounts_for_unpack_and_pack_row_alignment ... ok
test frameworks::opengles::gles_guest::pixel_transfer_size_tests::handles_packed_pixels_and_empty_images ... ok
test frameworks::opengles::gles_guest::pixel_transfer_size_tests::rejects_unsupported_formats_and_alignment ... ok
test environment::app_picker::cache::tests::crashed_until_played_without_a_crash ... ok
test frameworks::uikit::ui_view::ui_web_view::html::tests::centered_and_unclosed_paragraphs ... ok
test frameworks::uikit::ui_view::ui_web_view::html::tests::breaks_lists_and_skipped_content ... ok
test frameworks::uikit::ui_view::ui_web_view::html::tests::justified ... ok
test frameworks::uikit::ui_view::ui_web_view::html::tests::styles_and_links ... ok
test frameworks::uikit::ui_view::ui_web_view::html::tests::tables ... ok
test frameworks::uikit::ui_view::ui_web_view::html::tests::text_starting_with_a_multibyte_character ... ok
test frameworks::uikit::ui_view::ui_web_view::html::tests::css ... ok
test frameworks::uikit::ui_view::ui_web_view::html::tests::wraps_and_collapses_spaces ... ok
test libc::cxxabi::guard_tests::arm_guard_abort_preserves_all_guard_bits ... ok
test libc::cxxabi::guard_tests::arm_guard_release_sets_only_the_initialized_bit ... ok
test libc::cxxabi::guard_tests::arm_guard_uses_bit_zero_as_initialized_flag ... ok
test libc::dirent::safe_write_tests::directory_names_are_bounded_and_nul_terminated ... ok
test libc::dirent::safe_write_tests::guest_directory_records_use_fixed_width_safe_layouts ... ok
test libc::mach::arm::thread_act::safe_write_tests::packed_arm_thread_state_is_safe_to_write ... ok
test libc::mach::host::safe_write_tests::packed_vm_statistics_is_safe_to_write ... ok
test libc::mach::thread_info::safe_write_tests::packed_thread_info_records_are_safe_to_write ... ok
test libc::mach::time::safe_write_tests::packed_mach_timebase_info_is_safe_to_write ... ok
test libc::fnmatch::fnmatch_tests::fnmatch_inner_tests ... ok
test libc::mach::time_value::safe_write_tests::packed_time_value_is_safe_to_write ... ok
test libc::netdb::safe_write_tests::packed_name_service_records_are_safe_to_write ... ok
test libc::posix_io::pipe::tests::full_and_broken ... ok
test libc::posix_io::pipe::tests::read_write_and_close ... ok
test libc::posix_io::statvfs::safe_write_tests::packed_statvfs_record_is_safe_to_write ... ok
test libc::pthread::cond::safe_write_tests::timespec_deadline_rejects_invalid_values_without_panicking ... ok
test libc::pthread::cond::safe_write_tests::condition_variable_matches_32bit_darwin_layout ... ok
test libc::posix_io::stat::safe_write_tests::packed_stat_record_is_safe_to_write ... FAILED
test libc::pthread::mutex::safe_write_tests::mutex_records_match_32bit_darwin_layout ... ok
test libc::pthread::once::abi_tests::once_control_matches_32bit_darwin_layout ... ok
test libc::pthread::thread::abi_tests::pthread_abi_records_match_32bit_darwin_layout ... ok
test libc::setjmp::safe_write_tests::packed_jump_buffer_is_safe_to_write ... ok
test libc::stdio::safe_write_tests::opaque_guest_file_record_has_fixed_safe_layout ... ok
test libc::sys::mount::safe_write_tests::packed_statfs_is_safe_to_write ... ok
test libc::sys::socket::safe_write_tests::packed_fd_set_is_safe_to_write ... ok
test libc::sys::timeb::safe_write_tests::packed_timeb_is_safe_to_write ... ok
test libc::sys::utsname::safe_write_tests::packed_utsname_is_safe_to_write ... ok
test libc::time::safe_write_tests::packed_time_abi_records_are_safe_to_write ... ok
test libc::time::test_calendar_date_to_timestamp ... ok
test libc::time::test_calendar_date_to_timestamp_known_dates ... ok
test libc::time::test_timestamp_to_calendar_date ... ok
test licenses::test_external_files_license_text ... ok
test log::test_module_name ... ok
test log::test_public_names ... ok
test mem::allocator::allocation_size_tests::heap_alignment_rejects_overflow ... ok
test licenses::test_rust_dependency_licenses_covered ... ok
test mem::allocator::allocation_size_tests::heap_creation_and_growth_survive_unavailable_initial_chunk ... ok
test mem::allocator::allocation_size_tests::vm_allocation_rejects_zero_and_rounding_overflow ... ok
test mem::allocator::allocation_size_tests::heap_growth_returns_none_when_guest_vm_space_is_exhausted ... FAILED
test mem::allocator::chunk_tests::deallocate_final_guest_page_without_wrapping_adjacency ... ok
test mem::allocator::chunk_tests::contains ... ok
test mem::allocator::chunk_tests::difference ... ok
test mem::allocator::chunk_tests::merge ... ok
test mem::allocator::chunk_tests::merge_chunks_at_top_of_guest_address_space ... ok
test mem::allocator::chunk_tests::trisect ... ok
test mem::safe_read_tests::bool_decoder_normalizes_every_possible_guest_byte ... ok
test mem::safe_read_tests::guest_pointer_decoder_accepts_the_full_32_bit_address_range ... ok
test mem::allocator::chunk_tests::merge_non_adjacent - should panic ... ok
test licenses::test_internal_files_license_text ... ok
test mem::safe_read_tests::integer_and_float_decoders_preserve_all_bit_patterns ... ok
test mem::safe_read_tests::safe_write_types_have_no_padding_bytes ... ok
test mem::sparse::tests::copy_round_trips_across_page_boundary ... ok
test mem::sparse::tests::final_guest_byte_is_addressable_but_wrapping_ranges_are_rejected ... ok
test mem::sparse::tests::memmove_rejects_wrapping_ranges_without_mutating_destination ... ok
test mem::sparse::tests::missing_pages_read_as_zero_without_allocation ... ok
test mem::sparse::tests::preallocated_copy_rejects_nonzero_writes_to_missing_pages - should panic ... ok
test mem::sparse::tests::preallocated_copy_updates_existing_pages_and_skips_zero_only_pages ... ok
test mem::sparse::tests::partial_zero_fill_preserves_neighboring_bytes_in_sparse_page ... ok
test mem::sparse::tests::typed_access_rejects_ranges_past_the_guest_address_space ... ok
test mem::sparse::tests::typed_bool_reads_normalize_noncanonical_guest_values ... ok
test mem::sparse::tests::overlapping_memmove_matches_c_semantics_across_multiple_chunks ... ok
test mem::sparse::tests::zero_length_memmove_at_final_guest_byte_is_a_noop ... ok
test mem::sparse::tests::typed_reads_and_writes_support_unaligned_cross_page_values ... ok
test mem::sparse_backing_tests::fallible_borrowed_slice_accessors_do_not_panic_in_sparse_mode ... ok
test mem::sparse_backing_tests::allocation_helpers_return_null_when_guest_heap_is_exhausted ... ok
test mem::sparse_backing_tests::fallible_typed_access_rejects_invalid_guest_ranges_without_panicking ... ok
test mem::sparse::tests::zero_writes_do_not_allocate_and_zeroing_releases_pages ... ok
test mem::sparse_backing_tests::sparse_allocation_helpers_write_guest_values_and_c_strings ... FAILED
test mem::sparse_backing_tests::runtime_memory_supports_guest_reads_and_writes ... ok
test mem::sparse_backing_tests::sparse_mem_c_strings_can_cross_page_boundaries ... ok
test mem::sparse_backing_tests::sparse_mem_normalizes_noncanonical_guest_bool_values ... ok
test mem::sparse_backing_tests::sparse_mem_preserves_null_segment_checks ... ok
test mem::sparse_backing_tests::sparse_mem_reads_and_writes_unaligned_scalars_across_pages ... ok
test mem::sparse_backing_tests::sparse_memmove_overwrites_existing_destination_with_zeroes ... ok
test mem::sparse_backing_tests::sparse_memmove_and_heap_zeroing_use_sparse_pages ... ok
test mem::sparse_backing_tests::sparse_vm_reservations_and_free_preserve_zero_backing ... ok
test objc::export_tests::exports_objc_msg_send_super2_stret ... ok
test mem::sparse_backing_tests::sparse_wide_strings_can_cross_page_boundaries ... ok
test objc::methods::type_encoding_tests::host_method_encodings_include_implicit_receiver_and_selector ... ok
test mem::sparse_backing_tests::sparse_memmove_wrapper_preserves_large_overlapping_ranges ... ok
test objc::methods::type_encoding_tests::parses_arrays_bitfields_objects_and_blocks ... ok
test objc::methods::type_encoding_tests::parses_basic_method_signature_and_offsets ... ok
test objc::methods::type_encoding_tests::parses_qualified_pointer_and_nested_aggregate_types ... ok
test objc::methods::type_encoding_tests::rejects_truncated_nested_types ... ok
test paths::test_move_into_empty_dir ... ok
test libc::sys::socket::tests::sockets_work_as_in_airplane_mode_without_network_access ... ok
test libc::sys::socket::tests::connect_failure_is_reported_to_the_app ... ok
test frameworks::core_foundation::time::tests::test_days_from_date ... ok
test frameworks::foundation::ns_character_set::tests::unicode_category_sets ... ok

failures:

---- abi::abi_argument_layout_tests::argument_layout_accounts_for_alignment_padding stdout ----

thread 'abi::abi_argument_layout_tests::argument_layout_accounts_for_alignment_padding' (33192) panicked at src/abi.rs:876:9:
assertion `left == right` failed
  left: 1
 right: 2
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace

---- cpu::tests::keeps_armv5_flag_semantics stdout ----

thread 'cpu::tests::keeps_armv5_flag_semantics' (33206) panicked at src/cpu.rs:451:22:
Expected an SVC halt, got Normal

---- cpu::tests::runs_basic_arm_program stdout ----

thread 'cpu::tests::runs_basic_arm_program' (33207) panicked at src/cpu.rs:342:9:
assertion `left == right` failed
  left: 0
 right: 42

---- cpu::tests::bkpt_halts_execution stdout ----

thread 'cpu::tests::bkpt_halts_execution' (33202) panicked at src/cpu.rs:404:9:
assertion `left == right` failed
  left: 4136
 right: 4096

---- cpu::tests::interworks_between_arm_and_thumb stdout ----

thread 'cpu::tests::interworks_between_arm_and_thumb' (33205) panicked at src/cpu.rs:451:22:
Expected an SVC halt, got Normal

---- cpu::tests::honours_fpscr_controls stdout ----

thread 'cpu::tests::honours_fpscr_controls' (33204) panicked at src/cpu.rs:451:22:
Expected an SVC halt, got Normal

---- cpu::tests::callback_data_access stdout ----

thread 'cpu::tests::callback_data_access' (33203) panicked at src/mem.rs:632:13:
Invalid guest read at 0x0 (0x4 bytes)

thread 'cpu::tests::callback_data_access' (33203) panicked at src/mem.rs:632:13:
Invalid guest read at 0x0 (0x4 bytes)

thread 'cpu::tests::callback_data_access' (33203) panicked at src/cpu.rs:451:22:
Expected an SVC halt, got Error(MemoryError)

---- cpu::tests::runs_neon stdout ----

thread 'cpu::tests::runs_neon' (33208) panicked at src/cpu.rs:451:22:
Expected an SVC halt, got Normal

---- cpu::tests::runs_thumb2_program stdout ----

thread 'cpu::tests::runs_thumb2_program' (33209) panicked at src/cpu.rs:451:22:
Expected an SVC halt, got Normal

---- cpu::tests::runs_vfpv3 stdout ----

thread 'cpu::tests::runs_vfpv3' (33210) panicked at src/cpu.rs:451:22:
Expected an SVC halt, got Normal

---- cpu::tests::thumb_neg_overflow_and_unaligned_ldrsh stdout ----

thread 'cpu::tests::thumb_neg_overflow_and_unaligned_ldrsh' (33213) panicked at src/cpu.rs:451:22:
Expected an SVC halt, got Normal

---- cpu::tests::svc_stops_block_translation_before_undecodable_data stdout ----

thread 'cpu::tests::svc_stops_block_translation_before_undecodable_data' (33212) panicked at src/cpu.rs:379:9:
assertion `left == right` failed
  left: 0
 right: 42

---- cpu::tests::unpredictable_forms_are_defined stdout ----

thread 'cpu::tests::unpredictable_forms_are_defined' (33215) panicked at src/cpu.rs:451:22:
Expected an SVC halt, got Normal

---- cpu::tests::undefined_instruction_halts_execution stdout ----

thread 'cpu::tests::undefined_instruction_halts_execution' (33214) panicked at src/cpu.rs:427:9:
assertion failed: matches!(state, CpuState::Error(CpuError::UndefinedInstruction))

---- cpu::tests::runs_vfpv4 stdout ----

thread 'cpu::tests::runs_vfpv4' (33211) panicked at src/cpu.rs:451:22:
Expected an SVC halt, got Normal

---- environment::dylib_sorting_tests::libstdcxx_static_initializers::trace_libstdcxx_static_initializers stdout ----
mach_o: Loading armv7 slice for "libgcc_s.1.dylib"
mach_o: Loading armv7 slice for "libstdc++.6.0.9.dylib"
9 static initializer(s) in libstdc++
=== Calling static initializer 0 at GuestFunction(0x3748b2c5)

thread 'environment::dylib_sorting_tests::libstdcxx_static_initializers::trace_libstdcxx_static_initializers' (33223) panicked at src/mem.rs:632:13:
Invalid guest read at 0x0 (0x2 bytes)

thread 'environment::dylib_sorting_tests::libstdcxx_static_initializers::trace_libstdcxx_static_initializers' (33223) panicked at src/mem.rs:632:13:
Invalid guest read at 0x2 (0x2 bytes)
initializer 0 step 0: CPU ERROR MemoryError at pc=GuestFunction(0x3748b2c5) inst=0xaf00b580 sp=0xfffff000 lr=0x3000a000 r0=0x00000000 r1=0x00000000

thread 'environment::dylib_sorting_tests::libstdcxx_static_initializers::trace_libstdcxx_static_initializers' (33223) panicked at src/environment.rs:2525:29:
CPU error during trace: MemoryError

---- libc::posix_io::stat::safe_write_tests::packed_stat_record_is_safe_to_write stdout ----

thread 'libc::posix_io::stat::safe_write_tests::packed_stat_record_is_safe_to_write' (33303) panicked at src/libc/posix_io/stat.rs:192:9:
assertion `left == right` failed
  left: 108
 right: 104

---- mem::allocator::allocation_size_tests::heap_growth_returns_none_when_guest_vm_space_is_exhausted stdout ----

thread 'mem::allocator::allocation_size_tests::heap_growth_returns_none_when_guest_vm_space_is_exhausted' (33329) panicked at src/mem/allocator.rs:723:9:
assertion failed: heap.alloc(&mut vm, 16).is_none()

---- mem::sparse_backing_tests::sparse_allocation_helpers_write_guest_values_and_c_strings stdout ----

thread 'mem::sparse_backing_tests::sparse_allocation_helpers_write_guest_values_and_c_strings' (33359) panicked at src/mem.rs:1343:9:
assertion failed: !value.is_null()


failures:
    abi::abi_argument_layout_tests::argument_layout_accounts_for_alignment_padding
    cpu::tests::bkpt_halts_execution
    cpu::tests::callback_data_access
    cpu::tests::honours_fpscr_controls
    cpu::tests::interworks_between_arm_and_thumb
    cpu::tests::keeps_armv5_flag_semantics
    cpu::tests::runs_basic_arm_program
    cpu::tests::runs_neon
    cpu::tests::runs_thumb2_program
    cpu::tests::runs_vfpv3
    cpu::tests::runs_vfpv4
    cpu::tests::svc_stops_block_translation_before_undecodable_data
    cpu::tests::thumb_neg_overflow_and_unaligned_ldrsh
    cpu::tests::undefined_instruction_halts_execution
    cpu::tests::unpredictable_forms_are_defined
    environment::dylib_sorting_tests::libstdcxx_static_initializers::trace_libstdcxx_static_initializers
    libc::posix_io::stat::safe_write_tests::packed_stat_record_is_safe_to_write
    mem::allocator::allocation_size_tests::heap_growth_returns_none_when_guest_vm_space_is_exhausted
    mem::sparse_backing_tests::sparse_allocation_helpers_write_guest_values_and_c_strings

test result: FAILED. 165 passed; 19 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.18s

error: test failed, to rerun pass `--lib`
Evan
Personal Account
Create a team
Applications
Builds
App Preview
Settings
Billing
All systems operational
Evan
Account settings
isarionovitch@yandex.ru
Log out
iDared32bitIOS12
iDared32bitIOS12
github.com/Vanchesmess/iDared32bitIOS12
Start new build
Build overview
ID:
6b1843c0519fdb66d5c5decb
Please provide this ID when you contact our support team
Index:
25
Status:
failed
Workflow:
iDared iOS 12 legacy host (A7 / ARM64)
Started by:
Evan
Evan
isarionovitch@yandex.ru
Started:
5 minutes ago
Dec 8th, 2026 at 19:52 EET
Duration:
3m 44s
Branch:
hyperhle-ios12-research
Commit:
ab643da
Build machine
macOS M2
Mac mini M2 / 8-Core CPU / 8GB
Supports Android, iOS, Web, macOS and running tests
Change instance
Click on the build steps for details.
Preparing build machine
1m 5s
Fetching app sources
22s
Initialize repository submodules
2s
Install CMake
1s
Install Rust toolchain
21s
Inspect Xcode projects
< 1s
Build Rust emulator static library for iOS ARM64
< 1s
Link iOS host app against Rust static library
< 1s
Verify and package unsigned and fake-signed IPAs
< 1s
Publishing
1s
Cleaning up
< 1s
Step 5 script `Run Rust formatting and host-side tests` exited with status code 101
