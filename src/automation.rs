use futures::future::join_all;
use leptos::ServerFnError;
use playwright::{api::Browser, Playwright};
use reqwest::{Client, StatusCode};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::fs::File;
use std::io::BufReader;
use tokio::time::{sleep, Duration};

use crate::models::{AutomateResponse, SiteAutomationResult};

const HF_MODEL: &str = "mistralai/Mistral-7B-Instruct-v0.3";
const TEMPLATE_PATH: &str = "templates.json";
const HF_MAX_RETRIES: usize = 2;

#[derive(Clone, Copy)]
struct SiteConfig {
    url: &'static str,
    selectors: &'static [&'static str],
    template_key: &'static str,
    submit_selector: &'static str,
    result_selector: &'static str,
}

const SITES: &[SiteConfig] = &[
    SiteConfig {
        url: "https://quotes.toscrape.com/login",
        selectors: &["input[name=\"username\"]", "input[name=\"password\"]"],
        template_key: "government_site",
        submit_selector: "input[type=\"submit\"]",
        result_selector: ".error, .logout, body",
    },
    SiteConfig {
        url: "https://httpbin.org/forms/post",
        selectors: &[
            "input[name=\"custname\"]",
            "input[name=\"custtel\"]",
            "input[name=\"custemail\"]",
            "textarea[name=\"comments\"]",
        ],
        template_key: "utility_site",
        submit_selector: "button[type=\"submit\"]",
        result_selector: "body",
    },
];

#[derive(Default)]
struct AiAdvice {
    mappings: HashMap<String, String>,
    corrections: HashMap<String, String>,
    helpers: Vec<String>,
    summary: Option<String>,
}

pub async fn run_automation_workflow() -> Result<AutomateResponse, ServerFnError> {
    let templates = load_templates(TEMPLATE_PATH).unwrap_or_default();
    let user_overrides = default_user_overrides();
    let hf_token = std::env::var("HF_TOKEN").ok();
    let hf_client = Client::new();

    let playwright = Playwright::initialize().await.map_err(server_error)?;
    playwright.prepare().map_err(server_error)?;

    let browser = playwright
        .chromium()
        .launcher()
        .headless(true)
        .launch()
        .await
        .map_err(server_error)?;

    let site_jobs = SITES.iter().map(|site| {
        let template = templates
            .get(site.template_key)
            .cloned()
            .unwrap_or_default();
        automate_site(
            &browser,
            *site,
            template,
            user_overrides.clone(),
            hf_client.clone(),
            hf_token.clone(),
        )
    });

    let site_results = join_all(site_jobs).await;
    browser.close().await.map_err(server_error)?;

    let mut response = AutomateResponse {
        status: "completed".to_string(),
        ai_summary: String::new(),
        corrections: Vec::new(),
        helpers: Vec::new(),
        results: site_results,
        error: None,
    };

    for result in &response.results {
        response.corrections.extend(result.corrections.clone());
        response.helpers.extend(result.helpers.clone());
    }

    let total = response.results.len();
    let failed = response
        .results
        .iter()
        .filter(|result| result.error.is_some())
        .count();
    let succeeded = total.saturating_sub(failed);

    response.ai_summary = format!(
        "Processed {total} site(s): {succeeded} succeeded, {failed} completed with issues."
    );

    if failed > 0 {
        response.status = "completed_with_errors".to_string();
    }

    Ok(response)
}

async fn automate_site(
    browser: &Browser,
    site: SiteConfig,
    template: HashMap<String, String>,
    user_overrides: HashMap<String, String>,
    hf_client: Client,
    hf_token: Option<String>,
) -> SiteAutomationResult {
    let mut result = SiteAutomationResult {
        url: site.url.to_string(),
        template_key: site.template_key.to_string(),
        ..SiteAutomationResult::default()
    };

    let context = match browser.context_builder().build().await {
        Ok(context) => context,
        Err(error) => {
            result.error = Some(format!("Context error: {error}"));
            return result;
        }
    };

    let page = match context.new_page().await {
        Ok(page) => page,
        Err(error) => {
            result.error = Some(format!("Page creation error: {error}"));
            let _ = context.close().await;
            return result;
        }
    };

    if let Err(error) = page.goto_builder(site.url).goto().await {
        result.error = Some(format!("Navigation error: {error}"));
        let _ = context.close().await;
        return result;
    }

    let mut detected_fields: Vec<(String, String)> = Vec::new();
    for selector in site.selectors {
        let field = match page.query_selector(selector).await {
            Ok(field) => field,
            Err(error) => {
                result
                    .helpers
                    .push(format!("Selector '{selector}' lookup failed: {error}"));
                continue;
            }
        };

        let Some(field) = field else {
            continue;
        };

        match field.get_attribute("name").await {
            Ok(Some(name)) if !name.trim().is_empty() => {
                detected_fields.push(((*selector).to_string(), name));
            }
            Ok(_) => {}
            Err(error) => {
                result.helpers.push(format!(
                    "Failed reading name attribute for '{selector}': {error}"
                ));
            }
        }
    }

    if detected_fields.is_empty() {
        result.error = Some("No fields detected for configured selectors.".to_string());
        let _ = context.close().await;
        return result;
    }

    result.detected_fields = detected_fields
        .iter()
        .map(|(_, field_name)| field_name.clone())
        .collect();

    let mut fill_data = template;
    fill_data.extend(user_overrides);

    let ai_advice = if let Some(token) = hf_token.as_deref() {
        match request_ai_advice(&hf_client, token, &detected_fields, &fill_data).await {
            Ok(advice) => advice,
            Err(error) => {
                result.helpers.push(format!(
                    "HF inference fallback: {error}. Using template and override data directly."
                ));
                AiAdvice::default()
            }
        }
    } else {
        result
            .helpers
            .push("HF_TOKEN not set. Skipping AI mapping and using local data only.".to_string());
        AiAdvice::default()
    };

    if let Some(summary) = ai_advice.summary.clone() {
        if !summary.trim().is_empty() {
            result.ai_summary = Some(summary);
        }
    }

    for helper in &ai_advice.helpers {
        result.helpers.push(helper.clone());
    }

    for (field, value) in &ai_advice.corrections {
        fill_data.insert(field.clone(), value.clone());
        result.corrections.push(format!("{field} -> {value}"));
    }

    for (selector, field_name) in &detected_fields {
        let value = ai_advice
            .mappings
            .get(field_name)
            .cloned()
            .or_else(|| fill_data.get(field_name).cloned())
            .unwrap_or_default();

        if value.is_empty() {
            continue;
        }

        match page.fill_builder(selector, &value).fill().await {
            Ok(()) => {
                result
                    .submitted_values
                    .insert(field_name.to_string(), value.to_string());
            }
            Err(error) => {
                result
                    .helpers
                    .push(format!("Could not fill field '{field_name}': {error}"));
            }
        }
    }

    if let Err(error) = page.click_builder(site.submit_selector).click().await {
        result.helpers.push(format!(
            "Submit click failed on '{}': {error}",
            site.submit_selector
        ));
    }

    if let Err(error) = page
        .wait_for_selector_builder(site.result_selector)
        .timeout(5000.0)
        .wait_for_selector()
        .await
    {
        result.helpers.push(format!(
            "Result selector '{}' did not appear in time: {error}",
            site.result_selector
        ));
    }

    if let Ok(title) = page.title().await {
        result.gathered.insert("page_title".to_string(), title);
    }
    if let Ok(url) = page.url() {
        result.gathered.insert("final_url".to_string(), url);
    }
    if let Ok(Some(text)) = page.text_content(site.result_selector, Some(2500.0)).await {
        let excerpt = compact_excerpt(&text);
        if !excerpt.is_empty() {
            result
                .gathered
                .insert("result_excerpt".to_string(), excerpt.to_string());
        }
    }

    let _ = context.close().await;
    result
}

async fn request_ai_advice(
    client: &Client,
    hf_token: &str,
    detected_fields: &[(String, String)],
    fill_data: &HashMap<String, String>,
) -> Result<AiAdvice, String> {
    let field_list = detected_fields
        .iter()
        .map(|(_, field_name)| field_name.as_str())
        .collect::<Vec<_>>()
        .join(", ");
    let data_list = fill_data
        .iter()
        .map(|(field, value)| format!("{field}: {value}"))
        .collect::<Vec<_>>()
        .join("\n");

    let prompt = format!(
        "[INST]Detected form fields: {field_list}\nData source:\n{data_list}\n\nMap source data into fields and return JSON only with this schema:\n{{\"mappings\":{{\"field\":\"value\"}},\"helpers\":[{{\"field\":\"name\",\"message\":\"text\"}}],\"corrections\":[{{\"field\":\"name\",\"fixed_value\":\"value\"}}],\"summary\":\"short summary\"}}\n\nRules:\n1) Output only valid JSON.\n2) Keep keys lowercase.\n3) Include only relevant fields.[/INST]"
    );

    let body = json!({
        "inputs": prompt,
        "parameters": {
            "max_new_tokens": 400,
            "temperature": 0.3,
            "return_full_text": false
        }
    });

    for attempt in 0..=HF_MAX_RETRIES {
        let response = client
            .post(format!(
                "https://api-inference.huggingface.co/models/{HF_MODEL}"
            ))
            .header("Authorization", format!("Bearer {hf_token}"))
            .json(&body)
            .send()
            .await
            .map_err(|error| format!("HF request error: {error}"))?;

        if matches!(
            response.status(),
            StatusCode::TOO_MANY_REQUESTS | StatusCode::SERVICE_UNAVAILABLE
        ) && attempt < HF_MAX_RETRIES
        {
            sleep(Duration::from_secs((attempt + 1) as u64)).await;
            continue;
        }

        if !response.status().is_success() {
            let status = response.status();
            let payload = response.text().await.unwrap_or_default();
            return Err(format!("HF status {status}: {payload}"));
        }

        let payload: Value = response
            .json()
            .await
            .map_err(|error| format!("HF response JSON error: {error}"))?;

        if let Some(error) = payload.get("error").and_then(Value::as_str) {
            return Err(format!("HF error: {error}"));
        }

        let generated_text = payload
            .as_array()
            .and_then(|rows| rows.first())
            .and_then(|row| row.get("generated_text"))
            .and_then(Value::as_str)
            .ok_or_else(|| format!("Unexpected HF payload: {payload}"))?;

        return parse_ai_output(generated_text);
    }

    Err("HF retries exhausted.".to_string())
}

fn parse_ai_output(raw_output: &str) -> Result<AiAdvice, String> {
    let json_blob = extract_json_blob(raw_output)
        .ok_or_else(|| format!("Could not find JSON object in AI output: {raw_output}"))?;
    let parsed: Value =
        serde_json::from_str(&json_blob).map_err(|error| format!("Invalid AI JSON: {error}"))?;

    let mut advice = AiAdvice::default();

    if let Some(mappings) = parsed.get("mappings").and_then(Value::as_object) {
        for (field, value) in mappings {
            if let Some(mapped_value) = value_to_string(value) {
                advice.mappings.insert(field.to_string(), mapped_value);
            }
        }
    }

    if let Some(corrections) = parsed.get("corrections").and_then(Value::as_array) {
        for correction in corrections {
            let Some(object) = correction.as_object() else {
                continue;
            };
            let field = object
                .get("field")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let value = object
                .get("fixed_value")
                .and_then(value_to_string)
                .unwrap_or_default();
            if !field.is_empty() && !value.is_empty() {
                advice.corrections.insert(field.to_string(), value);
            }
        }
    }

    if let Some(helpers) = parsed.get("helpers").and_then(Value::as_array) {
        for helper in helpers {
            if let Some(message) = helper.as_str() {
                if !message.trim().is_empty() {
                    advice.helpers.push(message.to_string());
                }
                continue;
            }

            let Some(object) = helper.as_object() else {
                continue;
            };
            let field = object
                .get("field")
                .and_then(Value::as_str)
                .unwrap_or("field");
            let message = object
                .get("message")
                .or_else(|| object.get("suggestion message"))
                .and_then(Value::as_str)
                .unwrap_or_default();
            if !message.trim().is_empty() {
                advice.helpers.push(format!("{field}: {message}"));
            }
        }
    }

    advice.summary = parsed
        .get("summary")
        .and_then(Value::as_str)
        .map(|summary| summary.to_string());

    Ok(advice)
}

fn extract_json_blob(raw_output: &str) -> Option<String> {
    let trimmed = raw_output.trim();
    if trimmed.starts_with('{') && trimmed.ends_with('}') {
        return Some(trimmed.to_string());
    }

    let start = trimmed.find('{')?;
    let end = trimmed.rfind('}')?;
    if end <= start {
        return None;
    }
    Some(trimmed[start..=end].to_string())
}

fn value_to_string(value: &Value) -> Option<String> {
    match value {
        Value::String(text) => Some(text.to_string()),
        Value::Number(number) => Some(number.to_string()),
        Value::Bool(flag) => Some(flag.to_string()),
        _ => None,
    }
}

fn compact_excerpt(input: &str) -> String {
    input
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .take(4)
        .collect::<Vec<_>>()
        .join(" ")
}

fn default_user_overrides() -> HashMap<String, String> {
    HashMap::from([
        ("name".to_string(), "Override Name".to_string()),
        ("username".to_string(), "admin".to_string()),
        ("password".to_string(), "admin".to_string()),
    ])
}

fn load_templates(
    path: &str,
) -> Result<HashMap<String, HashMap<String, String>>, Box<dyn std::error::Error>> {
    let file = File::open(path)?;
    let reader = BufReader::new(file);
    let json: Value = serde_json::from_reader(reader)?;

    let mut templates = HashMap::new();
    if let Value::Object(entries) = json {
        for (template_key, raw_template) in entries {
            let Value::Object(fields) = raw_template else {
                continue;
            };
            let template = fields
                .into_iter()
                .filter_map(|(field, value)| value.as_str().map(|text| (field, text.to_string())))
                .collect::<HashMap<_, _>>();
            if !template.is_empty() {
                templates.insert(template_key, template);
            }
        }
    }

    Ok(templates)
}

fn server_error<E: std::fmt::Display>(error: E) -> ServerFnError {
    ServerFnError::ServerError(error.to_string())
}
