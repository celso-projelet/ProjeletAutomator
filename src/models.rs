use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct SiteAutomationResult {
    pub url: String,
    pub template_key: String,
    pub detected_fields: Vec<String>,
    pub submitted_values: HashMap<String, String>,
    pub gathered: HashMap<String, String>,
    pub corrections: Vec<String>,
    pub helpers: Vec<String>,
    pub ai_summary: Option<String>,
    pub error: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct AutomateResponse {
    pub status: String,
    pub ai_summary: String,
    pub corrections: Vec<String>,
    pub helpers: Vec<String>,
    pub results: Vec<SiteAutomationResult>,
    pub error: Option<String>,
}
