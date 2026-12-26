//! C interface to the MdSuite engine. The document crosses the boundary as
//! JSON, so an app only needs a JSON decoder to draw it.

use std::ffi::{c_char, CString};
use std::ptr;

/// Decode and parse a Markdown file. Returns a NUL-terminated JSON string that
/// the caller must release with [`mdsuite_free`], or null on failure.
///
/// # Safety
/// `input` must be null or point to `len` readable bytes.
#[no_mangle]
pub unsafe extern "C" fn mdsuite_parse(input: *const u8, len: usize) -> *mut c_char {
    let bytes = if len == 0 {
        &[]
    } else if input.is_null() {
        return ptr::null_mut();
    } else {
        std::slice::from_raw_parts(input, len)
    };
    let document = mdsuite_engine::parse(&mdsuite_engine::decode(bytes));
    // JSON escapes NUL characters, so the C string cannot be cut short.
    serde_json::to_vec(&document)
        .ok()
        .and_then(|json| CString::new(json).ok())
        .map_or(ptr::null_mut(), CString::into_raw)
}

/// Release a string returned by [`mdsuite_parse`]. Null is allowed.
///
/// # Safety
/// `json` must come from [`mdsuite_parse`] and must not be used again.
#[no_mangle]
pub unsafe extern "C" fn mdsuite_free(json: *mut c_char) {
    if !json.is_null() {
        drop(CString::from_raw(json));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::CStr;

    fn parse(input: &[u8]) -> String {
        unsafe {
            let json = mdsuite_parse(input.as_ptr(), input.len());
            let text = CStr::from_ptr(json).to_str().unwrap().to_owned();
            mdsuite_free(json);
            text
        }
    }

    /// The Apple apps decode this exact shape, so change both together.
    #[test]
    fn json_shape_is_stable() {
        assert_eq!(
            parse(b"# T\n\n1. [x](y)\\\n   ![a](b)\n\n---\n\n|h|\n|-:|\n|c|\n"),
            concat!(
                r##"{"blocks":[{"type":"heading","value":{"level":1,"id":"t","content":["##,
                r##"{"type":"text","value":{"text":"T","style":{"strong":false,"emphasis":false,"strikethrough":false,"code":false,"highlight":false,"color":null},"link":null}}]}},"##,
                r##"{"type":"list","value":{"start":1,"items":[{"checked":null,"blocks":[{"type":"paragraph","value":["##,
                r##"{"type":"text","value":{"text":"x","style":{"strong":false,"emphasis":false,"strikethrough":false,"code":false,"highlight":false,"color":null},"link":"y"}},"##,
                r##"{"type":"lineBreak"},{"type":"image","value":{"url":"b","alt":"a"}}]}]}]}},"##,
                r##"{"type":"rule"},"##,
                r##"{"type":"table","value":{"align":["right"],"##,
                r##""header":[[{"type":"text","value":{"text":"h","style":{"strong":false,"emphasis":false,"strikethrough":false,"code":false,"highlight":false,"color":null},"link":null}}]],"##,
                r##""rows":[[[{"type":"text","value":{"text":"c","style":{"strong":false,"emphasis":false,"strikethrough":false,"code":false,"highlight":false,"color":null},"link":null}}]]]}}]}"##,
            )
        );
    }

    #[test]
    fn json_shape_of_colors_is_stable() {
        assert_eq!(
            parse(b"> [!TIP]\n> ```js\n> let x\n> ```\n\n<font color=red>r</font>\n"),
            concat!(
                r##"{"blocks":[{"type":"quote","value":{"alert":"tip","blocks":[{"type":"code","value":{"lang":"js","tokens":["##,
                r##"{"kind":"keyword","text":"let"},{"kind":null,"text":" x"}]}}]}},"##,
                r##"{"type":"paragraph","value":[{"type":"text","value":{"text":"r","style":{"strong":false,"emphasis":false,"##,
                r##""strikethrough":false,"code":false,"highlight":false,"color":{"light":16711680,"dark":16711680}},"link":null}}]}]}"##,
            )
        );
    }

    #[test]
    fn accepts_empty_null_and_nul_bytes() {
        assert_eq!(parse(b""), r#"{"blocks":[]}"#);
        unsafe {
            assert!(mdsuite_parse(ptr::null(), 3).is_null());
            mdsuite_free(ptr::null_mut());
        }
        assert!(parse(b"```\na\0b\n```").contains("a"));
    }
}
