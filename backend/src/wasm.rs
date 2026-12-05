//! WebAssembly entry point exposing `dcf::evaluate` + `dcf::default_sensitivity` to the browser.
//! Shares `EvaluateRequest` / `EvaluateResponse` directly with the native server for exact parity.

use wasm_bindgen::prelude::*;

use crate::dcf::{EvaluateRequest, EvaluateResponse, default_sensitivity, evaluate};

#[wasm_bindgen]
pub fn evaluate_dcf_json(req_json: &str) -> Result<String, JsValue> {
    let req: EvaluateRequest =
        serde_json::from_str(req_json).map_err(|e| JsValue::from_str(&e.to_string()))?;
    let valuation = evaluate(&req.baseline, &req.assumptions)
        .map_err(|e| JsValue::from_str(&e.to_string()))?;
    let sensitivity = default_sensitivity(&req.baseline, &req.assumptions)
        .map_err(|e| JsValue::from_str(&e.to_string()))?;
    serde_json::to_string(&EvaluateResponse {
        valuation,
        sensitivity,
    })
    .map_err(|e| JsValue::from_str(&e.to_string()))
}
