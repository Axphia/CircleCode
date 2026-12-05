use crate::core::scan_frame;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub fn scan_frame_wasm(
    rgba: &[u8],
    width: usize,
    height: usize,
    aggressive: bool,
) -> Result<JsValue, JsValue> {
    let total_pixels = width.saturating_mul(height);
    if rgba.len() < total_pixels.saturating_mul(4) {
        return Err(JsValue::from_str("Invalid buffer size"));
    }
    let res = scan_frame(rgba, width, height, aggressive);
    serde_wasm_bindgen::to_value(&res).map_err(|e| JsValue::from_str(&e.to_string()))
}
