/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Handling of Objective-C classes and metaclasses.
//!
//! Note that metaclasses are just a special case of classes.
//!
//! Resources:
//! - [[objc explain]: Classes and metaclasses](http://www.sealiesoftware.com/blog/archive/2009/04/14/objc_explain_Classes_and_metaclasses.html), especially [the PDF diagram](http://www.sealiesoftware.com/blog/class%20diagram.pdf)

use super::methods::Method;
use super::objects::object_getClass;
use super::properties::IVar;
use super::{
    id, ivar_list_t, method_list_t, method_t, nil, objc_object, AnyHostObject, HostIMP, HostObject,
    ObjC, IMP, SEL,
};
use crate::libc::string::strdup;
use crate::mach_o::MachO;
use crate::mem::{guest_size_of, ConstPtr, ConstVoidPtr, GuestUSize, Mem, MutPtr, Ptr, SafeRead};
use crate::Environment;
use std::collections::hash_map::Entry;
use std::collections::{HashMap, VecDeque};

/// Generic pointer to an Objective-C class or metaclass.
///
/// The name is standard Objective-C.
///
/// Apple's runtime has a `objc_classes` definition similar to `objc_object`.
/// We could do the same thing here, but it doesn't seem worth it, as we can't
/// get the same unidirectional type safety.
pub type Class = id;

/// Our internal representation of a class, e.g. this is where `objc_msgSend`
/// will look up method implementations.
///
/// Note: `superclass` can be `nil`!
pub(super) struct ClassHostObject {
    pub(super) name: String,
    pub(super) is_metaclass: bool,
    pub(super) superclass: Class,
    pub(super) methods: HashMap<SEL, Method>,
    pub(super) guest_method_signatures: HashMap<SEL, ConstPtr<u8>>,
    pub(super) ivars: HashMap<String, IVar>,
    /// Declared properties, from the class and its categories.
    pub(super) properties: Vec<objc_property_t>,
    /// Adopted protocols (`protocol_t*`), from the class and its categories.
    pub(super) protocols: Vec<ConstVoidPtr>,
    /// Offset into the allocated memory for the object where the ivars of
    /// instances of this class or metaclass (respectively: normal objects or
    /// classes) should live. This is always >= the value in the superclass.
    pub(super) instance_start: GuestUSize,
    /// Size of the allocated memory for instances of this class or metaclass.
    /// This is always >= the value in the superclass.
    pub(super) instance_size: GuestUSize,
    /// Checks if +initialize has been called yet.
    pub(super) is_initialized: InitializationStatus,
}
impl HostObject for ClassHostObject {}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum InitializationStatus {
    NotInitialized,
    Initializing,
    Initialized,
}

/// Placeholder object for classes and metaclasses referenced by the app that
/// we don't have an implementation for.
///
/// This lets us delay errors about missing implementations until the first
/// time the app actually uses them (e.g. when a message is sent).
pub(super) struct UnimplementedClass {
    pub(super) name: String,
    pub(super) is_metaclass: bool,
}
impl HostObject for UnimplementedClass {}

/// Substitute object for classes and metaclasses from the guest app that we do
/// not want to support (see [substitute_classes]).
///
/// Messages sent to this class will behave as if messaging [nil].
pub(super) struct FakeClass {
    pub(super) name: String,
    pub(super) is_metaclass: bool,
}
impl HostObject for FakeClass {}

/// The layout of a class in an app binary.
///
/// The name, field names and field layout are based on what Ghidra outputs.
#[repr(C, packed)]
#[allow(dead_code)]
struct class_t {
    isa: Class, // note that this matches objc_object
    superclass: Class,
    _cache: ConstVoidPtr,
    _vtable: ConstVoidPtr,
    data: ConstPtr<class_rw_t>,
}
unsafe impl SafeRead for class_t {}

/// The layout of the main class data in an app binary.
///
/// The name, field names and field layout are based on what Ghidra's output.
#[repr(C, packed)]
#[allow(dead_code)]
struct class_rw_t {
    _flags: u32,
    instance_start: GuestUSize,
    instance_size: GuestUSize,
    _reserved: u32,
    name: ConstPtr<u8>,
    base_methods: ConstPtr<method_list_t>,
    base_protocols: ConstPtr<GuestUSize>, // protocol_list_t*
    ivars: ConstPtr<ivar_list_t>,
    _weak_ivar_layout: u32,
    base_properties: ConstPtr<property_list_t>,
}
unsafe impl SafeRead for class_rw_t {}

/// The layout of a category in an app binary.
///
/// The name, field names and field layout are based on what Ghidra outputs.
#[repr(C, packed)]
struct category_t {
    name: ConstPtr<u8>,
    class: Class,
    instance_methods: ConstPtr<method_list_t>,
    class_methods: ConstPtr<method_list_t>,
    protocols: ConstPtr<GuestUSize>, // protocol_list_t*
    property_list: ConstPtr<property_list_t>,
}
unsafe impl SafeRead for category_t {}

/// The layout of a property list in an app binary.
#[repr(C, packed)]
struct property_list_t {
    entsize: GuestUSize,
    count: GuestUSize,
    // entries follow the struct
}
unsafe impl SafeRead for property_list_t {}

/// The layout of a property in an app binary. As in Apple's runtime, an
/// `objc_property_t` points to one.
#[repr(C, packed)]
pub struct objc_property {
    name: ConstPtr<u8>,
    attributes: ConstPtr<u8>,
}
unsafe impl SafeRead for objc_property {}

/// An opaque type that represents an Objective-C declared property.
#[allow(non_camel_case_types)]
type objc_property_t = MutPtr<objc_property>;

/// A template for a class defined with [objc_classes].
///
/// Host implementations of libraries can use these to expose classes to the
/// application. The runtime will create the actual class ([ClassHostObject]
/// etc) from the template on-demand. See also [ClassExports].
pub struct ClassTemplate {
    pub name: &'static str,
    pub superclass: Option<&'static str>,
    pub class_methods: &'static [(&'static str, &'static dyn HostIMP)],
    pub instance_methods: &'static [(&'static str, &'static dyn HostIMP)],
}

/// Type for lists of classes exported by host implementations of frameworks.
///
/// Each module that wants to expose functions to guest code should export a
/// constant using this type. See [objc_classes] for an example.
///
/// All the constants like this can then be collected into a
/// [crate::dyld::HostDylib].
///
/// The strings are the class names.
///
/// See also [crate::dyld::ConstantExports] and [crate::dyld::FunctionExports].
pub type ClassExports = &'static [(&'static str, ClassTemplate)];

#[doc(hidden)]
#[macro_export]
macro_rules! _objc_superclass {
    (: $name:ident) => {
        Some(stringify!($name))
    };
    () => {
        None
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! _objc_method {
    (
        $env:ident,
        $this:ident,
        $_cmd:ident,
        $cmd_name:ident,
        $retty:ty,
        $block:block
        $(, $ty:ty, $arg:ident)*
        $(, ...$va_arg:ident: $va_type:ty)?
    ) => {
        // The closure must be explicitly casted because a bare closure defaults
        // to a different type than a pure fn pointer, which is the type that
        // HostIMP and CallFromGuest are implemented on.
        &((|
            #[allow(unused_variables)]
            $env: &mut $crate::Environment,
            #[allow(unused_variables)]
            $this: $crate::objc::id,
            #[allow(unused_variables)]
            $_cmd: $crate::objc::SEL,
            $($arg: $ty,)*
            $(#[allow(unused_mut)] mut $va_arg: $va_type,)?
        | -> $retty {
            const _OBJC_CURRENT_SELECTOR: &str = stringify!($cmd_name);
            $block
        }) as fn(
            &mut $crate::Environment,
            $crate::objc::id,
            $crate::objc::SEL,
            $($ty,)*
            $($va_type,)?
        ) -> $retty)
    }
}

/// Macro for creating a list of [ClassTemplate]s (i.e. [ClassExports]).
/// It imitates the Objective-C class definition syntax.
///
/// ```ignore
/// pub const CLASSES: ClassExports = objc_classes! {
/// (env, this, _cmd); // Specify names of HostIMP implicit parameters.
///                    // The second one should be `self` to match Objective-C,
///                    // but that's reserved in Rust, hence `this`.
///
/// @implementation MyClass: NSObject
///
/// + (id)foo {
///     // ...
/// }
///
/// - (id)barWithQux:(u32)qux {
///     // ...
/// }
///
/// - (id)barWithVaArgs:(u32)qux, ...dots {
///     // ...
/// }
///
/// @end
/// };
/// ```
///
/// will desugar to approximately:
///
/// ```ignore
/// pub const CLASSES: ClassExports = &[
///     ("MyClass", ClassTemplate {
///         name: "MyClass",
///         superclass: Some("NSObject"),
///         class_methods: &[
///             ("foo", &(|env: &mut Environment, this: id, _cmd: SEL| -> id {
///                 // ...
///             } as fn(&mut Environment, id, SEL) -> id)),
///         ],
///         instance_methods: &[
///             ("barWithQux:", &(|
///                 env: &mut Environment,
///                 this: id,
///                 _cmd: SEL,
///                 qux: u32
///             | -> id {
///                 // ...
///             } as &fn(&mut Environment, id, SEL, u32) -> id)),
///             ("barWithVaArgs:", &(|
///                 env: &mut Environment,
///                 this: id,
///                 _cmd: SEL,
///                 qux: u32,
///                 va_args: DotDotDot
///             | -> id {
///                 // ...
///             } as &fn(&mut Environment, id, SEL, u32, DotDotDot) -> id)),
///         ],
///     })
/// ];
/// ```
///
/// Note that the instance methods must be preceded by the class methods.
#[macro_export] // documentation comment links are annoying without this
macro_rules! objc_classes {
    {
        // Rust's macro hygiene prevents the macro's own names for these
        // parameters being visible, so we have to get names supplied by the
        // macro user.
        ($env:ident, $this:ident, $_cmd:ident);
        $(
            @implementation $class_name:ident $(: $superclass_name:ident)?

            $( + ($cm_type:ty) $cm_name:ident $(:($cm_type1:ty) $cm_arg1:ident $($($cm_namen:ident)?:($cm_typen:ty) $cm_argn:ident)*)?
                              $(, ...$cm_va_arg:ident)?
                 $cm_block:block )*

            $( - ($im_type:ty) $im_name:ident $(:($im_type1:ty) $im_arg1:ident $($($im_namen:ident)?:($im_typen:ty) $im_argn:ident)*)?
                              $(, ...$im_va_arg:ident)?
                 $im_block:block )*

            @end
        )+
    } => {
        &[
            $({
                // This constant is for `msg_super!`, which needs to know which
                // class it is has been written within (not the same as the
                // runtime type of `this`, which could be a subclass). This is
                // a constant instead of a let binding because that escapes
                // Rust's macro hygiene.
                const _OBJC_CURRENT_CLASS: &str = stringify!($class_name);

                (_OBJC_CURRENT_CLASS, $crate::objc::ClassTemplate {
                    name: _OBJC_CURRENT_CLASS,
                    superclass: $crate::_objc_superclass!($(: $superclass_name)?),
                    class_methods: &[
                        $(
                            (
                                $crate::objc::selector!(
                                    $(($cm_type1);)?
                                    $cm_name
                                    $($(, $($cm_namen)?)*)?
                                ),
                                $crate::_objc_method!(
                                    $env,
                                    $this,
                                    $_cmd,
                                    $cm_name,
                                    $cm_type,
                                    { $cm_block }
                                    $(, $cm_type1, $cm_arg1 $(, $cm_typen, $cm_argn)*)?
                                    $(, ...$cm_va_arg: $crate::abi::DotDotDot)?
                                )
                            )
                        ),*
                    ],
                    instance_methods: &[
                        $(
                            (
                                $crate::objc::selector!(
                                    $(($im_type1);)?
                                    $im_name
                                    $($(, $($im_namen)?)*)?
                                ),
                                $crate::_objc_method!(
                                    $env,
                                    $this,
                                    $_cmd,
                                    $im_name,
                                    $im_type,
                                    { $im_block }
                                    $(, $im_type1, $im_arg1 $(, $im_typen, $im_argn)*)?
                                    $(, ...$im_va_arg: $crate::abi::DotDotDot)?
                                )
                            )
                        ),*
                    ],
                })
            }),+
        ]
    }
}
pub use crate::objc_classes; // #[macro_export] is weird...

impl ClassHostObject {
    fn from_template(
        template: &ClassTemplate,
        is_metaclass: bool,
        superclass: Class,
        objc: &ObjC,
    ) -> Self {
        // For our host implementations we store all data in host objects, so
        // there are no ivars and the size is always just the isa pointer.
        // This is true for both classes and normal objects.
        let size = guest_size_of::<objc_object>();
        ClassHostObject {
            name: template.name.to_string(),
            is_metaclass,
            superclass,
            methods: HashMap::from_iter(
                (if is_metaclass {
                    template.class_methods
                } else {
                    template.instance_methods
                })
                .iter()
                .map(|&(name, host_imp)| {
                    // The selector should already have been registered by
                    // [ObjC::register_host_selectors], so we can panic
                    // if it hasn't been.
                    (
                        objc.selectors[name],
                        Method {
                            types: host_imp.types_string(),
                            imp: IMP::Host(host_imp),
                        },
                    )
                }),
            ),
            guest_method_signatures: HashMap::default(),
            // maybe this should be 0 for NSObject? does it matter?
            instance_start: size,
            instance_size: size,
            ivars: HashMap::default(),
            properties: Vec::new(),
            protocols: Vec::new(),
            is_initialized: InitializationStatus::NotInitialized,
        }
    }

    fn from_bin(class: Class, is_metaclass: bool, mem: &Mem, objc: &mut ObjC) -> Self {
        let class_t {
            superclass, data, ..
        } = mem.read(class.cast());
        let class_rw_t {
            instance_start,
            instance_size,
            name,
            base_methods,
            base_protocols,
            ivars,
            base_properties,
            ..
        } = mem.read(data);

        let name = mem.cstr_at_utf8_owned(name).unwrap().to_string();

        let mut host_object = ClassHostObject {
            name,
            is_metaclass,
            superclass,
            methods: HashMap::new(),
            guest_method_signatures: HashMap::new(),
            instance_start,
            instance_size,
            ivars: HashMap::new(),
            properties: Vec::new(),
            protocols: read_protocol_list(mem, base_protocols),
            is_initialized: InitializationStatus::NotInitialized,
        };

        if !base_methods.is_null() {
            host_object.add_methods_from_bin(base_methods, mem, objc);
        }

        if !ivars.is_null() {
            host_object.add_ivars_from_bin(ivars, mem);
        }

        if !base_properties.is_null() {
            host_object.add_properties_from_bin(base_properties, mem);
        }

        host_object
    }

    fn add_properties_from_bin(&mut self, list: ConstPtr<property_list_t>, mem: &Mem) {
        let property_list_t { entsize, count } = mem.read(list);
        assert!(entsize >= guest_size_of::<objc_property>());
        let base: ConstPtr<objc_property> = (list + 1).cast();
        for i in 0..count {
            self.properties
                .push(Ptr::from_bits(base.to_bits() + i * entsize));
        }
    }

    // See methods.rs for binary method parsing
}

/// Decide whether a certain class/metaclass pair from the guest app should use
/// fake class host objects and return the substitutions if so.
///
/// This function is called when registering classes from the guest app. It
/// detects certain problematic classes that are, for example, too complex for
/// touchHLE to currently support, but which can be easily replaced with simple
/// fakes.
fn substitute_classes(
    mem: &Mem,
    class: Class,
    metaclass: Class,
) -> Option<(Box<FakeClass>, Box<FakeClass>)> {
    let class_t { data, .. } = mem.read(class.cast());
    let class_rw_t { name, .. } = mem.read(data);
    let name = mem.cstr_at_utf8_owned(name).unwrap();

    // Currently the only thing we try to substitute: classes that seem to be
    // from various third-party advertising or social network SDKs.
    // Naturally it makes a lot of use of UIKit and networking in ways we
    // don't support yet. This isn't "ad blocking" because ads no longer work
    // on real devices anyway :)
    if !(name.starts_with("AdMob")
        || name.starts_with("AdWhirl")
        || name.starts_with("AltAds")
        || name.starts_with("AS_") // Burstly's internal classes
        || name.starts_with("Burstly")
        || name.starts_with("FB") // Facebook
        || name.starts_with("Flurry")
        || name.starts_with("Mobclix")
        || name.starts_with("OpenFeint")
        || name.starts_with("FLStat")
        || name.starts_with("Tapjoy"))
    {
        return None;
    }

    {
        let class_t { data, .. } = mem.read(metaclass.cast());
        let class_rw_t {
            name: metaclass_name,
            ..
        } = mem.read(data);
        let metaclass_name = mem.cstr_at_utf8_owned(metaclass_name).unwrap();
        assert!(name == metaclass_name);
    }

    log!(
        "Note: substituting fake class for {} to improve compatibility",
        name
    );

    let class_host_object = Box::new(FakeClass {
        name: name.to_string(),
        is_metaclass: false,
    });
    let metaclass_host_object = Box::new(FakeClass {
        name: name.to_string(),
        is_metaclass: true,
    });
    Some((class_host_object, metaclass_host_object))
}

impl ObjC {
    /// Iterator over all known classes and their names.
    pub fn all_classes(&self) -> impl Iterator<Item = (&String, &Class)> {
        self.classes.iter()
    }

    fn get_class(&self, name: &str, is_metaclass: bool, mem: &Mem) -> Option<Class> {
        let class = self.classes.get(name).copied()?;
        Some(if is_metaclass {
            Self::read_isa(class, mem)
        } else {
            class
        })
    }

    fn find_template(name: &str) -> Option<&'static ClassTemplate> {
        crate::dyld::search_host_dylibs(|dylib| dylib.class_exports, name)
            .map(|&(_name, ref template)| template)
    }

    /// For use by [crate::dyld]: get the class or metaclass referenced by an
    /// external relocation in the app binary. If we don't have an
    /// implementation of the class, a placeholder is used.
    pub fn link_class(&mut self, name: &str, is_metaclass: bool, mem: &mut Mem) -> Class {
        self.link_class_inner(name, is_metaclass, mem, true)
    }

    /// For use by host functions: get a particular class. If we don't have an
    /// implementation of the class, panic.
    pub fn get_known_class(&mut self, name: &str, mem: &mut Mem) -> Class {
        self.link_class_inner(name, /* is_metaclass: */ false, mem, false)
    }

    fn link_class_inner(
        &mut self,
        name: &str,
        is_metaclass: bool,
        mem: &mut Mem,
        use_placeholder: bool,
    ) -> Class {
        // The class and metaclass must be created together and tracked
        // together, so even though this function only returns one pointer, it
        // must create both. The function must not care whether the metaclass
        // is requested first, or if the class is requested first.

        if let Some(class) = self.get_class(name, is_metaclass, mem) {
            return class;
        };

        let class_host_object: Box<dyn AnyHostObject>;
        let metaclass_host_object: Box<dyn AnyHostObject>;
        if let Some(template) = Self::find_template(name) {
            // We have a template (host implementation) for this class, use it.

            if let Some(superclass_name) = template.superclass {
                // Make sure we actually have a template for the superclass
                // before we try to link it, else we might get an unimplemented
                // class back and have weird problems down the line
                assert!(Self::find_template(superclass_name).is_some());
            }

            class_host_object = Box::new(ClassHostObject::from_template(
                template,
                /* is_metaclass: */ false,
                /* superclass: */
                template
                    .superclass
                    .map(|name| {
                        self.link_class(name, /* is_metaclass: */ false, mem)
                    })
                    .unwrap_or(nil),
                self,
            ));
            metaclass_host_object = Box::new(ClassHostObject::from_template(
                template,
                /* is_metaclass: */ true,
                /* superclass: */
                template
                    .superclass
                    .map(|name| {
                        self.link_class(name, /* is_metaclass: */ true, mem)
                    })
                    .unwrap_or(nil),
                self,
            ));
        } else {
            if !use_placeholder {
                panic!("Missing implementation for class {name}!");
            }

            // We don't have a real implementation for this class, use a
            // placeholder.

            class_host_object = Box::new(UnimplementedClass {
                name: name.to_string(),
                is_metaclass: false,
            });
            metaclass_host_object = Box::new(UnimplementedClass {
                name: name.to_string(),
                is_metaclass: true,
            });
        }

        // NSObject's metaclass is special: it is its own metaclass, and it's
        // the superclass of all other metaclasses.
        // (FIXME: this actually should apply to any class hiearchy root.)
        // This creates a chicken-and-egg problem so it has a special path.
        let metaclass = if name == "NSObject" {
            let metaclass = mem.alloc_and_write(objc_object { isa: nil });
            mem.write(metaclass, objc_object { isa: metaclass });
            self.register_static_object(metaclass, metaclass_host_object);
            metaclass
        } else {
            let isa = self.link_class("NSObject", /* is_metaclass: */ true, mem);
            self.alloc_static_object(isa, metaclass_host_object, mem)
        };

        let class = self.alloc_static_object(metaclass, class_host_object, mem);

        if name == "NSObject" {
            // NSObject's metaclass has its class as the superclass.
            self.borrow_mut::<ClassHostObject>(metaclass).superclass = class;
        }

        self.classes.insert(name.to_string(), class);

        if is_metaclass {
            metaclass
        } else {
            class
        }
    }

    /// For use by [crate::dyld]: register all the classes from the application
    /// binary.
    pub fn register_bin_classes(&mut self, bin: &MachO, mem: &mut Mem) {
        let Some(list) = bin.get_section("__objc_classlist") else {
            return;
        };

        assert!(list.size % 4 == 0);
        let base: ConstPtr<Class> = Ptr::from_bits(list.addr);
        for i in 0..(list.size / 4) {
            let class = mem.read(base + i);
            let metaclass = Self::read_isa(class, mem);

            let name = if let Some(fakes) = substitute_classes(mem, class, metaclass) {
                let (class_host_object, metaclass_host_object) = fakes;

                assert!(class_host_object.name == metaclass_host_object.name);
                let name = class_host_object.name.clone();

                self.register_static_object(class, class_host_object);
                self.register_static_object(metaclass, metaclass_host_object);
                name
            } else {
                let class_host_object = Box::new(ClassHostObject::from_bin(
                    class, /* is_metaclass: */ false, mem, self,
                ));
                let metaclass_host_object = Box::new(ClassHostObject::from_bin(
                    metaclass, /* is_metaclass: */ true, mem, self,
                ));

                assert!(class_host_object.name == metaclass_host_object.name);
                let name = class_host_object.name.clone();

                self.register_static_object(class, class_host_object);
                self.register_static_object(metaclass, metaclass_host_object);
                name
            };

            self.classes.insert(name.to_string(), class);
        }

        let mut queue = VecDeque::<Class>::new();
        let mut found_ns_object = false;
        // Second pass to build an inverted inheritance graph
        let mut inverted_inheritance = HashMap::<Class, Vec<Class>>::new();
        for (name, class) in self.classes.iter() {
            log_dbg!("class name {}", name);
            if name == "NSObject" {
                assert!(!found_ns_object);
                found_ns_object = true;
            }
            let class_host_object = self
                .get_host_object(*class)
                .unwrap()
                .as_any()
                .downcast_ref();
            let Some(ClassHostObject { superclass, .. }) = class_host_object else {
                // Skip FakeClass or UnimplementedClass
                continue;
            };

            if *superclass != nil {
                inverted_inheritance
                    .entry(*superclass)
                    .and_modify(|v| v.push(*class))
                    .or_insert(vec![*class]);
            } else {
                assert!(!queue.contains(class));
                queue.push_back(*class);
            }
        }
        // At least NSObject should be found as a root object
        assert!(found_ns_object);

        // Third pass to ensure no superclass has "grown into" any of its
        // subclasses.
        // (https://alwaysprocessing.blog/2023/03/12/objc-ivar-abi)

        // BFS starting from root(s) for ivar reconciliation
        //
        // It is required to be traversed in this order,
        // as one overgrown class potentially implies
        // reconciliation for _all of subclasses_
        while !queue.is_empty() {
            let next = queue.pop_front().unwrap();
            let (need, mut diff) = self.need_ivar_reconciliation(next);
            if need {
                let ClassHostObject {
                    name, superclass, ..
                } = self.borrow(next);
                log_dbg!(
                    "Class {} need ivar reconciliation with superclass {}!",
                    name,
                    &self.borrow::<ClassHostObject>(*superclass).name
                );

                let ClassHostObject {
                    ref mut instance_start,
                    ref mut instance_size,
                    ref mut ivars,
                    ..
                } = self.borrow_mut(next);

                if !ivars.is_empty() {
                    let mut max_alignment: u32 = 1;
                    for ivar in ivars.values() {
                        if ivar.offset.is_null() {
                            // anonymous bitfield
                            continue;
                        }
                        // log2 of the alignment, or ~0 for a pointer's
                        let alignment = match ivar.alignment {
                            u32::MAX => 4,
                            log2 => 1 << log2,
                        };
                        max_alignment = max_alignment.max(alignment);
                    }

                    let align_mask = max_alignment - 1;
                    diff = (diff + align_mask) & !align_mask;

                    for ivar in ivars.values_mut() {
                        if ivar.offset.is_null() {
                            // anonymous bitfield
                            continue;
                        }

                        // The app's code reads the offset from this variable.
                        let offset = mem.read(ivar.offset);
                        mem.write(ivar.offset.cast_mut(), offset + diff);
                    }
                }

                *instance_start += diff;
                *instance_size += diff;
            }
            if let Some(subclasses) = inverted_inheritance.get(&next) {
                queue.extend(subclasses);
            }
        }
    }

    fn need_ivar_reconciliation(&mut self, class: Class) -> (bool, u32) {
        let class_host_object = self.get_host_object(class).unwrap().as_any().downcast_ref();
        let Some(ClassHostObject {
            name,
            superclass,
            instance_start,
            instance_size,
            ..
        }) = class_host_object
        else {
            // The class might be a FakeClass or UnimplementedClass
            // In those cases we move on as they don't have ivars
            return (false, 0);
        };
        log_dbg!(
            "Checking need_ivar_reconciliation for {}, start {}, size {}",
            name,
            instance_start,
            instance_size
        );

        if *superclass == nil {
            return (false, 0);
        }

        let superclass_host_object = self
            .get_host_object(*superclass)
            .unwrap()
            .as_any()
            .downcast_ref();
        let Some(ClassHostObject {
            instance_size: superclass_instance_size,
            ..
        }) = superclass_host_object
        else {
            // Superclass could also be a FakeClass or UnimplementedClass
            return (false, 0);
        };

        let need = instance_start < superclass_instance_size;
        let diff = if need {
            superclass_instance_size - instance_start
        } else {
            0
        };
        (need, diff)
    }

    /// Dumps all classes available to the emulator in JSON to stdout.
    ///
    /// The JSON has the following form:
    /// ```json
    /// {
    ///     "object": "classes",
    ///     "classes": [
    ///         {
    ///             "name": ((name of class)),
    ///             "super": ((name of superclass, if available)),
    ///             "class_type": (("normal" | "unimplemented" | "fake"))
    ///         },
    ///         ...
    ///     ]
    /// }
    /// ```
    pub fn dump_classes(&self, file: &mut std::fs::File) -> Result<(), std::io::Error> {
        use std::io::Write;
        writeln!(file, "{{\n    \"object\": \"classes\",\n    \"classes\": [")?;
        for (i, (_, o)) in self.classes.iter().enumerate() {
            // Why doesn't json allow trailing commas...
            let comma = if i == self.classes.len() - 1 { "" } else { "," };

            let host_obj = self.get_host_object(*o).unwrap();

            if let Some(ClassHostObject {
                name,
                superclass: sup,
                ..
            }) = host_obj.as_any().downcast_ref()
            {
                if *sup == nil {
                    writeln!(
                        file,
                        "        {{ \"name\": \"{name}\", \"class_type\": \"normal\" }}{comma}"
                    )?;
                } else {
                    writeln!(
                        file,
                        "        {{ \"name\": \"{}\", \"super\": \"{}\", \"class_type\": \"normal\" }}{}",
                        name, self.get_class_name(*sup), comma
                    )?;
                }
            } else if let Some(UnimplementedClass { name, .. }) = host_obj.as_any().downcast_ref() {
                writeln!(
                    file,
                    "        {{ \"name\": \"{name}\", \"class_type\": \"unimplemented\" }}{comma}"
                )?;
            } else if let Some(FakeClass { name, .. }) = host_obj.as_any().downcast_ref() {
                writeln!(
                    file,
                    "        {{ \"name\": \"{name}\", \"class_type\": \"fake\" }}{comma}"
                )?;
            } else {
                panic!("Unrecognized class type!");
            }
        }
        writeln!(file, "    ]\n}}")
    }

    /// For use by [crate::dyld]: register all the categories from the
    /// application binary.
    pub fn register_bin_categories(&mut self, bin: &MachO, mem: &mut Mem) {
        let Some(list) = bin.get_section("__objc_catlist") else {
            return;
        };

        assert!(list.size % 4 == 0);
        let base: ConstPtr<ConstPtr<category_t>> = Ptr::from_bits(list.addr);
        for i in 0..(list.size / 4) {
            let cat_ptr = mem.read(base + i);
            let data = mem.read(cat_ptr);

            let name = mem.cstr_at_utf8_owned(data.name).unwrap();
            let class = data.class;
            let metaclass = Self::read_isa(class, mem);

            for (class, methods) in [
                (class, data.instance_methods),
                (metaclass, data.class_methods),
            ] {
                if methods.is_null() {
                    continue;
                }

                let any = self.get_host_object(class).unwrap().as_any();
                if any.is::<FakeClass>() || any.is::<UnimplementedClass>() {
                    continue;
                }

                // Horrible workaround to avoid double-borrowing self:
                // temporarily replace the class object.
                let mut host_obj = std::mem::replace(
                    self.borrow_mut::<ClassHostObject>(class),
                    ClassHostObject {
                        name: Default::default(),
                        is_metaclass: Default::default(),
                        superclass: nil,
                        methods: Default::default(),
                        guest_method_signatures: Default::default(),
                        instance_start: Default::default(),
                        instance_size: Default::default(),
                        ivars: Default::default(),
                        properties: Default::default(),
                        protocols: Default::default(),
                        is_initialized: InitializationStatus::NotInitialized,
                    },
                );
                log_dbg!(
                    "Adding {} methods from guest app category \"{}\" {:?} to {} \"{}\" {:?}",
                    if host_obj.is_metaclass {
                        "class"
                    } else {
                        "instance"
                    },
                    name,
                    cat_ptr,
                    if host_obj.is_metaclass {
                        "metaclass"
                    } else {
                        "class"
                    },
                    host_obj.name,
                    class,
                );
                host_obj.add_methods_from_bin(methods, mem, self);
                *self.borrow_mut::<ClassHostObject>(class) = host_obj;
            }

            // And its protocols.
            let protocols = read_protocol_list(mem, data.protocols);
            if !protocols.is_empty() {
                let any = self.get_host_object(class).unwrap().as_any();
                if !any.is::<FakeClass>() && !any.is::<UnimplementedClass>() {
                    self.borrow_mut::<ClassHostObject>(class)
                        .protocols
                        .extend(protocols);
                }
            }

            // As in Apple's runtime, the class gets the category's properties.
            if !data.property_list.is_null() {
                let any = self.get_host_object(class).unwrap().as_any();
                if !any.is::<FakeClass>() && !any.is::<UnimplementedClass>() {
                    self.borrow_mut::<ClassHostObject>(class)
                        .add_properties_from_bin(data.property_list, mem);
                }
            }
        }
    }

    /// Whether the class or a superclass adopts the protocol (`protocol_t*`)
    /// or one that inherits from it. Protocols are matched by name, as one
    /// can be in more than one binary. Our own classes adopt none.
    pub fn class_conforms_to_protocol(
        &self,
        mem: &Mem,
        class: Class,
        protocol: ConstVoidPtr,
    ) -> bool {
        if protocol.is_null() {
            return false;
        }
        let name = protocol_name(mem, protocol);
        let mut class = class;
        while class != nil {
            let Some(host_obj) = self
                .get_host_object(class)
                .and_then(|obj| obj.as_any().downcast_ref::<ClassHostObject>())
            else {
                return false;
            };
            if host_obj
                .protocols
                .iter()
                .any(|&adopted| protocol_includes(mem, adopted, &name))
            {
                return true;
            }
            class = host_obj.superclass;
        }
        false
    }

    pub fn class_is_subclass_of(&self, class: Class, superclass: Class) -> bool {
        if class == superclass {
            return true;
        }

        let mut class = class;
        loop {
            let &ClassHostObject {
                superclass: next, ..
            } = self.borrow(class);
            if next == nil {
                return false;
            } else if next == superclass {
                return true;
            } else {
                class = next;
            }
        }
    }

    pub fn get_class_name(&self, class: Class) -> &str {
        self.try_get_class_name(class)
            .expect("Could not get class name!")
    }

    pub fn get_superclass(&self, class: Class) -> Class {
        let &ClassHostObject { superclass, .. } = self.borrow(class);
        superclass
    }

    pub fn try_get_class_name(&self, class: Class) -> Option<&str> {
        let host_object = self.get_host_object(class)?;
        if let Some(ClassHostObject { name, .. }) = host_object.as_any().downcast_ref() {
            Some(name)
        } else if let Some(UnimplementedClass { name, .. }) = host_object.as_any().downcast_ref() {
            Some(name)
        } else if let Some(FakeClass { name, .. }) = host_object.as_any().downcast_ref() {
            Some(name)
        } else {
            None
        }
    }

    pub fn is_unimplemented_class(&self, class: Class) -> bool {
        if class == nil {
            return false;
        }
        let host_object = self.get_host_object(class).unwrap();
        matches!(
            host_object.as_any().downcast_ref(),
            Some(UnimplementedClass { .. })
        )
    }

    pub fn is_fake_class(&self, class: Class) -> bool {
        if class == nil {
            return false;
        }
        let host_object = self.get_host_object(class).unwrap();
        matches!(host_object.as_any().downcast_ref(), Some(FakeClass { .. }))
    }

    #[allow(unused)]
    pub fn get_non_metaclass(&mut self, mem: &mut Mem, class: Class) -> Class {
        let ClassHostObject {
            name, is_metaclass, ..
        } = self.borrow(class);
        if !is_metaclass {
            return class;
        }
        if let Some(nonmeta) = self.metaclass_classes.get(&class) {
            return *nonmeta;
        }
        let nonmeta = self.get_known_class(&name.clone(), mem);
        self.metaclass_classes.insert(class, nonmeta);
        nonmeta
    }

    pub fn get_class_method(&self, class: Class, selector: SEL) -> &Method {
        let mut class = class;
        loop {
            let host_object = self.get_host_object(class).unwrap();
            if let Some(ClassHostObject {
                superclass,
                methods,
                ..
            }) = host_object.as_any().downcast_ref()
            {
                if let Some(method) = methods.get(&selector) {
                    return method;
                } else if *superclass == nil {
                    panic!();
                } else {
                    class = *superclass;
                }
            } else {
                panic!();
            }
        }
    }
}

pub(super) fn objc_getClass(env: &mut Environment, name: ConstPtr<u8>) -> id {
    let Some(name_str) = env.mem.try_cstr_at_utf8_owned(name) else {
        log!("objc_getClass: invalid class name string");
        return nil;
    };
    env.objc.get_class(&name_str, false, &env.mem).unwrap_or_else(|| {
        log!("objc_getClass: class \"{}\" is not registered", name_str);
        nil
    })
}

pub(super) fn objc_getMetaClass(env: &mut Environment, name: ConstPtr<u8>) -> Class {
    let class = objc_getClass(env, name);
    object_getClass(env, class)
}

pub(super) fn class_getName(env: &mut Environment, cls: Class) -> ConstPtr<u8> {
    if cls == nil {
        return Ptr::null();
    }
    if let Some(name) = env.objc.guest_class_names.get(&cls) {
        return *name;
    }
    let Some(name) = env.objc.try_get_class_name(cls).map(str::to_owned) else {
        return Ptr::null();
    };
    if env.objc.guest_class_names.try_reserve(1).is_err() {
        return Ptr::null();
    }
    let Some(allocation_size) = name.len().checked_add(1) else {
        return Ptr::null();
    };
    let Ok(allocation_size) = GuestUSize::try_from(allocation_size) else {
        return Ptr::null();
    };
    let guest_name: MutPtr<u8> = env.mem.alloc(allocation_size).cast();
    if guest_name.is_null() {
        return Ptr::null();
    }
    if env.mem.copy_to_guest(guest_name.cast(), name.as_bytes()).is_none()
        || env.mem.try_write(guest_name + name.len() as GuestUSize, 0).is_none()
    {
        env.mem.free(guest_name.cast());
        return Ptr::null();
    }
    let guest_name = guest_name.cast_const();
    env.objc.guest_class_names.insert(cls, guest_name);
    guest_name
}

pub(super) fn class_getSuperclass(env: &mut Environment, cls: Class) -> Class {
    if cls == nil {
        return nil;
    }
    let Some(host_object) = env.objc.get_host_object(cls) else {
        log!("class_getSuperclass: unknown class {:?}", cls);
        return nil;
    };
    host_object
        .as_any()
        .downcast_ref::<ClassHostObject>()
        .map(|class| class.superclass)
        .unwrap_or(nil)
}

pub(super) fn class_getInstanceSize(env: &mut Environment, cls: Class) -> GuestUSize {
    if cls == nil {
        return 0;
    }
    let Some(host_object) = env.objc.get_host_object(cls) else {
        log!("class_getInstanceSize: unknown class {:?}", cls);
        return 0;
    };
    host_object
        .as_any()
        .downcast_ref::<ClassHostObject>()
        .map(|class| class.instance_size)
        .unwrap_or(0)
}

pub(super) fn class_getProperty(
    env: &mut Environment,
    cls: Class,
    name: ConstPtr<u8>,
) -> objc_property_t {
    if cls == nil {
        return Ptr::null();
    }

    // Both the requested name and property metadata originate in guest
    // memory. Treat malformed pointers or invalid UTF-8 as a missing
    // property rather than allowing a guest-controlled lookup to panic.
    let Some(c_name) = env.mem.try_cstr_at_utf8_owned(name) else {
        return Ptr::null();
    };

    let properties = &env.objc.borrow::<ClassHostObject>(cls).properties;
    for &property in properties {
        let Some(property_data) = env.mem.try_read(property.cast_const()) else {
            continue;
        };
        let Some(property_name) = env.mem.try_cstr_at_utf8_owned(property_data.name) else {
            continue;
        };
        if property_name == c_name {
            return property;
        }
    }

    Ptr::null()
}

pub(super) fn class_copyPropertyList(
    env: &mut Environment,
    cls: Class,
    out_count: MutPtr<u32>,
) -> MutPtr<objc_property_t> {
    let properties: &[objc_property_t] = if cls == nil {
        &[]
    } else {
        &env.objc.borrow::<ClassHostObject>(cls).properties
    };
    let Ok(count_u32) = u32::try_from(properties.len()) else {
        return Ptr::null();
    };
    let count: GuestUSize = count_u32;
    if !out_count.is_null() && env.mem.try_write(out_count, count).is_none() {
        return Ptr::null();
    }
    if count == 0 {
        return Ptr::null();
    }

    // NULL-terminated, and freed by the caller with free().
    let Some(element_count) = count.checked_add(1) else {
        return Ptr::null();
    };
    let Some(allocation_size) =
        element_count.checked_mul(guest_size_of::<objc_property_t>())
    else {
        return Ptr::null();
    };
    let list: MutPtr<objc_property_t> = env.mem.alloc(allocation_size).cast();
    if list.is_null() {
        return Ptr::null();
    }

    for (index, &property) in properties.iter().enumerate() {
        let Ok(index) = GuestUSize::try_from(index) else {
            env.mem.free(list.cast());
            return Ptr::null();
        };
        if env.mem.try_write(list + index, property).is_none() {
            env.mem.free(list.cast());
            return Ptr::null();
        }
    }
    if env.mem.try_write(list + count, Ptr::null()).is_none() {
        env.mem.free(list.cast());
        return Ptr::null();
    }
    if !out_count.is_null() && env.mem.try_write(out_count, count_u32).is_none() {
        env.mem.free(list.cast());
        return Ptr::null();
    }
    list
}

pub(super) fn property_getName(env: &mut Environment, property: objc_property_t) -> ConstPtr<u8> {
    env.mem.read(property).name
}

pub(super) fn property_getAttributes(
    env: &mut Environment,
    property: objc_property_t,
) -> ConstPtr<u8> {
    env.mem.read(property).attributes
}

pub(super) fn class_replaceMethod(
    env: &mut Environment,
    cls: Class,
    name: SEL,
    imp: IMP,
    types: ConstPtr<u8>,
) -> IMP {
    if cls == nil {
        return IMP::guest_null();
    }

    let Some(selector_name) = env.mem.try_cstr_at_utf8_owned(name.as_ptr()) else {
        log!("class_replaceMethod: invalid selector name");
        return IMP::guest_null();
    };
    let Some(types_string) = env.mem.try_cstr_at_utf8_owned(types) else {
        return IMP::guest_null();
    };
    let types_copy = strdup(env, types).cast_const();
    if types_copy.is_null() {
        return IMP::guest_null();
    }

    let is_class = env
        .objc
        .get_host_object(cls)
        .is_some_and(|object| object.as_any().is::<ClassHostObject>());
    if !is_class {
        env.mem.free(types_copy.cast().cast_mut());
        log!(
            "class_replaceMethod: class {:?} is not a registered runtime class",
            cls
        );
        return IMP::guest_null();
    }

    let mut unused_types_copy = Some(types_copy);
    let result = {
        let &mut ClassHostObject {
            ref mut methods,
            ref mut guest_method_signatures,
            ..
        } = env.objc.borrow_mut(cls);

        match methods.entry(name) {
            Entry::Vacant(entry) => {
                log_dbg!(
                    "class_replaceMethod: adding implementation for method {}",
                    selector_name
                );
                entry.insert(Method {
                    types: types_string,
                    imp,
                });
                guest_method_signatures.insert(name, types_copy);
                unused_types_copy = None;
                IMP::guest_null()
            }
            Entry::Occupied(mut entry) => {
                // The runtime uses the existing type encoding when replacing
                // an implementation; the supplied encoding is only needed
                // when adding a new method.
                std::mem::replace(&mut entry.get_mut().imp, imp)
            }
        }
    };

    if let Some(types_copy) = unused_types_copy {
        env.mem.free(types_copy.cast().cast_mut());
    }

    // Replacing a method invalidates cached trampolines for this selector,
    // including entries cached by subclasses that inherited the old method.
    env.objc
        .cached_guest_functions
        .retain(|&(_, cached_selector), _| cached_selector != name);

    // Keep any previously returned Method handle synchronized immediately.
    if let Some(&method_handle) = env.objc.method_handles.get(&(cls, name)) {
        let guest_imp = ObjC::class_get_method_guest_function(env, cls, name);
        if let Some(mut method_record) = env.mem.try_read(method_handle) {
            method_record.imp = guest_imp;
            if env.mem.try_write(method_handle, method_record).is_none() {
                log!(
                    "class_replaceMethod: unable to update cached Method record for {:?}",
                    cls
                );
            }
        } else {
            log!(
                "class_replaceMethod: cached Method record for {:?} is invalid",
                cls
            );
        }
    }

    // The public API returns a raw IMP pointer. A replaced host implementation
    // must therefore be represented by a guest-callable trampoline, not the
    // internal Host variant (whose ABI conversion is intentionally unsupported).
    let result = match result {
        IMP::Host(host_imp) => {
            let (class_name, is_metaclass) = {
                let class_info = env.objc.borrow::<ClassHostObject>(cls);
                (class_info.name.clone(), class_info.is_metaclass)
            };
            let mut function_name = String::new();
            if is_metaclass {
                function_name.push_str("Previous trampoline for +[");
            } else {
                function_name.push_str("Previous trampoline for -[");
            }
            function_name.push_str(&class_name);
            function_name.push(' ');
            function_name.push_str(&selector_name);
            function_name.push(']');
            IMP::Guest(env.dyld.create_guest_function(
                &mut env.mem,
                function_name.leak(),
                host_imp,
            ))
        }
        guest_imp => guest_imp,
    };
    result
}

/// Returns whether a class or metaclass responds to a selector.
pub(super) fn class_respondsToSelector(
    env: &mut Environment,
    cls: Class,
    name: SEL,
) -> bool {
    let mut class = cls;
    while class != nil {
        let Some(host_object) = env.objc.get_host_object(class) else {
            return false;
        };
        let Some(class_info) = host_object.as_any().downcast_ref::<ClassHostObject>() else {
            // Fake and unimplemented classes do not advertise methods.
            return false;
        };
        if class_info.methods.contains_key(&name) {
            return true;
        }
        class = class_info.superclass;
    }
    false
}

/// Reports whether a runtime class object is a metaclass.
pub(super) fn class_isMetaClass(env: &mut Environment, cls: Class) -> bool {
    if cls == nil {
        return false;
    }
    let Some(host_object) = env.objc.get_host_object(cls) else {
        return false;
    };
    if let Some(class_info) = host_object.as_any().downcast_ref::<ClassHostObject>() {
        class_info.is_metaclass
    } else if let Some(fake) = host_object.as_any().downcast_ref::<FakeClass>() {
        fake.is_metaclass
    } else if let Some(unimplemented) = host_object.as_any().downcast_ref::<UnimplementedClass>() {
        unimplemented.is_metaclass
    } else {
        false
    }
}

/// Looks up a class method by searching the class object's metaclass chain.
pub(super) fn class_getClassMethod(
    env: &mut Environment,
    cls: Class,
    name: SEL,
) -> MutPtr<method_t> {
    if cls == nil {
        return Ptr::null();
    }
    let Some(host_object) = env.objc.get_host_object(cls) else {
        log!("class_getClassMethod: class {:?} is not registered", cls);
        return Ptr::null();
    };
    if !host_object.as_any().is::<ClassHostObject>() {
        log!("class_getClassMethod: object {:?} is not a runtime class", cls);
        return Ptr::null();
    }
    let metaclass = object_getClass(env, cls);
    class_getInstanceMethod(env, metaclass, name)
}

pub(super) fn class_getInstanceMethod(
    env: &mut Environment,
    cls: Class,
    name: SEL,
) -> MutPtr<method_t> {
    let mut class = cls;
    let (guest_imp, host_types, mut types, defining_class) = loop {
        if class == nil {
            return Ptr::null();
        }

        let Some(host_object) = env.objc.get_host_object(class) else {
            log!(
                "class_getInstanceMethod: class {:?} is not registered; returning NULL",
                class
            );
            return Ptr::null();
        };
        let Some(class_info) = host_object.as_any().downcast_ref::<ClassHostObject>() else {
            if let Some(fake) = host_object.as_any().downcast_ref::<FakeClass>() {
                log!(
                    "class_getInstanceMethod: faked class \"{}\" ({:?}); returning NULL",
                    fake.name,
                    class
                );
                return Ptr::null();
            }
            if let Some(unimplemented) =
                host_object.as_any().downcast_ref::<UnimplementedClass>()
            {
                panic!(
                    "class_getInstanceMethod: class \"{}\" ({:?}) is unimplemented",
                    unimplemented.name, class
                );
            }
            log!(
                "class_getInstanceMethod: unsupported host-object type for {:?}",
                class
            );
            return Ptr::null();
        };

        match class_info.methods.get(&name) {
            Some(Method {
                imp: IMP::Guest(imp),
                ..
            }) => {
                let types = class_info
                    .guest_method_signatures
                    .get(&name)
                    .copied()
                    .unwrap_or(Ptr::null());
                break (Some(*imp), None, types, class);
            }
            Some(Method {
                types,
                imp: IMP::Host(_),
            }) => {
                // Host methods have their encoding in the host-side Method.
                // Materialize it in guest memory below so method_getTypeEncoding()
                // and callers inspecting method_t see a valid C string.
                break (None, Some(types.clone()), Ptr::null(), class);
            }
            None => class = class_info.superclass,
        }
    };

    let guest_imp = match guest_imp {
        Some(imp) => imp,
        None => match env
            .dyld
            .create_proc_address(&mut env.mem, &mut env.cpu, "_objc_msgSend")
        {
            Ok(imp) => imp,
            Err(_) => {
                log!(
                    "class_getInstanceMethod: unable to create objc_msgSend trampoline for {:?}",
                    defining_class
                );
                return Ptr::null();
            }
        },
    };

    if let Some(types_string) = host_types {
        // Reuse an existing guest copy when the same host method is queried
        // repeatedly. The map is also used for guest method encodings.
        if let Some(&cached_types) = env
            .objc
            .borrow::<ClassHostObject>(defining_class)
            .guest_method_signatures
            .get(&name)
        {
            types = cached_types;
        } else {
            let Some(allocation_size) = types_string.len().checked_add(1) else {
                log!("class_getInstanceMethod: host method type encoding is too large");
                return Ptr::null();
            };
            let Ok(allocation_size) = GuestUSize::try_from(allocation_size) else {
                log!("class_getInstanceMethod: host method type encoding exceeds guest addressable size");
                return Ptr::null();
            };
            let types_copy: MutPtr<u8> = env.mem.alloc(allocation_size).cast();
            if types_copy.is_null() {
                log!("class_getInstanceMethod: unable to allocate host method type encoding");
                return Ptr::null();
            }
            let mut bytes = types_string.into_bytes();
            bytes.push(0);
            if env.mem.copy_to_guest(types_copy.cast_void(), &bytes).is_none() {
                env.mem.free(types_copy.cast_void());
                log!("class_getInstanceMethod: unable to write host method type encoding");
                return Ptr::null();
            }
            env.objc
                .borrow_mut::<ClassHostObject>(defining_class)
                .guest_method_signatures
                .insert(name, types_copy.cast_const());
            types = types_copy.cast_const();
        }
    }

    let method = method_t {
        name: name.as_ptr(),
        types,
        imp: guest_imp,
    };

    // Same method, same pointer, but with the current implementation.
    if let Some(&ptr) = env.objc.method_handles.get(&(defining_class, name)) {
        if env.mem.try_write(ptr, method).is_some() {
            return ptr;
        }
        log!(
            "class_getInstanceMethod: cached Method pointer for {:?} is invalid",
            defining_class
        );
        return Ptr::null();
    }

    let ptr: MutPtr<method_t> = env.mem.alloc(guest_size_of::<method_t>()).cast();
    if ptr.is_null() || env.mem.try_write(ptr, method).is_none() {
        if !ptr.is_null() {
            env.mem.free(ptr.cast_void());
        }
        log!(
            "class_getInstanceMethod: unable to allocate Method for {:?}",
            defining_class
        );
        return Ptr::null();
    }
    env.objc.method_handles.insert((defining_class, name), ptr);
    ptr
}

/// Returns the methods declared directly by a class.
///
/// The returned pointer array is NULL-terminated and must be released with
/// free(). Inherited methods are intentionally excluded, matching the
/// Objective-C runtime contract. Method handles are created through
/// class_getInstanceMethod(), so they share the runtime's stable Method cache.
pub(super) fn class_copyMethodList(
    env: &mut Environment,
    cls: Class,
    out_count: MutPtr<u32>,
) -> MutPtr<MutPtr<method_t>> {
    if !out_count.is_null() && env.mem.try_write(out_count, 0).is_none() {
        return Ptr::null();
    }
    if cls == nil {
        return Ptr::null();
    }

    let Some(host_object) = env.objc.get_host_object(cls) else {
        log!("class_copyMethodList: class {:?} is not registered", cls);
        return Ptr::null();
    };
    let Some(class_info) = host_object.as_any().downcast_ref::<ClassHostObject>() else {
        log!("class_copyMethodList: object {:?} is not a runtime class", cls);
        return Ptr::null();
    };

    let mut selectors = Vec::new();
    if selectors.try_reserve_exact(class_info.methods.len()).is_err() {
        log!("class_copyMethodList: unable to reserve selector list");
        return Ptr::null();
    }
    selectors.extend(class_info.methods.keys().copied());

    let Ok(count_u32) = u32::try_from(selectors.len()) else {
        log!("class_copyMethodList: method count exceeds the API count type");
        return Ptr::null();
    };
    let Ok(count) = GuestUSize::try_from(selectors.len()) else {
        log!("class_copyMethodList: method count exceeds guest addressable size");
        return Ptr::null();
    };
    if count == 0 {
        return Ptr::null();
    }

    let Some(element_count) = count.checked_add(1) else {
        return Ptr::null();
    };
    let Some(allocation_size) =
        element_count.checked_mul(guest_size_of::<MutPtr<method_t>>())
    else {
        return Ptr::null();
    };
    let list: MutPtr<MutPtr<method_t>> = env.mem.alloc(allocation_size).cast();
    if list.is_null() {
        return Ptr::null();
    }

    for (index, selector) in selectors.into_iter().enumerate() {
        let Ok(index) = GuestUSize::try_from(index) else {
            env.mem.free(list.cast());
            return Ptr::null();
        };
        let method = class_getInstanceMethod(env, cls, selector);
        if method.is_null() || env.mem.try_write(list + index, method).is_none() {
            env.mem.free(list.cast());
            return Ptr::null();
        }
    }
    if env.mem.try_write(list + count, Ptr::null()).is_none() {
        env.mem.free(list.cast());
        return Ptr::null();
    }
    if !out_count.is_null() && env.mem.try_write(out_count, count_u32).is_none() {
        env.mem.free(list.cast());
        return Ptr::null();
    }
    list
}

pub(super) fn class_getMethodImplementation(env: &mut Environment, cls: Class, name: SEL) -> IMP {
    let mut class = cls;
    loop {
        if class == nil {
            return IMP::guest_null();
        }

        let Some(host_object) = env.objc.get_host_object(class) else {
            log!(
                "class_getMethodImplementation: class {:?} is not registered; returning NULL",
                class
            );
            return IMP::guest_null();
        };

        if let Some(class_info) = host_object.as_any().downcast_ref::<ClassHostObject>() {
            let superclass = class_info.superclass;
            if let Some(method) = class_info.methods.get(&name) {
                return match &method.imp {
                    IMP::Guest(imp) => IMP::Guest(*imp),
                    // Host implementations are reached through objc_msgSend,
                    // which performs the normal dispatch and ABI forwarding.
                    IMP::Host(_) => {
                        match env.dyld.create_proc_address(
                            &mut env.mem,
                            &mut env.cpu,
                            "_objc_msgSend",
                        ) {
                            Ok(imp) => IMP::Guest(imp),
                            Err(_) => {
                                log!(
                                    "class_getMethodImplementation: unable to create objc_msgSend trampoline for {:?}; returning NULL",
                                    class
                                );
                                return IMP::guest_null();
                            }
                        }
                    },
                };
            }
            class = superclass;
        } else if let Some(fake) = host_object.as_any().downcast_ref::<FakeClass>() {
            log!(
                "class_getMethodImplementation: faked class \"{}\" ({:?}); returning NULL",
                fake.name,
                class
            );
            return IMP::guest_null();
        } else if let Some(unimplemented) =
            host_object.as_any().downcast_ref::<UnimplementedClass>()
        {
            panic!(
                "class_getMethodImplementation: class \"{}\" ({:?}) is unimplemented",
                unimplemented.name, class
            );
        } else {
            panic!(
                "class_getMethodImplementation: unsupported host-object type for class {:?}",
                class
            );
        }
    }
}

/// The `protocol_t*`s in a `protocol_list_t` (a count, then the pointers).
fn read_protocol_list(mem: &Mem, list: ConstPtr<GuestUSize>) -> Vec<ConstVoidPtr> {
    if list.is_null() {
        return Vec::new();
    }
    let count = mem.read(list);
    (1..=count)
        .map(|i| Ptr::from_bits(mem.read(list + i)))
        .collect()
}

/// A `protocol_t` is an isa, its name, then the protocols it inherits from.
fn protocol_name(mem: &Mem, protocol: ConstVoidPtr) -> String {
    let name: ConstPtr<u8> = Ptr::from_bits(mem.read(protocol.cast::<GuestUSize>() + 1));
    mem.cstr_at_utf8_owned(name).unwrap()
}

/// Whether the protocol is the named one or inherits from it.
fn protocol_includes(mem: &Mem, protocol: ConstVoidPtr, name: &str) -> bool {
    if protocol_name(mem, protocol) == name {
        return true;
    }
    let inherited: ConstPtr<GuestUSize> =
        Ptr::from_bits(mem.read(protocol.cast::<GuestUSize>() + 2));
    read_protocol_list(mem, inherited)
        .into_iter()
        .any(|parent| protocol_includes(mem, parent, name))
}
