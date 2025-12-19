use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::path::PathBuf;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TaskStatus {
    Pending,
    Planning,
    Ready,
    Running,
    Completed,
    Failed,
}

impl Default for TaskStatus {
    fn default() -> Self {
        TaskStatus::Pending
    }
}

impl TaskStatus {
    pub fn label(&self) -> &'static str {
        match self {
            TaskStatus::Pending => "待处理",
            TaskStatus::Planning => "规划中",
            TaskStatus::Ready => "待执行",
            TaskStatus::Running => "执行中",
            TaskStatus::Completed => "已完成",
            TaskStatus::Failed => "失败",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ResultStatus {
    Ok,
    Error,
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaskFile {
    pub name: String,
    pub size: u64,
    pub path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlanTask {
    pub order: u32,
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Plan {
    pub role: String,
    pub tasks: Vec<PlanTask>,
    pub constraints: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaskResult {
    pub status: ResultStatus,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Task {
    pub id: String,
    pub goal: String,
    pub status: TaskStatus,
    pub created_at: String,
    pub files: Vec<TaskFile>,
    pub plan: Option<Plan>,
    pub result: Option<TaskResult>,
}

pub struct Storage {
    root: PathBuf,
}

impl Storage {
    pub fn new() -> io::Result<Self> {
        let root = Self::default_root()?;
        let tasks_dir = root.join("tasks");
        fs::create_dir_all(&tasks_dir)?;
        Ok(Self { root })
    }

    pub fn tasks_dir(&self) -> PathBuf {
        self.root.join("tasks")
    }

    pub fn task_dir(&self, id: &str) -> PathBuf {
        self.tasks_dir().join(id)
    }

    pub fn task_workspace(&self, id: &str) -> PathBuf {
        self.task_dir(id).join("workspace")
    }

    pub fn task_json_path(&self, id: &str) -> PathBuf {
        self.task_dir(id).join("task.json")
    }

    pub fn create_task(&self, goal: String, files: Vec<TaskFile>) -> io::Result<Task> {
        let id = Uuid::new_v4().to_string();
        let task = Task {
            id: id.clone(),
            goal,
            status: TaskStatus::Pending,
            created_at: Utc::now().to_rfc3339(),
            files,
            plan: None,
            result: None,
        };
        let dir = self.task_dir(&id);
        fs::create_dir_all(&dir)?;
        self.save_task(&task)?;
        Ok(task)
    }

    pub fn load_task(&self, id: &str) -> io::Result<Task> {
        let path = self.task_json_path(id);
        let data = fs::read_to_string(path)?;
        let task = serde_json::from_str(&data)
            .map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err))?;
        Ok(task)
    }

    pub fn save_task(&self, task: &Task) -> io::Result<()> {
        let path = self.task_json_path(&task.id);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let data = serde_json::to_string_pretty(task)
            .map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err))?;
        fs::write(path, data)?;
        Ok(())
    }

    pub fn list_tasks(&self) -> io::Result<Vec<Task>> {
        let mut tasks = Vec::new();
        for entry in fs::read_dir(self.tasks_dir())? {
            let entry = entry?;
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            let json_path = path.join("task.json");
            if !json_path.exists() {
                continue;
            }
            let data = fs::read_to_string(json_path)?;
            let task: Task = serde_json::from_str(&data)
                .map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err))?;
            tasks.push(task);
        }
        tasks.sort_by(|a, b| b.created_at.cmp(&a.created_at));
        Ok(tasks)
    }

    pub fn ensure_task_dirs(&self, id: &str) -> io::Result<()> {
        let task_dir = self.task_dir(id);
        let workspace = task_dir.join("workspace");
        let input_dir = workspace.join("input");
        fs::create_dir_all(&input_dir)?;
        Ok(())
    }

    pub fn delete_task(&self, id: &str) -> io::Result<()> {
        let dir = self.task_dir(id);
        if dir.exists() {
            fs::remove_dir_all(dir)?;
        }
        Ok(())
    }

    fn default_root() -> io::Result<PathBuf> {
        let home = dirs::home_dir().ok_or_else(|| {
            io::Error::new(io::ErrorKind::NotFound, "failed to resolve home dir")
        })?;
        Ok(home.join(".chunk"))
    }
}
