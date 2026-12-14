mod filters_tests;
mod layers_tests;
mod draw_liquify_tests;
mod text_vector_tests;
mod vector_pro_tests;
mod selection_tests;
mod document_io_tests;
mod ai_pro_tests;
mod numeric_safety_tests;

use std::sync::Arc;
use parking_lot::Mutex;
use serde_json::Value;
use super::{EngineCore, KastamonuEngine};
use super::types::EngineError;

pub(super) fn test_engine() -> KastamonuEngine {
    KastamonuEngine::from_shared(Arc::new(Mutex::new(EngineCore::new())))
}

pub(super) fn test_exec(eng: &KastamonuEngine, command_id: &str, params_json: &str) -> Result<String, EngineError> {
    let params: Value = serde_json::from_str(params_json)
        .map_err(|e| EngineError::InvalidParams { detail: e.to_string() })?;
    let mut guard = eng.core.lock();
    let val = guard
        .session
        .execute(command_id, params)
        .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
    guard.mark_full_dirty();
    Ok(val.to_string())
}
