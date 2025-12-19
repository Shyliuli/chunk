use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Stdio;

use serde_json::json;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::Command;
use tokio::sync::{mpsc, oneshot};

use crate::config::{ExecutionMode, ExecutionModelConfig};
use crate::storage::{Plan, ResultStatus, TaskFile, TaskResult};
use crate::template::render_agents_md;

pub enum ExecutorEvent {
    Stdout(String),
    Stderr(String),
    Finished(TaskResult),
    Failed(String),
    Canceled,
}

#[derive(Clone)]
pub struct ExecutionFile {
    pub source_path: PathBuf,
    pub task_file: TaskFile,
    pub is_dir: bool,
}

pub struct ExecutionRequest {
    pub goal: String,
    pub plan: Plan,
    pub files: Vec<ExecutionFile>,
    pub workspace: PathBuf,
    pub execution_mode: ExecutionMode,
    pub use_existing_config: bool,
    pub skip_git_repo_check: bool,
    pub codex_bypass_sandbox: bool,
    pub use_existing_agents_md: bool,
    pub execution_model: Option<ExecutionModelConfig>,
}

pub struct Executor;

impl Executor {
    pub fn new() -> Self {
        Self
    }

    pub async fn run(
        &self,
        request: ExecutionRequest,
        event_tx: mpsc::UnboundedSender<ExecutorEvent>,
        mut cancel_rx: oneshot::Receiver<()>,
    ) {
        if let Err(err) = prepare_workspace(&request) {
            let _ = event_tx.send(ExecutorEvent::Failed(format!(
                "准备工作目录失败: {}",
                err
            )));
            return;
        }

        if matches!(request.execution_mode, ExecutionMode::Api) && !request.use_existing_config {
            if let Some(model) = request.execution_model.as_ref() {
                if let Err(err) = write_codex_config(model) {
                    let _ = event_tx.send(ExecutorEvent::Failed(format!(
                        "写入Codex配置失败: {}",
                        err
                    )));
                    return;
                }
            } else {
                let _ = event_tx.send(ExecutorEvent::Failed(
                    "执行模式为API但未配置执行模型".to_string(),
                ));
                return;
            }
        }

        let mut command = Command::new("codex");
        command.arg("exec");
        if request.skip_git_repo_check {
            command.arg("--skip-git-repo-check");
        }
        if request.codex_bypass_sandbox {
            command.arg("--dangerously-bypass-approvals-and-sandbox");
        }
        command.current_dir(&request.workspace);
        command.stdin(Stdio::piped());
        command.stdout(Stdio::piped());
        command.stderr(Stdio::piped());

        let mut child = match command.spawn() {
            Ok(child) => child,
            Err(err) => {
                let _ = event_tx.send(ExecutorEvent::Failed(format!(
                    "启动Codex失败: {}",
                    err
                )));
                return;
            }
        };

        if let Some(mut stdin) = child.stdin.take() {
            let prompt = match tokio::fs::read_to_string(request.workspace.join("AGENTS.md")).await {
                Ok(content) => content,
                Err(_) => "请按照当前目录中的 AGENTS.md 执行任务。".to_string(),
            };
            let _ = tokio::spawn(async move {
                let _ = stdin.write_all(prompt.as_bytes()).await;
                let _ = stdin.write_all(b"\n").await;
            });
        }

        let stdout = child.stdout.take();
        let stderr = child.stderr.take();
        if stdout.is_none() || stderr.is_none() {
            let _ = event_tx.send(ExecutorEvent::Failed(
                "无法捕获Codex输出".to_string(),
            ));
            return;
        }

        let stdout_log = request.workspace.join("codex_stdout.log");
        let stderr_log = request.workspace.join("codex_stderr.log");
        let stdout_file = tokio::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&stdout_log)
            .await
            .ok();
        let stderr_file = tokio::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&stderr_log)
            .await
            .ok();

        let stdout_task = tokio::spawn(read_stream(
            stdout.unwrap(),
            event_tx.clone(),
            true,
            stdout_file,
        ));
        let stderr_task = tokio::spawn(read_stream(
            stderr.unwrap(),
            event_tx.clone(),
            false,
            stderr_file,
        ));

        let wait_result = tokio::select! {
            _ = &mut cancel_rx => {
                let _ = child.kill().await;
                let _ = event_tx.send(ExecutorEvent::Canceled);
                return;
            }
            status = child.wait() => status,
        };

        let _ = stdout_task.await;
        let _ = stderr_task.await;

        let status = match wait_result {
            Ok(status) => status,
            Err(err) => {
                let _ = event_tx.send(ExecutorEvent::Failed(format!(
                    "Codex执行异常: {}",
                    err
                )));
                return;
            }
        };

        let result_path = request.workspace.join("result.txt");
        if !status.success() {
            if result_path.exists() {
                let result = match read_result_file(&request.workspace) {
                    Ok(result) => result,
                    Err(err) => TaskResult {
                        status: ResultStatus::Unknown,
                        message: format!("读取result.txt失败: {}", err),
                    },
                };
                let _ = event_tx.send(ExecutorEvent::Finished(result));
                return;
            }

            let code = status
                .code()
                .map(|c| c.to_string())
                .unwrap_or_else(|| "未知".to_string());
            let stderr_tail = tail_log(&stderr_log, 40);
            let mut message = format!(
                "Codex退出码: {}，未生成result.txt。请检查Codex输出日志或确认已登录/配置API。",
                code
            );
            if let Some(tail) = stderr_tail {
                if !tail.trim().is_empty() {
                    message.push_str("\n---\n最近stderr输出:\n");
                    message.push_str(&tail);
                }
            }
            let _ = event_tx.send(ExecutorEvent::Finished(TaskResult {
                status: ResultStatus::Error,
                message,
            }));
            return;
        }

        if !result_path.exists() {
            let _ = event_tx.send(ExecutorEvent::Finished(TaskResult {
                status: ResultStatus::Unknown,
                message: "result.txt 不存在，Codex可能未完成任务".to_string(),
            }));
            return;
        }

        let result = match read_result_file(&request.workspace) {
            Ok(result) => result,
            Err(err) => TaskResult {
                status: ResultStatus::Unknown,
                message: format!("读取result.txt失败: {}", err),
            },
        };

        let _ = event_tx.send(ExecutorEvent::Finished(result));
    }
}

async fn read_stream(
    stream: impl tokio::io::AsyncRead + Unpin,
    event_tx: mpsc::UnboundedSender<ExecutorEvent>,
    is_stdout: bool,
    mut file: Option<tokio::fs::File>,
) {
    let mut reader = BufReader::new(stream).lines();
    while let Ok(Some(line)) = reader.next_line().await {
        if let Some(ref mut file) = file {
            let _ = file.write_all(line.as_bytes()).await;
            let _ = file.write_all(b"\n").await;
        }
        let event = if is_stdout {
            ExecutorEvent::Stdout(line)
        } else {
            ExecutorEvent::Stderr(line)
        };
        let _ = event_tx.send(event);
    }
}

fn prepare_workspace(request: &ExecutionRequest) -> io::Result<()> {
    let input_dir = request.workspace.join("input");
    fs::create_dir_all(&input_dir)?;

    for file in &request.files {
        let target = request.workspace.join(&file.task_file.path);
        if file.is_dir {
            copy_dir_recursive(&file.source_path, &target)?;
        } else {
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::copy(&file.source_path, &target)?;
        }
    }

    let agents_path = request.workspace.join("AGENTS.md");
    if !(request.use_existing_agents_md && agents_path.exists()) {
        let agents = render_agents_md(
            &request.goal,
            &request.plan,
            &request
                .files
                .iter()
                .map(|f| f.task_file.clone())
                .collect::<Vec<_>>(),
        );
        fs::write(agents_path, agents)?;
    }

    Ok(())
}

fn copy_dir_recursive(from: &Path, to: &Path) -> io::Result<()> {
    if !to.exists() {
        fs::create_dir_all(to)?;
    }
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let file_type = entry.file_type()?;
        let target_path = to.join(entry.file_name());
        if file_type.is_dir() {
            copy_dir_recursive(&entry.path(), &target_path)?;
        } else if file_type.is_file() {
            fs::copy(entry.path(), target_path)?;
        }
    }
    Ok(())
}

fn write_codex_config(model: &ExecutionModelConfig) -> io::Result<()> {
    let home = dirs::home_dir().ok_or_else(|| {
        io::Error::new(io::ErrorKind::NotFound, "failed to resolve home dir")
    })?;
    let codex_dir = home.join(".codex");
    fs::create_dir_all(&codex_dir)?;

    let key_name = format!("{}_API_KEY", model.provider.to_uppercase().replace('-', "_"));
    let auth_json = json!({ key_name: model.api_key });
    fs::write(codex_dir.join("auth.json"), serde_json::to_string_pretty(&auth_json)?)?;

    let config = format!(
        "model_provider = \"{provider}\"\nmodel = \"{model}\"\nmodel_reasoning_effort = \"{effort}\"\nnetwork_access = \"enabled\"\ndisable_response_storage = true\nwindows_wsl_setup_acknowledged = true\nmodel_verbosity = \"high\"\n\n[model_providers.{provider}]\nname = \"{provider}\"\nbase_url = \"{base_url}\"\nwire_api = \"responses\"\nrequires_openai_auth = true\n",
        provider = model.provider,
        model = model.model,
        effort = model.reasoning_effort,
        base_url = model.base_url
    );
    fs::write(codex_dir.join("config.toml"), config)?;

    Ok(())
}

fn read_result_file(workspace: &Path) -> io::Result<TaskResult> {
    let path = workspace.join("result.txt");
    let content = fs::read_to_string(path)?;
    let mut lines = content.lines();
    let first = lines.next().unwrap_or_default().trim();
    let rest = lines.collect::<Vec<_>>().join("\n");

    let status = if first.starts_with("Ok") {
        ResultStatus::Ok
    } else if first.starts_with("Error") {
        ResultStatus::Error
    } else {
        ResultStatus::Unknown
    };

    let message = if rest.is_empty() {
        first.to_string()
    } else {
        rest
    };

    Ok(TaskResult { status, message })
}

fn tail_log(path: &Path, max_lines: usize) -> Option<String> {
    let content = std::fs::read_to_string(path).ok()?;
    let lines: Vec<&str> = content.lines().collect();
    if lines.is_empty() {
        return None;
    }
    let start = lines.len().saturating_sub(max_lines);
    Some(lines[start..].join("\n"))
}
