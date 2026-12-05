use crate::core::{encode_svg, scan_frame};
use std::ffi::{c_char, CStr, CString};
use std::ptr;
use std::slice;

/// C-compatible result struct for direct FFI consumers (C, C++, Swift, Flutter dart:ffi)
#[repr(C)]
pub struct CircleCodeResultC {
    pub ok: i32,
    pub len: i32,
    pub chk: u8,
    pub rings: i32,
    pub density: f32,
    pub rot: f32,
    pub sep: f32,
    pub fixed: i32,
}

/// Encodes a null-terminated UTF-8 `payload` string into a heap-allocated SVG string.
/// Caller MUST free the returned pointer with `circlecode_free_string(ptr)`.
#[no_mangle]
pub unsafe extern "C" fn circlecode_encode_svg(
    payload_ptr: *const c_char,
    rings: usize,
    density: f32,
    loncle: i32,
    center_text_ptr: *const c_char,
) -> *mut c_char {
    if payload_ptr.is_null() {
        return ptr::null_mut();
    }
    let payload = match CStr::from_ptr(payload_ptr).to_str() {
        Ok(s) => s,
        Err(_) => return ptr::null_mut(),
    };
    let center = if center_text_ptr.is_null() {
        "Pay"
    } else {
        CStr::from_ptr(center_text_ptr).to_str().unwrap_or("Pay")
    };

    match encode_svg(payload, rings, density, loncle != 0, center) {
        Ok(svg) => CString::new(svg).unwrap_or_default().into_raw(),
        Err(_) => ptr::null_mut(),
    }
}

/// Writes `bytes` into `out_text_buf` (with NUL terminator) if `out_text_cap` is sufficient.
/// Returns `bytes.len() as i32` on success, or `-((bytes.len() + 1) as i32)` when the output
/// buffer is null or too small (never returning `bytes.len()` on truncation).
unsafe fn write_c_text_buffer(
    bytes: &[u8],
    out_text_buf: *mut u8,
    out_text_cap: usize,
) -> i32 {
    let required_cap = match bytes.len().checked_add(1) {
        Some(c) if c <= i32::MAX as usize => c,
        _ => return -1,
    };

    if out_text_buf.is_null() || out_text_cap < required_cap {
        if !out_text_buf.is_null() && out_text_cap > 0 {
            let copy_len = out_text_cap - 1;
            if copy_len > 0 {
                ptr::copy_nonoverlapping(bytes.as_ptr(), out_text_buf, copy_len);
            }
            *out_text_buf.add(copy_len) = 0;
        }
        return -(required_cap as i32);
    }

    if !bytes.is_empty() {
        ptr::copy_nonoverlapping(bytes.as_ptr(), out_text_buf, bytes.len());
    }
    *out_text_buf.add(bytes.len()) = 0;
    bytes.len() as i32
}

/// Scans an RGBA frame buffer and writes the decoded UTF-8 payload into `out_text_buf`.
/// Optionally writes metadata into `out_meta`.
///
/// Returns:
/// - `> 0`: actual number of UTF-8 bytes written (excluding NUL)
/// - `0`: no code detected (or empty payload when `out_meta.ok == 1`)
/// - `-1`: invalid input buffer / dimensions
/// - `< -1`: `out_text_buf` is null or too small; `-return` is the required capacity in bytes (including NUL)
#[no_mangle]
pub unsafe extern "C" fn circlecode_scan_rgba(
    rgba_ptr: *const u8,
    rgba_len: usize,
    width: usize,
    height: usize,
    aggressive: i32,
    out_text_buf: *mut u8,
    out_text_cap: usize,
    out_meta: *mut CircleCodeResultC,
) -> i32 {
    let expected_len = match width.checked_mul(height).and_then(|p| p.checked_mul(4)) {
        Some(len) if width > 0 && height > 0 => len,
        _ => return -1,
    };
    if rgba_ptr.is_null() || rgba_len < expected_len {
        return -1;
    }

    let rgba = slice::from_raw_parts(rgba_ptr, rgba_len);
    let res = scan_frame(rgba, width, height, aggressive != 0);

    if !out_meta.is_null() {
        (*out_meta) = CircleCodeResultC {
            ok: if res.ok { 1 } else { 0 },
            len: res.len as i32,
            chk: res.chk,
            rings: res.rings as i32,
            density: res.density,
            rot: res.rot,
            sep: res.sep,
            fixed: res.fixed as i32,
        };
    }

    if !res.ok {
        return 0;
    }

    if let Some(text) = res.text {
        return write_c_text_buffer(text.as_bytes(), out_text_buf, out_text_cap);
    }

    0
}

/// Scans an RGBA frame buffer and returns a heap-allocated null-terminated JSON string.
/// Caller MUST free the returned pointer with `circlecode_free_string(ptr)`.
#[no_mangle]
pub unsafe extern "C" fn circlecode_scan_rgba_json(
    rgba_ptr: *const u8,
    rgba_len: usize,
    width: usize,
    height: usize,
    aggressive: i32,
) -> *mut c_char {
    let expected_len = match width.checked_mul(height).and_then(|p| p.checked_mul(4)) {
        Some(len) if width > 0 && height > 0 => len,
        _ => {
            let err_json = r#"{"ok":false,"reason":"Invalid buffer size"}"#;
            return CString::new(err_json).unwrap().into_raw();
        }
    };
    if rgba_ptr.is_null() || rgba_len < expected_len {
        let err_json = r#"{"ok":false,"reason":"Invalid buffer size"}"#;
        return CString::new(err_json).unwrap().into_raw();
    }

    let rgba = slice::from_raw_parts(rgba_ptr, rgba_len);
    let res = scan_frame(rgba, width, height, aggressive != 0);
    let json = serde_json::to_string(&res)
        .unwrap_or_else(|_| r#"{"ok":false,"reason":"Serialization error"}"#.to_string());
    CString::new(json).unwrap_or_default().into_raw()
}

/// Frees a C string previously returned by `circlecode_scan_rgba_json` or `circlecode_encode_svg`.
#[no_mangle]
pub unsafe extern "C" fn circlecode_free_string(ptr: *mut c_char) {
    if !ptr.is_null() {
        let _ = CString::from_raw(ptr);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn write_c_text_buffer_fits_exactly() {
        let payload = b"hello";
        let mut buf = [0u8; 6];
        let ret = unsafe { write_c_text_buffer(payload, buf.as_mut_ptr(), buf.len()) };
        assert_eq!(ret, 5);
        assert_eq!(&buf[..5], b"hello");
        assert_eq!(buf[5], 0);
    }

    #[test]
    fn write_c_text_buffer_overflow_returns_negative_required_cap() {
        let payload = b"0123456789";
        let mut buf = [0xAAu8; 5];
        let ret = unsafe { write_c_text_buffer(payload, buf.as_mut_ptr(), buf.len()) };
        // Required capacity is 10 + 1 = 11, so -11 (never 10)
        assert_eq!(ret, -11);
        assert_eq!(&buf[..4], b"0123");
        assert_eq!(buf[4], 0);
    }

    #[test]
    fn write_c_text_buffer_null_or_zero_cap_returns_negative_required_cap() {
        let payload = b"abc";
        let ret_null = unsafe { write_c_text_buffer(payload, ptr::null_mut(), 16) };
        assert_eq!(ret_null, -4);

        let mut buf = [0u8; 1];
        let ret_zero = unsafe { write_c_text_buffer(payload, buf.as_mut_ptr(), 0) };
        assert_eq!(ret_zero, -4);
    }
}
