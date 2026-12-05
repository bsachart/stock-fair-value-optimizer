//! WebAssembly entry point exposing `dcf::evaluate` + `dcf::default_sensitivity` to the browser.
//! Uses JSON serialization to guarantee byte-for-byte parity with the Axum HTTP API.

use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::*;

use crate::dcf::{
    Assumptions, CompanyBaseline, SensitivityGrid, Valuation, default_sensitivity, evaluate,
};

#[derive(Deserialize)]
struct EvaluateRequest {
    baseline: CompanyBaseline,
    assumptions: Assumptions,
}

#[derive(Serialize)]
struct EvaluateResponse {
    valuation: Valuation,
    sensitivity: SensitivityGrid,
}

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
