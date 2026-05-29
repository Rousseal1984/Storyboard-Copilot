use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use reqwest::Client;
use serde::Deserialize;
use serde_json::Value;
use tokio::sync::RwLock;
use tracing::{info, warn};

use crate::ai::error::AIError;
use crate::ai::{GenerateRequest, AIProvider};

const BASE_URL: &str = "https://api.apimart.ai/v1";
const POLL_INITIAL_DELAY_SECS: u64 = 10;
const POLL_INTERVAL_SECS: u64 = 3;
const POLL_MAX_ATTEMPTS: u32 = 40;

const SUPPORTED_MODELS: &[&str] = &["gpt-image-2", "gemini-3.1-flash-image-preview"];

pub struct APIMartProvider {
    client: Client,
    api_key: Arc<RwLock<Option<String>>>,
}

#[derive(Debug, Deserialize)]
#[allow(dead_code)]
struct OpenAIModelsResponse {
    data: Vec<OpenAIModelEntry>,
}

#[derive(Debug, Deserialize)]
#[allow(dead_code)]
struct OpenAIModelEntry {
    id: String,
}

#[derive(Debug, Deserialize)]
struct ImageGenerationResponse {
    #[allow(dead_code)]
    code: i32,
    data: Vec<ImageGenerationTaskEntry>,
}

#[derive(Debug, Deserialize)]
struct ImageGenerationTaskEntry {
    status: String,
    task_id: String,
}

#[derive(Debug, Deserialize)]
struct TaskStatusResponse {
    #[allow(dead_code)]
    code: i32,
    data: TaskStatusData,
}

#[derive(Debug, Deserialize)]
struct TaskStatusData {
    status: String,
    #[serde(default)]
    progress: i32,
    result: Option<TaskResult>,
    error: Option<TaskError>,
    cost: Option<f64>,
    actual_time: Option<u64>,
}

#[derive(Debug, Deserialize)]
struct TaskResult {
    images: Vec<TaskImage>,
}

#[derive(Debug, Deserialize)]
struct TaskImage {
    url: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct TaskError {
    message: Option<String>,
}

fn truncate_for_log(input: &str, max_chars: usize) -> String {
    if input.chars().count() <= max_chars {
        return input.to_string();
    }
    input.chars().take(max_chars).collect::<String>()
}

fn normalize_resolution(model: &str, resolution: &str) -> String {
    if model.contains("gpt-image-2") {
        resolution.to_lowercase()
    } else {
        resolution.to_string()
    }
}

impl APIMartProvider {
    pub fn new() -> Self {
        Self {
            client: Client::new(),
            api_key: Arc::new(RwLock::new(None)),
        }
    }

    async fn get_api_key(&self) -> Option<String> {
        let key = self.api_key.read().await;
        key.clone()
    }

    fn resolve_request_model(model: &str) -> &str {
        if model.contains("gpt-image-2") {
            "gpt-image-2"
        } else if model.contains("gemini-3.1-flash-image-preview") {
            "gemini-3.1-flash-image-preview"
        } else {
            model
        }
    }

    #[allow(dead_code)]
    async fn fetch_models_via_api(&self) -> Result<Vec<String>, AIError> {
        let api_key = self
            .get_api_key()
            .await
            .ok_or_else(|| AIError::InvalidRequest("API key not set".to_string()))?;

        let url = format!("{}/models", BASE_URL);
        info!("[APIMart] Fetching models from {}", url);

        let response = self
            .client
            .get(&url)
            .header("Authorization", format!("Bearer {}", api_key))
            .send()
            .await?;

        if !response.status().is_success() {
            let status = response.status();
            let error_text = response.text().await.unwrap_or_default();
            warn!(
                "[APIMart] Models fetch failed: HTTP {} - {}",
                status, error_text
            );
            return Err(AIError::Provider(format!(
                "Failed to fetch models: HTTP {} - {}",
                status,
                truncate_for_log(&error_text, 200)
            )));
        }

        let body: OpenAIModelsResponse = response.json().await?;
        let model_ids: Vec<String> = body
            .data
            .into_iter()
            .map(|entry| entry.id)
            .collect();

        info!(
            "[APIMart] Fetched {} models, {} supported",
            model_ids.len(),
            model_ids
                .iter()
                .filter(|id| SUPPORTED_MODELS.contains(&id.as_str()))
                .count()
        );

        Ok(model_ids)
    }

    async fn poll_task(&self, task_id: &str) -> Result<String, AIError> {
        let api_key = self
            .get_api_key()
            .await
            .ok_or_else(|| AIError::InvalidRequest("API key not set".to_string()))?;

        info!(
            "[APIMart] Waiting {}s before first poll for task {}",
            POLL_INITIAL_DELAY_SECS, task_id
        );
        tokio::time::sleep(Duration::from_secs(POLL_INITIAL_DELAY_SECS)).await;

        for attempt in 1..=POLL_MAX_ATTEMPTS {
            let url = format!("{}/tasks/{}", BASE_URL, task_id);
            let response = self
                .client
                .get(&url)
                .header("Authorization", format!("Bearer {}", api_key))
                .send()
                .await?;

            if !response.status().is_success() {
                let status = response.status();
                let error_text = response.text().await.unwrap_or_default();
                return Err(AIError::Provider(format!(
                    "Task poll failed: HTTP {} - {}",
                    status,
                    truncate_for_log(&error_text, 200)
                )));
            }

            let body: TaskStatusResponse = response.json().await?;
            let status = &body.data.status;

            info!(
                "[APIMart] Task {} status: {} (attempt {}/{}, progress {}%)",
                task_id, status, attempt, POLL_MAX_ATTEMPTS, body.data.progress
            );

            match status.as_str() {
                "completed" => {
                    let images = body
                        .data
                        .result
                        .ok_or_else(|| {
                            AIError::Provider("Task completed but no result data".to_string())
                        })?;
                    let image_url = images
                        .images
                        .first()
                        .and_then(|img| img.url.first())
                        .cloned()
                        .ok_or_else(|| {
                            AIError::Provider(
                                "Task completed but no image URL in result".to_string(),
                            )
                        })?;

                    info!(
                        "[APIMart] Task {} completed: {} (cost: {:?}, time: {:?}s)",
                        task_id,
                        truncate_for_log(&image_url, 120),
                        body.data.cost,
                        body.data.actual_time
                    );
                    return Ok(image_url);
                }
                "failed" => {
                    let error_msg = body
                        .data
                        .error
                        .and_then(|e| e.message)
                        .unwrap_or_else(|| "Unknown error".to_string());
                    return Err(AIError::TaskFailed(error_msg));
                }
                "submitted" | "processing" => {
                    tokio::time::sleep(Duration::from_secs(POLL_INTERVAL_SECS)).await;
                }
                unknown => {
                    warn!(
                        "[APIMart] Task {} unknown status: {}",
                        task_id, unknown
                    );
                    tokio::time::sleep(Duration::from_secs(POLL_INTERVAL_SECS)).await;
                }
            }
        }

        Err(AIError::TaskFailed(format!(
            "Task {} timed out after {} attempts",
            task_id, POLL_MAX_ATTEMPTS
        )))
    }
}

impl Default for APIMartProvider {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait::async_trait]
impl AIProvider for APIMartProvider {
    fn name(&self) -> &str {
        "apimart"
    }

    fn supports_model(&self, model: &str) -> bool {
        let request_model = Self::resolve_request_model(model);
        SUPPORTED_MODELS.contains(&request_model)
    }

    fn list_models(&self) -> Vec<String> {
        SUPPORTED_MODELS.iter().map(|m| m.to_string()).collect()
    }

    async fn set_api_key(&self, api_key: String) -> Result<(), AIError> {
        info!(
            "[APIMart] Setting API key: {}***{}",
            &api_key.chars().take(4).collect::<String>(),
            &api_key
                .chars()
                .rev()
                .take(2)
                .collect::<String>()
                .chars()
                .rev()
                .collect::<String>()
        );
        let mut key = self.api_key.write().await;
        *key = Some(api_key);
        Ok(())
    }

    async fn generate(&self, request: GenerateRequest) -> Result<String, AIError> {
        let api_key = self
            .get_api_key()
            .await
            .ok_or_else(|| AIError::InvalidRequest("API key not set".to_string()))?;

        let request_model = Self::resolve_request_model(&request.model);
        info!(
            "[APIMart] Generating with model: {}, prompt: {}, size: {}, aspect_ratio: {}",
            request_model,
            truncate_for_log(&request.prompt, 100),
            request.size,
            request.aspect_ratio
        );

        let resolution = if request.size.is_empty() || request.size == "auto" {
            None
        } else {
            Some(normalize_resolution(request_model, &request.size))
        };

        let size = if request.aspect_ratio.is_empty() || request.aspect_ratio == "auto" {
            "1:1".to_string()
        } else {
            request.aspect_ratio.clone()
        };

        let image_urls = request
            .reference_images
            .as_ref()
            .filter(|images| !images.is_empty())
            .map(|images| images.clone());

        let mut body_payload = HashMap::<&str, Value>::new();
        body_payload.insert("model", Value::String(request_model.to_string()));
        body_payload.insert("prompt", Value::String(request.prompt.clone()));
        body_payload.insert("size", Value::String(size.clone()));
        body_payload.insert("n", Value::Number(serde_json::Number::from(1)));

        if let Some(ref res) = resolution {
            body_payload.insert("resolution", Value::String(res.clone()));
        }
        if let Some(ref urls) = image_urls {
            if !urls.is_empty() {
                body_payload.insert(
                    "image_urls",
                    Value::Array(urls.iter().map(|u| Value::String(u.clone())).collect()),
                );
            }
        }

        if let Some(ref extra) = request.extra_params {
            for (key, value) in extra {
                if key == "google_search" || key == "google_image_search" {
                    body_payload.insert(key, value.clone());
                }
            }
        }

        let url = format!("{}/images/generations", BASE_URL);
        info!(
            "[APIMart] POST {} | model: {} | size: {} | resolution: {:?} | ref_images: {}",
            url,
            request_model,
            size,
            resolution,
            image_urls.as_ref().map(|u| u.len()).unwrap_or(0)
        );

        let response = self
            .client
            .post(&url)
            .header("Authorization", format!("Bearer {}", api_key))
            .header("Content-Type", "application/json")
            .json(&body_payload)
            .send()
            .await?;

        if !response.status().is_success() {
            let status = response.status();
            let error_text = response.text().await.unwrap_or_default();
            warn!(
                "[APIMart] Generation request failed: HTTP {} - {}",
                status,
                truncate_for_log(&error_text, 300)
            );
            return Err(AIError::Provider(format!(
                "API request failed: HTTP {} - {}",
                status,
                truncate_for_log(&error_text, 300)
            )));
        }

        let body: ImageGenerationResponse = response.json().await?;

        let task = body.data.first().ok_or_else(|| {
            AIError::Provider("Empty data array in generation response".to_string())
        })?;

        if task.status != "submitted" {
            return Err(AIError::Provider(format!(
                "Unexpected task status: {}",
                task.status
            )));
        }

        info!("[APIMart] Task submitted: {}", task.task_id);

        self.poll_task(&task.task_id).await
    }
}
