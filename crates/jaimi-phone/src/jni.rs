//! The one native call the Android app makes: `Core.call(byte[]): byte[]`, UTF-8 both ways (JNI's own string
//! functions use "modified UTF-8", which differs for emoji). Written against the JNI function table directly,
//! so the crate needs nothing outside the workspace; the positions are the ones in the NDK's jni.h.

use std::ffi::c_void;

/// `JNIEnv*`: a pointer to the pointer to the function table.
type Env = *mut *const *const c_void;
type Array = *mut c_void;

const GET_ARRAY_LENGTH: usize = 171;
const NEW_BYTE_ARRAY: usize = 176;
const GET_BYTE_ARRAY_REGION: usize = 200;
const SET_BYTE_ARRAY_REGION: usize = 208;

/// The function at `i` in the table, as the type the caller names.
///
/// # Safety
/// `env` is the JNIEnv the VM passed in, and `F` is the function's C signature in jni.h.
unsafe fn func<F: Copy>(env: Env, i: usize) -> F {
    unsafe {
        let table = *env;
        let f = *table.add(i);
        std::mem::transmute_copy(&f)
    }
}

/// Called by `io.github.kritsadagorn.jaimi.Core.call`.
///
/// # Safety
/// Called only by the VM, with its JNIEnv and a Java byte array (or null).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn Java_io_github_kritsadagorn_jaimi_Core_call(
    env: Env,
    _class: *mut c_void,
    req: Array,
) -> Array {
    unsafe {
        let len: extern "C" fn(Env, Array) -> i32 = func(env, GET_ARRAY_LENGTH);
        let get: extern "C" fn(Env, Array, i32, i32, *mut i8) = func(env, GET_BYTE_ARRAY_REGION);
        let new: extern "C" fn(Env, i32) -> Array = func(env, NEW_BYTE_ARRAY);
        let set: extern "C" fn(Env, Array, i32, i32, *const i8) = func(env, SET_BYTE_ARRAY_REGION);

        let n = if req.is_null() { 0 } else { len(env, req).max(0) };
        let mut buf = vec![0u8; n as usize];
        if n > 0 {
            get(env, req, 0, n, buf.as_mut_ptr().cast());
        }
        let text = String::from_utf8_lossy(&buf);
        let out = std::panic::catch_unwind(|| crate::handle(&text))
            .unwrap_or_else(|_| crate::json::Obj::new().str("error", "panic").end());
        let out = out.as_bytes();
        let arr = new(env, out.len() as i32);
        if !arr.is_null() {
            set(env, arr, 0, out.len() as i32, out.as_ptr().cast());
        }
        arr
    }
}
