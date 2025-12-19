use serde::Deserialize;
use serde_json::Value;

use crate::config::{PlanningApiType, PlanningModelConfig};
use crate::storage::{Plan, PlanTask};

#[derive(Debug)]
pub struct PlannerError {
    pub message: String,
}

impl std::fmt::Display for PlannerError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl std::error::Error for PlannerError {}

#[derive(Clone)]
pub struct Planner {
    client: reqwest::Client,
}

impl Planner {
    pub fn new() -> Self {
        Self {
            client: reqwest::Client::new(),
        }
    }

    pub async fn plan(
        &self,
        config: &PlanningModelConfig,
        goal: &str,
    ) -> Result<Plan, PlannerError> {
        let prompt = build_prompt(goal);
        let response = match config.api_type {
            PlanningApiType::Chat => {
                let url = format!("{}/chat/completions", config.base_url.trim_end_matches('/'));
                self.client
                    .post(url)
                    .bearer_auth(&config.api_key)
                    .json(&serde_json::json!({
                        "model": config.model,
                        "messages": [
                            {
                                "role": "system",
                                "content": "你是一个专业任务规划助手，必须输出严格JSON。"
                            },
                            {
                                "role": "user",
                                "content": prompt
                            }
                        ]
                    }))
                    .send()
                    .await
            }
            PlanningApiType::Responses => {
                let url = format!("{}/responses", config.base_url.trim_end_matches('/'));
                self.client
                    .post(url)
                    .bearer_auth(&config.api_key)
                    .json(&serde_json::json!({
                        "model": config.model,
                        "input": prompt,
                    }))
                    .send()
                    .await
            }
        }
        .map_err(|err| PlannerError {
            message: format!("请求规划模型失败: {}", err),
        })?;

        if !response.status().is_success() {
            let status = response.status();
            let body = response.text().await.unwrap_or_default();
            return Err(PlannerError {
                message: format!("规划模型返回错误 {}: {}", status, body),
            });
        }

        let value: Value = response.json().await.map_err(|err| PlannerError {
            message: format!("解析规划模型响应失败: {}", err),
        })?;

        let raw_text = extract_text(&value).ok_or_else(|| PlannerError {
            message: "规划模型未返回文本结果".to_string(),
        })?;

        let json_text = extract_json(&raw_text).ok_or_else(|| PlannerError {
            message: format!("规划结果不是有效JSON: {}", raw_text),
        })?;

        let parsed: PlannerResponse = serde_json::from_str(&json_text).map_err(|err| {
            PlannerError {
                message: format!("解析规划JSON失败: {}", err),
            }
        })?;

        let tasks = parsed
            .tasks
            .into_iter()
            .enumerate()
            .map(|(idx, task)| PlanTask {
                order: (idx + 1) as u32,
                description: task.description,
            })
            .collect();

        Ok(Plan {
            role: parsed.role,
            tasks,
            constraints: parsed.constraints,
        })
    }
}

#[derive(Debug, Deserialize)]
struct PlannerResponse {
    role: String,
    tasks: Vec<PlannerTask>,
    #[serde(default)]
    constraints: Option<String>,
}

#[derive(Debug, Deserialize)]
struct PlannerTask {
    description: String,
}

fn build_prompt(goal: &str) -> String {
    format!(
        "你是一个专业任务规划助手。请根据目标输出严格JSON（不要额外文本）。\n\n目标: {goal}\n\n输出格式：\n{{\n  \"role\": \"...\",\n  \"tasks\": [\n    {{\"description\": \"...\"}}\n  ],\n  \"constraints\": \"...（可选）\"\n}}\n\n要求：\n- tasks 必须是可执行的子任务\n- 每个任务控制在人类30分钟内可完成的工作量\n- 仅输出JSON。"
    )
}

fn extract_text(value: &Value) -> Option<String> {
    if let Some(output) = value.get("output") {
        if let Some(arr) = output.as_array() {
            let mut texts = Vec::new();
            for item in arr {
                if let Some(content) = item.get("content") {
                    if let Some(content_arr) = content.as_array() {
                        for c in content_arr {
                            if c.get("type").and_then(|v| v.as_str()) == Some("output_text") {
                                if let Some(text) = c.get("text").and_then(|v| v.as_str()) {
                                    texts.push(text.to_string());
                                }
                            }
                        }
                    }
                }
            }
            if !texts.is_empty() {
                return Some(texts.join(""));
            }
        }
    }

    if let Some(output_text) = value.get("output_text").and_then(|v| v.as_str()) {
        return Some(output_text.to_string());
    }

    if let Some(choices) = value.get("choices").and_then(|v| v.as_array()) {
        for choice in choices {
            if let Some(text) = choice.get("text").and_then(|v| v.as_str()) {
                return Some(text.to_string());
            }
            if let Some(message) = choice.get("message") {
                if let Some(content) = message.get("content").and_then(|v| v.as_str()) {
                    return Some(content.to_string());
                }
            }
        }
    }

    None
}

fn extract_json(text: &str) -> Option<String> {
    let start = text.find('{')?;
    let end = text.rfind('}')?;
    if end <= start {
        return None;
    }
    Some(text[start..=end].to_string())
}
