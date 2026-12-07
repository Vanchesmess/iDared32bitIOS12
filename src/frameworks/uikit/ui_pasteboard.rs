/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! `UIPasteboard`.

use crate::dyld::{ConstantExports, HostConstant};
use crate::frameworks::foundation::{ns_array, ns_string};
use crate::mem::ConstVoidPtr;
use crate::objc::{objc_classes, ClassExports};
use crate::Environment;

fn get_type_list_string(env: &mut Environment) -> ConstVoidPtr {
    let types = vec![
        ns_string::get_static_str(env, "public.utf8-plain-text"),
        ns_string::get_static_str(env, "public.text"),
    ];
    ns_array::from_vec(env, types).cast().cast_const()
}

pub const CONSTANTS: ConstantExports = &[(
    "_UIPasteboardTypeListString",
    HostConstant::Custom(get_type_list_string),
)];

pub const CLASSES: ClassExports = objc_classes! {

(env, this, _cmd);

@implementation UIPasteboard: NSObject
// TODO
@end

};
