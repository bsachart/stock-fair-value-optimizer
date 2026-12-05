//! WebAssembly entry points exposing deterministic DCF & portfolio math to the browser.
//! Shares request/response types directly with the native server for exact parity.

use wasm_bindgen::prelude::*;

use crate::dcf::{EvaluateRequest, EvaluateResponse, default_sensitivity, evaluate};
use crate::portfolio::{PortfolioOptimizeRequest, optimize};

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

#[wasm_bindgen]
pub fn optimize_portfolio_json(req_json: &str) -> Result<String, JsValue> {
    let req: PortfolioOptimizeRequest =
        serde_json::from_str(req_json).map_err(|e| JsValue::from_str(&e.to_string()))?;
    let res = optimize(&req).map_err(|e| JsValue::from_str(&e.to_string()))?;
    serde_json::to_string(&res).map_err(|e| JsValue::from_str(&e.to_string()))
}
