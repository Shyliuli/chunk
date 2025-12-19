use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlanningModelConfig {
    pub provider: String,
    pub model: String,
    pub api_key: String,
    pub base_url: String,
    #[serde(default)]
    pub api_type: PlanningApiType,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum PlanningApiType {
    Responses,
    Chat,
}

impl Default for PlanningApiType {
    fn default() -> Self {
        PlanningApiType::Chat
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ExecutionMode {
    Api,
    Chatgpt,
}

impl Default for ExecutionMode {
    fn default() -> Self {
        ExecutionMode::Api
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExecutionModelConfig {
    pub provider: String,
    pub model: String,
    pub api_key: String,
    pub base_url: String,
    pub reasoning_effort: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    pub planning_model: PlanningModelConfig,
    pub execution_mode: ExecutionMode,
    #[serde(default)]
    pub execution_use_existing_config: bool,
    #[serde(default = "default_skip_git_repo_check")]
    pub execution_skip_git_repo_check: bool,
    #[serde(default = "default_codex_bypass_sandbox")]
    pub codex_bypass_sandbox: bool,
    pub execution_model: Option<ExecutionModelConfig>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            planning_model: PlanningModelConfig {
                provider: "openai".to_string(),
                model: "gpt-5.2-codex".to_string(),
                api_key: String::new(),
                base_url: "https://api.openai.com/v1".to_string(),
                api_type: PlanningApiType::Chat,
            },
            execution_mode: ExecutionMode::Api,
            execution_use_existing_config: false,
            execution_skip_git_repo_check: true,
            codex_bypass_sandbox: true,
            execution_model: Some(ExecutionModelConfig {
                provider: "openai".to_string(),
                model: "gpt-5.2-codex".to_string(),
                api_key: String::new(),
                base_url: "https://api.openai.com/v1".to_string(),
                reasoning_effort: "high".to_string(),
            }),
        }
    }
}

impl Config {
    pub fn load_or_default() -> io::Result<Self> {
        let path = Self::config_path()?;
        if !path.exists() {
            return Ok(Self::default());
        }
        let data = fs::read_to_string(path)?;
        let config = serde_json::from_str(&data)
            .map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err))?;
        Ok(config)
    }

    pub fn save(&self) -> io::Result<()> {
        let path = Self::config_path()?;
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let data = serde_json::to_string_pretty(self)
            .map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err))?;
        fs::write(path, data)?;
        Ok(())
    }

    pub fn config_path() -> io::Result<PathBuf> {
        let mut dir = Self::config_dir()?;
        dir.push("config.json");
        Ok(dir)
    }

    pub fn config_dir() -> io::Result<PathBuf> {
        let home = dirs::home_dir().ok_or_else(|| {
            io::Error::new(io::ErrorKind::NotFound, "failed to resolve home dir")
        })?;
        Ok(home.join(".chunk"))
    }

    pub fn needs_setup(&self) -> bool {
        let planning_ready = !self.planning_model.provider.is_empty()
            && !self.planning_model.model.is_empty()
            && !self.planning_model.api_key.is_empty()
            && !self.planning_model.base_url.is_empty();

        let execution_ready = match self.execution_mode {
            ExecutionMode::Api => {
                if self.execution_use_existing_config {
                    true
                } else {
                    self.execution_model.as_ref().map_or(false, |model| {
                        !model.provider.is_empty()
                            && !model.model.is_empty()
                            && !model.api_key.is_empty()
                            && !model.base_url.is_empty()
                            && !model.reasoning_effort.is_empty()
                    })
                }
            }
            ExecutionMode::Chatgpt => true,
        };

        !(planning_ready && execution_ready)
    }
}

fn default_skip_git_repo_check() -> bool {
    true
}

fn default_codex_bypass_sandbox() -> bool {
    true
}
