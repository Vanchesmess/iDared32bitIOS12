/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Handling of Objective-C methods.
//!
//! Resources:
//! - [Apple's documentation of `class_addMethod`](https://developer.apple.com/documentation/objectivec/1418901-class_addmethod?language=objc)

use super::{
    id, nil, objc_super, Class, ClassHostObject, MsgSendSignature, MsgSendSuperSignature, ObjC,
    SEL, TYPE_BOOL, TYPE_CHAR, TYPE_CLASS, TYPE_DOUBLE, TYPE_FLOAT, TYPE_ID, TYPE_INT, TYPE_LONG,
    TYPE_LONGLONG, TYPE_SEL, TYPE_SHORT, TYPE_UCHAR, TYPE_UINT, TYPE_ULONG, TYPE_ULONGLONG,
    TYPE_UNDEF, TYPE_USHORT, TYPE_VOID,
};
use crate::abi::{CallFromGuest, DotDotDot, GuestArg, GuestFunction, GuestRet};
use crate::mem::{
    guest_size_of, ConstPtr, GuestUSize, Mem, MutPtr, Ptr, SafeRead, SafeWrite,
};
use crate::objc::messages::{lookup_imp_for_class, maybe_initialize_class};
use crate::Environment;
use std::any::TypeId;

/// Type for any function implementating a method.
///
/// The name is standard Objective-C.
///
/// In our implementation, we have both "host methods" (Rust functions) and
/// "guest methods" (functions in the guest app). Either way, the function needs
/// to conform to the same ABI: [id] and [SEL] must be its first two parameters.
#[allow(clippy::upper_case_acronyms)]
#[derive(Clone)]
pub enum IMP {
    Host(&'static dyn HostIMP),
    Guest(GuestIMP),
}
impl std::fmt::Debug for IMP {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            IMP::Guest(guest_imp) => write!(f, "guest method IMP at {:?}", guest_imp),
            IMP::Host(_) => unimplemented!(),
        }
    }
}
impl IMP {
    pub fn guest_null() -> IMP {
        IMP::Guest(GuestIMP::from_addr_with_thumb_bit(0))
    }
}

impl GuestArg for IMP {
    const REG_COUNT: usize = <GuestFunction as GuestArg>::REG_COUNT;
    fn from_regs(regs: &[u32]) -> Self {
        IMP::Guest(<GuestFunction as GuestArg>::from_regs(regs))
    }
    fn to_regs(self, regs: &mut [u32]) {
        match self {
            IMP::Guest(guest_imp) => <GuestFunction as GuestArg>::to_regs(guest_imp, regs),
            IMP::Host(_) => unimplemented!(),
        }
    }
}
impl GuestRet for IMP {
    fn from_regs(regs: &[u32]) -> Self {
        IMP::Guest(<GuestFunction as GuestArg>::from_regs(regs))
    }
    fn to_regs(self, regs: &mut [u32]) {
        match self {
            IMP::Guest(guest_imp) => <GuestFunction as GuestRet>::to_regs(guest_imp, regs),
            IMP::Host(_) => unimplemented!(),
        }
    }
}

pub struct Method {
    pub types: String,
    pub imp: IMP,
}

/// Type for any host function implementing a method (see also [IMP]).
pub trait HostIMP: CallFromGuest {
    /// See [MsgSendSignature::type_info].
    fn type_info(&self) -> (TypeId, &'static str);

    /// An Objective-C style types string
    fn types_string(&self) -> String;
}

macro_rules! impl_HostIMP {
    ( $($P:ident),* ) => {
        impl<R, $($P,)*> HostIMP for fn(&mut Environment, id, SEL, $($P,)*) -> R
        where
            R: GuestRet + 'static,
            $($P: GuestArg + 'static,)*
        {
            fn type_info(&self) -> (TypeId, &'static str) {
                <(R, (id, SEL, $($P,)*)) as MsgSendSignature>::type_info()
            }

            fn types_string(&self) -> String {
                // TODO: VERY INCOMPLETE! Include each type's offsets
                String::from_iter(&[
                    type_char(TypeId::of::<R>()),
                    TYPE_ID,
                    TYPE_SEL,
                    $(type_char(TypeId::of::<$P>()),)*
                ])
            }
        }
        impl<R, $($P,)*> HostIMP for fn(&mut Environment, id, SEL, $($P,)* DotDotDot) -> R
        where
            R: GuestRet + 'static,
            $($P: GuestArg + 'static,)*
        {
            fn type_info(&self) -> (TypeId, &'static str) {
                todo!("host-to-host message calls with var-args"); // TODO
            }

            fn types_string(&self) -> String {
                // TODO: VERY INCOMPLETE! Include each type's offsets
                String::from_iter(&[
                    type_char(TypeId::of::<R>()),
                    TYPE_ID,
                    TYPE_SEL,
                    $(type_char(TypeId::of::<$P>()),)*
                    '?', // TODO: Varargs
                ])
            }
        }

        // Currently there is a one-to-one mapping between valid host IMP
        // parameters and valid host message send arguments, so the traits for
        // the latter are also implemented here for convenience.

        impl<R, $($P,)*> MsgSendSignature for (R, (id, SEL, $($P,)*))
        where
            R: GuestRet + 'static,
            $($P: GuestArg + 'static,)*
        {
        }
        impl<R, $($P,)*> MsgSendSuperSignature for (R, (ConstPtr<objc_super>, SEL, $($P,)*))
        where
            R: GuestRet + 'static,
            $($P: GuestArg + 'static,)*
        {
            type WithoutSuper = (R, (id, SEL, $($P,)*));
        }
    }
}

impl_HostIMP!();
impl_HostIMP!(P1);
impl_HostIMP!(P1, P2);
impl_HostIMP!(P1, P2, P3);
impl_HostIMP!(P1, P2, P3, P4);
impl_HostIMP!(P1, P2, P3, P4, P5);
impl_HostIMP!(P1, P2, P3, P4, P5, P6);
impl_HostIMP!(P1, P2, P3, P4, P5, P6, P7);

/// Type for a guest function implementing a method. See [GuestFunction].
pub type GuestIMP = GuestFunction;

/// The layout of a method list in an app binary.
///
/// The name, field names and field layout are based on what Ghidra outputs.
#[allow(non_camel_case_types)]
#[repr(C, packed)]
pub(super) struct method_list_t {
    entsize: GuestUSize,
    count: GuestUSize,
    // entries follow the struct
}
unsafe impl SafeRead for method_list_t {}

/// The layout of a method in an app binary, and of what a `Method` points to.
///
/// The name, field names and field layout are based on what Ghidra outputs.
#[allow(non_camel_case_types)]
#[repr(C, packed)]
pub(super) struct method_t {
    pub(super) name: ConstPtr<u8>,
    pub(super) types: ConstPtr<u8>,
    pub(super) imp: GuestIMP,
}
unsafe impl SafeRead for method_t {}
// method_t is a packed sequence of three 32-bit guest pointers with no padding;
// every bit pattern is valid for its pointer fields.
unsafe impl SafeWrite for method_t {}

impl ClassHostObject {
    // See classes.rs for host method parsing

    pub(super) fn add_methods_from_bin(
        &mut self,
        method_list_ptr: ConstPtr<method_list_t>,
        mem: &Mem,
        objc: &mut ObjC,
    ) {
        let method_list_t { entsize, count } = mem.read(method_list_ptr);
        assert!(entsize >= guest_size_of::<method_t>());

        let methods_base_ptr: ConstPtr<method_t> = (method_list_ptr + 1).cast();

        for i in 0..count {
            let method_ptr: ConstPtr<method_t> =
                Ptr::from_bits(methods_base_ptr.to_bits() + i * entsize);

            let method_t { name, types, imp } = mem.read(method_ptr);

            // There is no guarantee this string is unique or known.
            // We must deduplicate it like any other.
            let sel = objc.register_bin_selector(name, mem);
            self.methods.insert(
                sel,
                Method {
                    types: mem.cstr_at_utf8_owned(types).unwrap().to_string(),
                    imp: IMP::Guest(imp),
                },
            );
            // TODO: avoid storing duplicated signatures globally
            self.guest_method_signatures.insert(sel, types);
        }
    }
}

impl ObjC {
    /// Checks if the provided class has a method in its class chain (that is
    /// to say, objects of the given class respond to a selector).
    pub fn class_has_method(&self, class: Class, sel: SEL) -> bool {
        let mut class = class;
        loop {
            let &ClassHostObject {
                superclass,
                ref methods,
                ..
            } = self.borrow(class);
            if methods.contains_key(&sel) {
                return true;
            } else if superclass == nil {
                return false;
            } else {
                class = superclass;
            }
        }
    }

    /// Variant of `class_has_method` which doesn't account for inheritance.
    pub fn class_has_uninherited_method(&self, class: Class, sel: SEL) -> bool {
        let ClassHostObject { methods, .. } = self.borrow(class);
        methods.contains_key(&sel)
    }

    pub fn class_get_method_signature(&self, class: Class, sel: SEL) -> Option<&ConstPtr<u8>> {
        // TODO: support `host` method signatures
        let mut class = class;
        loop {
            let &ClassHostObject {
                superclass,
                ref methods,
                ref guest_method_signatures,
                ..
            } = self.borrow(class);
            if methods.contains_key(&sel) {
                return guest_method_signatures.get(&sel);
            } else if superclass == nil {
                return None;
            } else {
                class = superclass;
            }
        }
    }

    /// Same as [Self::class_has_method], but using a named selector (rather
    /// than a pointer).
    pub fn class_has_method_named(&self, class: Class, sel_name: &str) -> bool {
        if let Some(sel) = self.lookup_selector(sel_name) {
            self.class_has_method(class, sel)
        } else {
            false
        }
    }

    /// Checks if a given object has a method (responds to a selector).
    pub fn object_has_method(&self, mem: &Mem, obj: id, sel: SEL) -> bool {
        self.class_has_method(ObjC::read_isa(obj, mem), sel)
    }

    /// Variant of `object_has_method` which doesn't account for inheritance.
    pub fn object_has_uninherited_method(&self, mem: &Mem, obj: id, sel: SEL) -> bool {
        self.class_has_uninherited_method(ObjC::read_isa(obj, mem), sel)
    }

    #[allow(dead_code)]
    pub fn object_get_method_signature(
        &self,
        mem: &Mem,
        obj: id,
        sel: SEL,
    ) -> Option<&ConstPtr<u8>> {
        self.class_get_method_signature(ObjC::read_isa(obj, mem), sel)
    }

    /// Same as [Self::object_has_method], but using a named selector (rather
    /// than a pointer).
    pub fn object_has_method_named(&self, mem: &Mem, obj: id, sel_name: &str) -> bool {
        if let Some(sel) = self.lookup_selector(sel_name) {
            self.object_has_method(mem, obj, sel)
        } else {
            false
        }
    }

    /// Checks if a class overrides a method provided by its superclass.
    ///
    /// This looks through a superclass chain looking for the selector, stopping
    /// when the superclass is hit (and panicking if it never is). It does not
    /// check whether the selector is actually a method on the superclass.
    pub fn class_overrides_method_of_superclass(
        &self,
        class: Class,
        sel: SEL,
        superclass: Class,
    ) -> bool {
        let mut class = class;
        loop {
            if class == superclass {
                return false;
            }

            let &ClassHostObject {
                superclass,
                ref methods,
                ..
            } = self.borrow(class);
            if methods.contains_key(&sel) {
                return true;
            } else if superclass == nil {
                panic!();
            } else {
                class = superclass;
            }
        }
    }

    pub fn debug_all_class_selectors_as_strings(&self, mem: &Mem, class: Class) -> Vec<String> {
        let mut class = class;
        let mut selector_strings = Vec::new();
        loop {
            let &ClassHostObject {
                superclass,
                ref methods,
                ..
            } = self.borrow(class);
            let mut class_selector_strings = methods
                .keys()
                .map(|sel| sel.as_str(mem).to_string())
                .collect();
            selector_strings.append(&mut class_selector_strings);
            if superclass == nil {
                break;
            } else {
                class = superclass;
            }
        }
        selector_strings
    }

    pub fn class_get_method_guest_function(
        env: &mut Environment,
        class: Class,
        sel: SEL,
    ) -> GuestFunction {
        if class == nil {
            return GuestFunction::from_addr_with_thumb_bit(0);
        }
        if let Some(cached) = env.objc.cached_guest_functions.get(&(class, sel)) {
            return *cached;
        }
        let &super::ClassHostObject { is_metaclass, .. } = env.objc.borrow(class);
        if is_metaclass {
            env.objc.get_non_metaclass(&mut env.mem, class);
            // We need to initialize the class before the guest application is
            // allowed to call any class methods, so we have to check now before
            // it gets a handle to one.
            maybe_initialize_class(env, class);
        }
        let Some(imp) = lookup_imp_for_class(env, class, sel, nil, false) else {
            unimplemented!("Called class_get_method_guest_function on fake class, unimplemented!")
        };
        let guest_function = match imp {
            IMP::Host(host_imp) => {
                let mut func_name = String::new();
                let super::ClassHostObject {
                    name, is_metaclass, ..
                } = env.objc.borrow(class);
                if *is_metaclass {
                    func_name.push_str("Trampoline for +[")
                } else {
                    func_name.push_str("Trampoline for -[")
                }
                func_name.push_str(name);
                func_name.push(' ');
                func_name.push_str(&sel.as_str(&env.mem));
                func_name.push(']');
                env.dyld
                    .create_guest_function(&mut env.mem, func_name.leak(), host_imp)
            }
            IMP::Guest(guest_function) => guest_function,
        };
        env.objc
            .cached_guest_functions
            .insert((class, sel), guest_function);
        guest_function
    }
}

fn type_char(type_id: TypeId) -> char {
    // TODO: Handle arrays, structs, unions, bitfields, pointers and other
    // types that span multiple chars
    if type_id == TypeId::of::<id>() {
        TYPE_ID
    } else if type_id == TypeId::of::<Class>() {
        TYPE_CLASS
    } else if type_id == TypeId::of::<SEL>() {
        TYPE_SEL
    } else if type_id == TypeId::of::<i8>() {
        TYPE_CHAR
    } else if type_id == TypeId::of::<u8>() {
        TYPE_UCHAR
    } else if type_id == TypeId::of::<i16>() {
        TYPE_SHORT
    } else if type_id == TypeId::of::<u16>() {
        TYPE_USHORT
    } else if type_id == TypeId::of::<i32>() {
        TYPE_INT
    } else if type_id == TypeId::of::<u32>() {
        TYPE_UINT
    } else if type_id == TypeId::of::<i32>() {
        TYPE_LONG
    } else if type_id == TypeId::of::<u32>() {
        TYPE_ULONG
    } else if type_id == TypeId::of::<i64>() {
        TYPE_LONGLONG
    } else if type_id == TypeId::of::<u64>() {
        TYPE_ULONGLONG
    } else if type_id == TypeId::of::<f32>() {
        TYPE_FLOAT
    } else if type_id == TypeId::of::<f64>() {
        TYPE_DOUBLE
    } else if type_id == TypeId::of::<bool>() {
        TYPE_BOOL
    } else if type_id == TypeId::of::<std::ffi::c_void>() || type_id == TypeId::of::<()>() {
        TYPE_VOID
    } else {
        TYPE_UNDEF
    }
}


/// Parse one Objective-C type encoding token, including nested aggregate types.
fn parse_type_encoding(bytes: &[u8], cursor: &mut usize) -> Option<std::ops::Range<usize>> {
    let start = *cursor;
    while matches!(bytes.get(*cursor), Some(b'r' | b'n' | b'N' | b'o' | b'O' | b'R' | b'V')) {
        *cursor += 1;
    }
    let token_start = *cursor;
    let kind = *bytes.get(*cursor)?;
    *cursor += 1;

    match kind {
        b'^' => {
            parse_type_encoding(bytes, cursor)?;
        }
        b'[' => {
            while matches!(bytes.get(*cursor), Some(b'0'..=b'9')) {
                *cursor += 1;
            }
            parse_type_encoding(bytes, cursor)?;
            if bytes.get(*cursor) != Some(&b']') {
                return None;
            }
            *cursor += 1;
        }
        b'{' | b'(' => {
            let close = if kind == b'{' { b'}' } else { b')' };
            while let Some(byte) = bytes.get(*cursor) {
                if *byte == b'=' || *byte == close {
                    break;
                }
                *cursor += 1;
            }
            if bytes.get(*cursor) == Some(&b'=') {
                *cursor += 1;
                loop {
                    match bytes.get(*cursor) {
                        Some(byte) if *byte == close => break,
                        Some(b'"') => skip_quoted_encoding(bytes, cursor)?,
                        Some(_) => {
                            parse_type_encoding(bytes, cursor)?;
                        }
                        None => return None,
                    }
                }
            }
            if bytes.get(*cursor) != Some(&close) {
                return None;
            }
            *cursor += 1;
        }
        b'b' => {
            while matches!(bytes.get(*cursor), Some(b'0'..=b'9')) {
                *cursor += 1;
            }
        }
        b'@' => {
            if bytes.get(*cursor) == Some(&b'?') {
                *cursor += 1;
            } else if bytes.get(*cursor) == Some(&b'"') {
                skip_quoted_encoding(bytes, cursor)?;
            }
        }
        b'"' => {
            *cursor = token_start;
            skip_quoted_encoding(bytes, cursor)?;
        }
        _ => {}
    }

    Some(start..*cursor)
}

fn skip_quoted_encoding(bytes: &[u8], cursor: &mut usize) -> Option<()> {
    if bytes.get(*cursor) != Some(&b'"') {
        return None;
    }
    *cursor += 1;
    while let Some(byte) = bytes.get(*cursor) {
        *cursor += 1;
        match byte {
            b'\\' => {
                if bytes.get(*cursor).is_none() {
                    return None;
                }
                *cursor += 1;
            }
            b'"' => return Some(()),
            _ => {}
        }
    }
    None
}

fn skip_encoding_offset(bytes: &[u8], cursor: &mut usize) {
    if matches!(bytes.get(*cursor), Some(b'+' | b'-')) {
        *cursor += 1;
    }
    while matches!(bytes.get(*cursor), Some(b'0'..=b'9')) {
        *cursor += 1;
    }
}

fn method_type_ranges(
    bytes: &[u8],
) -> Option<(std::ops::Range<usize>, Vec<std::ops::Range<usize>>)> {
    let mut cursor = 0;
    let return_type = parse_type_encoding(bytes, &mut cursor)?;
    skip_encoding_offset(bytes, &mut cursor);

    let mut arguments = Vec::new();
    while cursor < bytes.len() {
        let argument = parse_type_encoding(bytes, &mut cursor)?;
        arguments.try_reserve(1).ok()?;
        arguments.push(argument);
        skip_encoding_offset(bytes, &mut cursor);
    }
    Some((return_type, arguments))
}

fn copy_type_encoding_to_guest(mem: &mut Mem, bytes: &[u8]) -> MutPtr<u8> {
    let Some(allocation_size) = bytes.len().checked_add(1) else {
        return Ptr::null();
    };
    let Ok(allocation_size) = GuestUSize::try_from(allocation_size) else {
        return Ptr::null();
    };
    let result: MutPtr<u8> = mem.alloc(allocation_size).cast();
    if result.is_null() {
        return Ptr::null();
    }
    if mem.copy_to_guest(result.cast(), bytes).is_none()
        || mem.try_write(result + bytes.len() as GuestUSize, 0).is_none()
    {
        mem.free(result.cast());
        return Ptr::null();
    }
    result
}

/// Returns the selector represented by a Method record.
pub(super) fn method_getName(env: &Environment, method: ConstPtr<method_t>) -> SEL {
    let Some(method) = env.mem.try_read(method) else {
        return SEL::null();
    };
    let Some(name) = env.mem.try_cstr_at_utf8_owned(method.name) else {
        log!("method_getName: invalid method name string");
        return SEL::null();
    };
    env.objc.lookup_selector(&name).unwrap_or_else(|| {
        log!("method_getName: selector {:?} is not registered", name);
        SEL::null()
    })
}

/// Returns the number of encoded arguments, including self and _cmd.
pub(super) fn method_getNumberOfArguments(env: &Environment, method: ConstPtr<method_t>) -> u32 {
    let Some(method) = env.mem.try_read(method) else {
        return 0;
    };
    let Some(bytes) = env.mem.try_cstr_at_owned(method.types) else {
        return 0;
    };
    let Some((_, arguments)) = method_type_ranges(&bytes) else {
        return 0;
    };
    u32::try_from(arguments.len()).unwrap_or(0)
}

/// Returns a caller-owned copy of the method's return type encoding.
pub(super) fn method_copyReturnType(
    env: &mut Environment,
    method: ConstPtr<method_t>,
) -> MutPtr<u8> {
    let Some(method) = env.mem.try_read(method) else {
        return Ptr::null();
    };
    let Some(bytes) = env.mem.try_cstr_at_owned(method.types) else {
        return Ptr::null();
    };
    let Some((return_type, _)) = method_type_ranges(&bytes) else {
        return Ptr::null();
    };
    copy_type_encoding_to_guest(&mut env.mem, &bytes[return_type])
}

/// Returns a caller-owned copy of the requested argument type encoding.
pub(super) fn method_copyArgumentType(
    env: &mut Environment,
    method: ConstPtr<method_t>,
    argument_index: u32,
) -> MutPtr<u8> {
    let Some(method) = env.mem.try_read(method) else {
        return Ptr::null();
    };
    let Some(bytes) = env.mem.try_cstr_at_owned(method.types) else {
        return Ptr::null();
    };
    let Some((_, arguments)) = method_type_ranges(&bytes) else {
        return Ptr::null();
    };
    let Some(argument) = arguments.get(argument_index as usize) else {
        return Ptr::null();
    };
    copy_type_encoding_to_guest(&mut env.mem, &bytes[argument.clone()])
}

#[cfg(test)]
mod type_encoding_tests {
    use super::method_type_ranges;

    #[test]
    fn parses_basic_method_signature_and_offsets() {
        let encoding = b"v24@0:8";
        let (return_type, arguments) = method_type_ranges(encoding).unwrap();
        assert_eq!(&encoding[return_type], b"v");
        assert_eq!(arguments.len(), 2);
        assert_eq!(&encoding[arguments[0].clone()], b"@");
        assert_eq!(&encoding[arguments[1].clone()], b":");
    }

    #[test]
    fn host_method_encodings_include_implicit_receiver_and_selector() {
        let encoding = b"v@:i";
        let (_, arguments) = method_type_ranges(encoding).unwrap();
        assert_eq!(arguments.len(), 3);
        assert_eq!(&encoding[arguments[0].clone()], b"@");
        assert_eq!(&encoding[arguments[1].clone()], b":");
        assert_eq!(&encoding[arguments[2].clone()], b"i");
    }

    #[test]
    fn parses_qualified_pointer_and_nested_aggregate_types() {
        let encoding = b"r^{CGRect={CGPoint=dd}{CGSize=dd}}48@0:8";
        let (return_type, arguments) = method_type_ranges(encoding).unwrap();
        assert_eq!(
            &encoding[return_type],
            b"r^{CGRect={CGPoint=dd}{CGSize=dd}}"
        );
        assert_eq!(arguments.len(), 2);
    }

    #[test]
    fn parses_arrays_bitfields_objects_and_blocks() {
        let encoding = b"v40@0:8[4i]16b3@\"NSString\"24@?32";
        let (_, arguments) = method_type_ranges(encoding).unwrap();
        let parsed: Vec<&[u8]> = arguments
            .iter()
            .map(|range| &encoding[range.clone()])
            .collect();
        assert_eq!(
            parsed,
            vec![b"@".as_slice(), b":", b"[4i]", b"b3", b"@\"NSString\"", b"@?"]
        );
    }

    #[test]
    fn rejects_truncated_nested_types() {
        assert!(method_type_ranges(b"v24@0:8[4i").is_none());
        assert!(method_type_ranges(b"{CGRect=dd").is_none());
    }
}

/// Returns the type encoding stored in a guest Method record.
///
/// A Method is an opaque guest pointer. Invalid pointers return NULL rather
/// than turning a reflection query into a host panic.
pub(super) fn method_getTypeEncoding(
    env: &Environment,
    method: ConstPtr<method_t>,
) -> ConstPtr<u8> {
    env.mem
        .try_read(method)
        .map(|method| method.types)
        .unwrap_or(Ptr::null())
}

/// Returns the guest IMP currently exposed by a Method record.
pub(super) fn method_getImplementation(
    env: &Environment,
    method: ConstPtr<method_t>,
) -> GuestIMP {
    env.mem
        .try_read(method)
        .map(|method| method.imp)
        .unwrap_or(GuestFunction::from_addr_with_thumb_bit(0))
}

/// Exchanges the implementations represented by two runtime-managed Method handles.
pub(super) fn method_exchangeImplementations(
    env: &mut Environment,
    first: MutPtr<method_t>,
    second: MutPtr<method_t>,
) {
    if first == second {
        return;
    }
    let Some(first_record) = env.mem.try_read(first) else {
        log!("method_exchangeImplementations: invalid first Method pointer");
        return;
    };
    let Some(second_record) = env.mem.try_read(second) else {
        log!("method_exchangeImplementations: invalid second Method pointer");
        return;
    };

    let Some((first_class, first_selector)) = env
        .objc
        .method_handles
        .iter()
        .find_map(|(&(class, selector), &known)| (known == first).then_some((class, selector)))
    else {
        log!("method_exchangeImplementations: first Method is not runtime-managed");
        return;
    };
    let Some((second_class, second_selector)) = env
        .objc
        .method_handles
        .iter()
        .find_map(|(&(class, selector), &known)| (known == second).then_some((class, selector)))
    else {
        log!("method_exchangeImplementations: second Method is not runtime-managed");
        return;
    };

    let Some(first_host) = env.objc.get_host_object(first_class) else {
        return;
    };
    let Some(second_host) = env.objc.get_host_object(second_class) else {
        return;
    };
    if !first_host.as_any().is::<ClassHostObject>()
        || !second_host.as_any().is::<ClassHostObject>()
    {
        log!("method_exchangeImplementations: Method owner is not a runtime class");
        return;
    }

    let Some(first_imp) = env
        .objc
        .borrow::<ClassHostObject>(first_class)
        .methods
        .get(&first_selector)
        .map(|method| method.imp.clone())
    else {
        log!("method_exchangeImplementations: first selector is missing");
        return;
    };
    let Some(second_imp) = env
        .objc
        .borrow::<ClassHostObject>(second_class)
        .methods
        .get(&second_selector)
        .map(|method| method.imp.clone())
    else {
        log!("method_exchangeImplementations: second selector is missing");
        return;
    };

    let new_first_record = method_t {
        name: first_record.name,
        types: first_record.types,
        imp: second_record.imp,
    };
    let new_second_record = method_t {
        name: second_record.name,
        types: second_record.types,
        imp: first_record.imp,
    };
    if env.mem.try_write(first, new_first_record).is_none() {
        log!("method_exchangeImplementations: unable to update first Method");
        return;
    }
    if env.mem.try_write(second, new_second_record).is_none() {
        let _ = env.mem.try_write(first, first_record);
        log!("method_exchangeImplementations: unable to update second Method");
        return;
    }

    if first_class == second_class {
        let mut class = env.objc.borrow_mut::<ClassHostObject>(first_class);
        if let Some(method) = class.methods.get_mut(&first_selector) {
            method.imp = second_imp.clone();
        }
        if let Some(method) = class.methods.get_mut(&second_selector) {
            method.imp = first_imp.clone();
        }
    } else {
        if let Some(method) = env
            .objc
            .borrow_mut::<ClassHostObject>(first_class)
            .methods
            .get_mut(&first_selector)
        {
            method.imp = second_imp;
        }
        if let Some(method) = env
            .objc
            .borrow_mut::<ClassHostObject>(second_class)
            .methods
            .get_mut(&second_selector)
        {
            method.imp = first_imp;
        }
    }

    env.objc.cached_guest_functions.retain(|&(_, selector), _| {
        selector != first_selector && selector != second_selector
    });
}

/// Replaces the implementation represented by a Method returned from
/// class_getInstanceMethod(). The public Method record and the internal
/// dispatch table must change together, otherwise objc_msgSend would continue
/// calling the old implementation.
pub(super) fn method_setImplementation(
    env: &mut Environment,
    method: MutPtr<method_t>,
    imp: GuestIMP,
) -> GuestIMP {
    let Some(current) = env.mem.try_read(method) else {
        log!("method_setImplementation: invalid Method pointer; returning NULL");
        return GuestFunction::from_addr_with_thumb_bit(0);
    };

    let Some((class, selector)) = env
        .objc
        .method_handles
        .iter()
        .find_map(|(&(class, selector), &handle)| {
            (handle == method).then_some((class, selector))
        })
    else {
        log!(
            "method_setImplementation: Method {:?} is not a runtime-managed method",
            method
        );
        return GuestFunction::from_addr_with_thumb_bit(0);
    };

    let Some(host_object) = env.objc.get_host_object(class) else {
        log!(
            "method_setImplementation: defining class {:?} is no longer registered",
            class
        );
        return GuestFunction::from_addr_with_thumb_bit(0);
    };
    if !host_object.as_any().is::<ClassHostObject>() {
        log!(
            "method_setImplementation: defining object {:?} is not a class",
            class
        );
        return GuestFunction::from_addr_with_thumb_bit(0);
    }

    let replacement = method_t {
        name: current.name,
        types: current.types,
        imp,
    };
    if env.mem.try_write(method, replacement).is_none() {
        log!("method_setImplementation: unable to update guest Method record");
        return GuestFunction::from_addr_with_thumb_bit(0);
    }

    let Some(method_entry) = env
        .objc
        .borrow_mut::<ClassHostObject>(class)
        .methods
        .get_mut(&selector)
    else {
        // Keep the guest-facing record consistent with the dispatch table if
        // the runtime bookkeeping was unexpectedly lost.
        let _ = env.mem.try_write(method, current);
        log!(
            "method_setImplementation: selector {:?} is missing from class {:?}",
            selector,
            class
        );
        return GuestFunction::from_addr_with_thumb_bit(0);
    };

    let previous = current.imp;
    method_entry.imp = IMP::Guest(imp);

    // A cached host trampoline may still represent the previous IMP. Clear
    // every class/selector entry, including subclasses that inherited it.
    env.objc
        .cached_guest_functions
        .retain(|&(_, cached_selector), _| cached_selector != selector);

    previous
}
