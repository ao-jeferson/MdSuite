//! The engine for `Engine.kt`. The document crosses over as JSON.

use std::panic::catch_unwind;

use jni::objects::{JByteArray, JObject};
use jni::sys::jbyteArray;
use jni::JNIEnv;

/// Decode and parse a Markdown file. Returns JSON in UTF-8, or null on failure.
#[no_mangle]
pub extern "system" fn Java_io_github_ao_1jeferson_mdsuite_Engine_parse<'a>(
    env: JNIEnv<'a>,
    _engine: JObject<'a>,
    input: JByteArray<'a>,
) -> jbyteArray {
    let json = env.convert_byte_array(&input).ok().and_then(|bytes| {
        catch_unwind(|| {
            let document = mdsuite_engine::parse(&mdsuite_engine::decode(&bytes));
            serde_json::to_vec(&document).ok()
        })
        .ok()?
    });
    json.and_then(|json| env.byte_array_from_slice(&json).ok())
        .map_or(std::ptr::null_mut(), JByteArray::into_raw)
}
