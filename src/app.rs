use std::collections::HashMap;
use std::path::Path;
use std::sync::mpsc;

use crate::config::Config;
use crate::executor::{ExecutionFile, ExecutionRequest, Executor, ExecutorEvent};
use crate::planner::Planner;
use crate::storage::{Plan, PlanTask, ResultStatus, Storage, Task, TaskFile, TaskResult, TaskStatus};
use crate::ui::{
    create::{CreateAction, CreateState},
    history::{self, HistoryAction},
    home::{self, HomeAction},
    plan::{PlanAction, PlanState, PlanTaskDraft},
    result::{self, ResultAction, ResultState},
    running::{self, RunningAction, RunningState},
    settings,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Page {
    Home,
    Create,
    Plan,
    Running,
    Result,
    History,
    Settings,
}

enum PlannerEvent {
    Success(Plan),
    Error(String),
}

pub struct ChunkApp {
    config: Config,
    storage: Storage,
    page: Page,
    first_run: bool,
    fonts_applied: bool,
    tasks_cache: Vec<Task>,
    current_task_id: Option<String>,
    pending_files: Vec<ExecutionFile>,
    planner_rx: Option<mpsc::Receiver<PlannerEvent>>,
    executor_rx: Option<tokio::sync::mpsc::UnboundedReceiver<ExecutorEvent>>,
    executor_cancel: Option<tokio::sync::oneshot::Sender<()>>,
    create_state: CreateState,
    plan_state: PlanState,
    running_state: RunningState,
    result_state: ResultState,
    settings_message: Option<String>,
    history_message: Option<String>,
}

impl Default for ChunkApp {
    fn default() -> Self {
        let config = Config::load_or_default().unwrap_or_default();
        let first_run = Config::config_path().map(|p| !p.exists()).unwrap_or(true);
        let storage = Storage::new().expect("storage init failed");

        let page = if first_run || config.needs_setup() {
            Page::Settings
        } else {
            Page::Home
        };

        Self {
            config,
            storage,
            page,
            first_run,
            fonts_applied: false,
            tasks_cache: Vec::new(),
            current_task_id: None,
            pending_files: Vec::new(),
            planner_rx: None,
            executor_rx: None,
            executor_cancel: None,
            create_state: CreateState::default(),
            plan_state: PlanState::default(),
            running_state: RunningState::default(),
            result_state: ResultState::default(),
            settings_message: None,
            history_message: None,
        }
    }
}

impl eframe::App for ChunkApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.ensure_fonts(ctx);
        self.handle_planner_events();
        self.handle_executor_events();

        if self.page == Page::Home || self.page == Page::History {
            self.refresh_tasks_cache();
        }

        if self.first_run && self.page != Page::Settings {
            self.page = Page::Settings;
        }

        egui::TopBottomPanel::top("top_nav").show(ctx, |ui| {
            ui.horizontal(|ui| {
                if ui.button("首页").clicked() {
                    self.page = Page::Home;
                }
                if ui.button("新建任务").clicked() {
                    self.page = Page::Create;
                }
                if ui.button("历史记录").clicked() {
                    self.page = Page::History;
                }
                if ui.button("设置").clicked() {
                    self.page = Page::Settings;
                }
            });
            if self.config.needs_setup() {
                ui.colored_label(egui::Color32::YELLOW, "请先完成配置");
            }
        });

        egui::CentralPanel::default().show(ctx, |ui| match self.page {
            Page::Home => {
                if let Some(action) = home::draw(ui, &self.tasks_cache) {
                    match action {
                        HomeAction::NewTask => {
                            self.page = Page::Create;
                        }
                        HomeAction::OpenTask(id) => self.open_task(&id),
                        HomeAction::DeleteTask(id) => self.delete_task(&id),
                    }
                }
            }
            Page::Create => {
                let response = crate::ui::create::draw(ctx, ui, &mut self.create_state);
                if let Some(action) = response.action {
                    match action {
                        CreateAction::StartPlanning => self.handle_start_planning(),
                    }
                }
            }
            Page::Plan => {
                if let Some(action) = crate::ui::plan::draw(ui, &mut self.plan_state) {
                    match action {
                        PlanAction::AddTask => {
                            self.plan_state.tasks.push(PlanTaskDraft {
                                description: String::new(),
                            });
                        }
                        PlanAction::RemoveTask(index) => {
                            if index < self.plan_state.tasks.len() {
                                self.plan_state.tasks.remove(index);
                            }
                        }
                        PlanAction::ConfirmExecution => self.handle_confirm_execution(),
                    }
                }
            }
            Page::Running => {
                if let Some(action) = running::draw(ui, &mut self.running_state) {
                    if matches!(action, RunningAction::Cancel) {
                        self.cancel_execution();
                    }
                }
            }
            Page::Result => {
                if let Some(action) = result::draw(ui, &mut self.result_state) {
                    match action {
                        ResultAction::OpenDir => self.open_current_workspace(),
                        ResultAction::BackHome => self.page = Page::Home,
                    }
                }
            }
            Page::History => {
                if let Some(action) = history::draw(ui, &self.tasks_cache, self.history_message.as_deref()) {
                    match action {
                        HistoryAction::OpenTask(id) => self.open_task(&id),
                        HistoryAction::OpenDir(id) => {
                            let path = self.storage.task_workspace(&id);
                            if let Err(err) = open_directory(&path) {
                                self.result_state.error =
                                    Some(format!("打开目录失败: {}", err));
                            }
                        }
                        HistoryAction::ReopenTask(id) => self.reopen_task(&id),
                        HistoryAction::DeleteTask(id) => self.delete_task(&id),
                    }
                }
            }
            Page::Settings => {
                if let Some(message) = self.settings_message.take() {
                    ui.colored_label(egui::Color32::GREEN, message);
                    ui.add_space(6.0);
                }
                let response = settings::draw(ui, &mut self.config);
                if response.save_clicked {
                    match self.config.save() {
                        Ok(()) => {
                            self.first_run = false;
                            self.settings_message = Some("配置已保存".to_string());
                        }
                        Err(err) => {
                            self.settings_message = Some(format!("保存失败: {}", err));
                        }
                    }
                }
            }
        });

        if self.plan_state.is_loading || self.page == Page::Running {
            ctx.request_repaint();
        }
    }
}

impl ChunkApp {
    fn refresh_tasks_cache(&mut self) {
        self.tasks_cache = self.storage.list_tasks().unwrap_or_default();
    }

    fn handle_start_planning(&mut self) {
        self.create_state.error = None;
        if self.config.needs_setup() {
            self.create_state.error = Some("请先完成设置配置".to_string());
            self.page = Page::Settings;
            return;
        }
        if self.create_state.goal.trim().is_empty() {
            self.create_state.error = Some("任务目标不能为空".to_string());
            return;
        }

        let execution_files = build_execution_files(&self.create_state.files);
        let task_files = execution_files
            .iter()
            .map(|file| file.task_file.clone())
            .collect::<Vec<_>>();

        let mut task = match self
            .storage
            .create_task(self.create_state.goal.trim().to_string(), task_files)
        {
            Ok(task) => task,
            Err(err) => {
                self.create_state.error = Some(format!("创建任务失败: {}", err));
                return;
            }
        };

        task.status = TaskStatus::Planning;
        if let Err(err) = self.storage.save_task(&task) {
            self.create_state.error = Some(format!("保存任务失败: {}", err));
            return;
        }

        self.current_task_id = Some(task.id.clone());
        self.pending_files = execution_files;

        self.plan_state = PlanState {
            role: String::new(),
            tasks: Vec::new(),
            constraints: String::new(),
            is_loading: true,
            error: None,
        };
        self.page = Page::Plan;

        let (tx, rx) = mpsc::channel();
        self.planner_rx = Some(rx);

        let config = self.config.planning_model.clone();
        let goal = task.goal.clone();
        std::thread::spawn(move || {
            let planner = Planner::new();
            let runtime = tokio::runtime::Runtime::new();
            let result = match runtime {
                Ok(rt) => rt.block_on(planner.plan(&config, &goal)),
                Err(err) => Err(crate::planner::PlannerError {
                    message: format!("创建运行时失败: {}", err),
                }),
            };
            let event = match result {
                Ok(plan) => PlannerEvent::Success(plan),
                Err(err) => PlannerEvent::Error(err.message),
            };
            let _ = tx.send(event);
        });
    }

    fn handle_confirm_execution(&mut self) {
        let task_id = match self.current_task_id.as_ref() {
            Some(id) => id.clone(),
            None => {
                self.plan_state.error = Some("未找到当前任务".to_string());
                return;
            }
        };

        let plan = build_plan_from_state(&self.plan_state);

        let mut task = match self.storage.load_task(&task_id) {
            Ok(task) => task,
            Err(err) => {
                self.plan_state.error = Some(format!("读取任务失败: {}", err));
                return;
            }
        };

        task.plan = Some(plan.clone());
        task.status = TaskStatus::Running;
        if let Err(err) = self.storage.save_task(&task) {
            self.plan_state.error = Some(format!("更新任务失败: {}", err));
            return;
        }

        let workspace = self.storage.task_workspace(&task_id);
        if let Err(err) = self.storage.ensure_task_dirs(&task_id) {
            self.plan_state.error = Some(format!("创建工作目录失败: {}", err));
            return;
        }

        let (event_tx, event_rx) = tokio::sync::mpsc::unbounded_channel();
        let (cancel_tx, cancel_rx) = tokio::sync::oneshot::channel();
        self.executor_rx = Some(event_rx);
        self.executor_cancel = Some(cancel_tx);

        let request = ExecutionRequest {
            goal: task.goal.clone(),
            plan,
            files: self.pending_files.clone(),
            workspace,
            execution_mode: self.config.execution_mode.clone(),
            use_existing_config: self.config.execution_use_existing_config,
            skip_git_repo_check: self.config.execution_skip_git_repo_check,
            codex_bypass_sandbox: self.config.codex_bypass_sandbox,
            use_existing_agents_md: false,
            execution_model: self.config.execution_model.clone(),
        };

        std::thread::spawn(move || {
            let executor = Executor::new();
            if let Ok(rt) = tokio::runtime::Runtime::new() {
                rt.block_on(executor.run(request, event_tx, cancel_rx));
            } else {
                let _ = event_tx.send(ExecutorEvent::Failed(
                    "创建运行时失败".to_string(),
                ));
            }
        });

        self.running_state = RunningState::default();
        self.page = Page::Running;
    }

    fn handle_planner_events(&mut self) {
        let Some(rx) = self.planner_rx.as_mut() else {
            return;
        };

        while let Ok(event) = rx.try_recv() {
            match event {
                PlannerEvent::Success(plan) => {
                    self.plan_state.role = plan.role.clone();
                    self.plan_state.tasks = plan
                        .tasks
                        .iter()
                        .map(|task| PlanTaskDraft {
                            description: task.description.clone(),
                        })
                        .collect();
                    self.plan_state.constraints = plan.constraints.clone().unwrap_or_default();
                    self.plan_state.is_loading = false;
                    self.plan_state.error = None;

                    if let Some(task_id) = self.current_task_id.clone() {
                        if let Ok(mut task) = self.storage.load_task(&task_id) {
                            task.plan = Some(plan);
                            task.status = TaskStatus::Ready;
                            let _ = self.storage.save_task(&task);
                        }
                    }
                }
                PlannerEvent::Error(message) => {
                    self.plan_state.is_loading = false;
                    self.plan_state.error = Some(message);
                    if let Some(task_id) = self.current_task_id.clone() {
                        if let Ok(mut task) = self.storage.load_task(&task_id) {
                            task.status = TaskStatus::Failed;
                            let _ = self.storage.save_task(&task);
                        }
                    }
                }
            }
        }
    }

    fn handle_executor_events(&mut self) {
        let Some(mut rx) = self.executor_rx.take() else {
            return;
        };

        let mut should_clear = false;
        while let Ok(event) = rx.try_recv() {
            match event {
                ExecutorEvent::Stdout(line) => {
                    self.push_log(line);
                }
                ExecutorEvent::Stderr(line) => {
                    self.push_log(line);
                }
                ExecutorEvent::Finished(result) => {
                    self.apply_execution_result(result);
                    self.executor_cancel = None;
                    should_clear = true;
                    break;
                }
                ExecutorEvent::Failed(message) => {
                    self.push_log(message.clone());
                    let result = TaskResult {
                        status: ResultStatus::Unknown,
                        message,
                    };
                    self.apply_execution_result(result);
                    self.executor_cancel = None;
                    should_clear = true;
                    break;
                }
                ExecutorEvent::Canceled => {
                    let result = TaskResult {
                        status: ResultStatus::Unknown,
                        message: "执行已取消".to_string(),
                    };
                    self.apply_execution_result(result);
                    self.executor_cancel = None;
                    should_clear = true;
                    break;
                }
            }
        }

        if !should_clear {
            self.executor_rx = Some(rx);
        }
    }

    fn apply_execution_result(&mut self, result: TaskResult) {
        self.result_state.status = result.status.clone();
        self.result_state.message = result.message.clone();
        self.result_state.error = None;

        if let Some(task_id) = self.current_task_id.clone() {
            if let Ok(mut task) = self.storage.load_task(&task_id) {
                task.result = Some(result.clone());
                task.status = match result.status {
                    ResultStatus::Ok => TaskStatus::Completed,
                    ResultStatus::Error | ResultStatus::Unknown => TaskStatus::Failed,
                };
                let _ = self.storage.save_task(&task);
            }
        }

        self.page = Page::Result;
    }

    fn cancel_execution(&mut self) {
        if let Some(cancel) = self.executor_cancel.take() {
            let _ = cancel.send(());
        }
        self.running_state.status = "取消中".to_string();
    }

    fn push_log(&mut self, line: String) {
        self.running_state.logs.push(line);
        if self.running_state.logs.len() > 500 {
            let overflow = self.running_state.logs.len() - 500;
            self.running_state.logs.drain(0..overflow);
        }
    }

    fn open_task(&mut self, id: &str) {
        self.current_task_id = Some(id.to_string());
        if let Ok(task) = self.storage.load_task(id) {
            match task.status {
                TaskStatus::Completed | TaskStatus::Failed => {
                    self.load_result_state(&task);
                    self.page = Page::Result;
                }
                TaskStatus::Running => {
                    self.running_state.status = "执行中".to_string();
                    self.page = Page::Running;
                }
                TaskStatus::Ready | TaskStatus::Planning => {
                    if let Some(plan) = task.plan {
                        self.plan_state.role = plan.role.clone();
                        self.plan_state.tasks = plan
                            .tasks
                            .iter()
                            .map(|task| PlanTaskDraft {
                                description: task.description.clone(),
                            })
                            .collect();
                        self.plan_state.constraints = plan.constraints.unwrap_or_default();
                    }
                    self.plan_state.is_loading = false;
                    self.page = Page::Plan;
                }
                TaskStatus::Pending => {
                    self.page = Page::Create;
                }
            }
        }
    }

    fn load_result_state(&mut self, task: &Task) {
        if let Some(result) = task.result.clone() {
            self.result_state.status = result.status;
            self.result_state.message = result.message;
            self.result_state.error = None;
            return;
        }

        let workspace = self.storage.task_workspace(&task.id);
        match read_result_from_workspace(&workspace) {
            Ok(result) => {
                self.result_state.status = result.status;
                self.result_state.message = result.message;
                self.result_state.error = None;
            }
            Err(err) => {
                self.result_state.status = ResultStatus::Unknown;
                self.result_state.message.clear();
                self.result_state.error = Some(format!("读取结果失败: {}", err));
            }
        }
    }

    fn open_current_workspace(&mut self) {
        let Some(task_id) = self.current_task_id.clone() else {
            return;
        };
        let path = self.storage.task_workspace(&task_id);
        if let Err(err) = open_directory(&path) {
            self.result_state.error = Some(format!("打开目录失败: {}", err));
        }
    }

    fn delete_task(&mut self, id: &str) {
        self.history_message = None;
        match self.storage.delete_task(id) {
            Ok(()) => {
                if self.current_task_id.as_deref() == Some(id) {
                    self.current_task_id = None;
                }
                self.history_message = Some("任务已删除".to_string());
            }
            Err(err) => {
                self.history_message = Some(format!("删除失败: {}", err));
            }
        }
    }

    fn reopen_task(&mut self, id: &str) {
        self.history_message = None;
        let old_task = match self.storage.load_task(id) {
            Ok(task) => task,
            Err(err) => {
                self.history_message = Some(format!("读取任务失败: {}", err));
                return;
            }
        };

        let old_workspace = self.storage.task_workspace(id);
        let agents_path = old_workspace.join("AGENTS.md");
        let has_agents = agents_path.exists();
        if !has_agents && old_task.plan.is_none() {
            self.history_message = Some("无法重开：缺少AGENTS.md且没有规划信息".to_string());
            return;
        }

        let mut new_task = match self
            .storage
            .create_task(old_task.goal.clone(), old_task.files.clone())
        {
            Ok(task) => task,
            Err(err) => {
                self.history_message = Some(format!("创建新任务失败: {}", err));
                return;
            }
        };

        let plan = old_task.plan.clone().unwrap_or(Plan {
            role: "已复用AGENTS".to_string(),
            tasks: Vec::new(),
            constraints: None,
        });

        new_task.plan = Some(plan.clone());
        new_task.status = TaskStatus::Running;
        if let Err(err) = self.storage.save_task(&new_task) {
            self.history_message = Some(format!("保存新任务失败: {}", err));
            return;
        }

        if let Err(err) = self.storage.ensure_task_dirs(&new_task.id) {
            self.history_message = Some(format!("创建新工作目录失败: {}", err));
            return;
        }

        let new_workspace = self.storage.task_workspace(&new_task.id);
        let old_input = old_workspace.join("input");
        let new_input = new_workspace.join("input");
        if old_input.exists() {
            if let Err(err) = copy_dir_recursive(&old_input, &new_input) {
                self.history_message = Some(format!("复制输入文件失败: {}", err));
                return;
            }
        }

        if has_agents {
            if let Err(err) = std::fs::copy(&agents_path, new_workspace.join("AGENTS.md")) {
                self.history_message = Some(format!("复制AGENTS.md失败: {}", err));
                return;
            }
        }

        if let Err(err) = self.storage.delete_task(id) {
            self.history_message = Some(format!("删除旧任务失败: {}", err));
            return;
        }

        self.current_task_id = Some(new_task.id.clone());
        self.pending_files.clear();

        let (event_tx, event_rx) = tokio::sync::mpsc::unbounded_channel();
        let (cancel_tx, cancel_rx) = tokio::sync::oneshot::channel();
        self.executor_rx = Some(event_rx);
        self.executor_cancel = Some(cancel_tx);

        let request = ExecutionRequest {
            goal: new_task.goal.clone(),
            plan,
            files: Vec::new(),
            workspace: new_workspace,
            execution_mode: self.config.execution_mode.clone(),
            use_existing_config: self.config.execution_use_existing_config,
            skip_git_repo_check: self.config.execution_skip_git_repo_check,
            codex_bypass_sandbox: self.config.codex_bypass_sandbox,
            use_existing_agents_md: has_agents,
            execution_model: self.config.execution_model.clone(),
        };

        std::thread::spawn(move || {
            let executor = Executor::new();
            if let Ok(rt) = tokio::runtime::Runtime::new() {
                rt.block_on(executor.run(request, event_tx, cancel_rx));
            } else {
                let _ = event_tx.send(ExecutorEvent::Failed(
                    "创建运行时失败".to_string(),
                ));
            }
        });

        self.running_state = RunningState::default();
        self.page = Page::Running;
    }

    fn ensure_fonts(&mut self, ctx: &egui::Context) {
        if self.fonts_applied {
            return;
        }

        if let Some((name, data)) = load_chinese_font() {
            let mut fonts = egui::FontDefinitions::default();
            fonts
                .font_data
                .insert(name.clone(), egui::FontData::from_owned(data));
            fonts
                .families
                .entry(egui::FontFamily::Proportional)
                .or_default()
                .insert(0, name.clone());
            fonts
                .families
                .entry(egui::FontFamily::Monospace)
                .or_default()
                .insert(0, name);
            ctx.set_fonts(fonts);
        }

        self.fonts_applied = true;
    }
}

fn build_execution_files(files: &[crate::ui::create::SelectedFile]) -> Vec<ExecutionFile> {
    let mut used_names: HashMap<String, usize> = HashMap::new();
    let mut result = Vec::new();

    for file in files {
        let target_name = unique_name(&file.name, &mut used_names);
        let task_file = TaskFile {
            name: target_name.clone(),
            size: file.size,
            path: format!("input/{}", target_name),
        };
        result.push(ExecutionFile {
            source_path: file.path.clone(),
            task_file,
            is_dir: file.is_dir,
        });
    }

    result
}

fn unique_name(name: &str, used: &mut HashMap<String, usize>) -> String {
    if let Some(count) = used.get_mut(name) {
        *count += 1;
        let (stem, ext) = split_name(name);
        if ext.is_empty() {
            format!("{}_{}", stem, count)
        } else {
            format!("{}_{}.{}", stem, count, ext)
        }
    } else {
        used.insert(name.to_string(), 0);
        name.to_string()
    }
}

fn split_name(name: &str) -> (String, String) {
    if let Some((stem, ext)) = name.rsplit_once('.') {
        (stem.to_string(), ext.to_string())
    } else {
        (name.to_string(), String::new())
    }
}

fn build_plan_from_state(state: &PlanState) -> Plan {
    let tasks = state
        .tasks
        .iter()
        .enumerate()
        .map(|(idx, task)| PlanTask {
            order: (idx + 1) as u32,
            description: task.description.clone(),
        })
        .collect();

    let constraints = if state.constraints.trim().is_empty() {
        None
    } else {
        Some(state.constraints.trim().to_string())
    };

    Plan {
        role: state.role.trim().to_string(),
        tasks,
        constraints,
    }
}

fn read_result_from_workspace(workspace: &Path) -> std::io::Result<TaskResult> {
    let content = std::fs::read_to_string(workspace.join("result.txt"))?;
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

fn open_directory(path: &Path) -> std::io::Result<()> {
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("explorer").arg(path).spawn()?;
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open").arg(path).spawn()?;
    }
    #[cfg(target_os = "linux")]
    {
        std::process::Command::new("xdg-open").arg(path).spawn()?;
    }
    Ok(())
}

fn copy_dir_recursive(from: &Path, to: &Path) -> std::io::Result<()> {
    if !to.exists() {
        std::fs::create_dir_all(to)?;
    }
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let file_type = entry.file_type()?;
        let target_path = to.join(entry.file_name());
        if file_type.is_dir() {
            copy_dir_recursive(&entry.path(), &target_path)?;
        } else if file_type.is_file() {
            std::fs::copy(entry.path(), target_path)?;
        }
    }
    Ok(())
}

fn load_chinese_font() -> Option<(String, Vec<u8>)> {
    let candidates = font_candidates();
    for path in candidates {
        if let Ok(data) = std::fs::read(&path) {
            let name = path
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("chunk_cjk")
                .to_string();
            return Some((name, data));
        }
    }
    None
}

fn font_candidates() -> Vec<std::path::PathBuf> {
    let mut paths = Vec::new();

    #[cfg(target_os = "linux")]
    {
        paths.extend([
            "/usr/share/fonts/noto/NotoSansCJK-Regular.ttc",
            "/usr/share/fonts/noto/NotoSansCJK-Regular.otf",
            "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc",
            "/usr/share/fonts/noto-cjk/NotoSansCJK-Medium.ttc",
            "/usr/share/fonts/noto-cjk/NotoSansCJK-DemiLight.ttc",
            "/usr/share/fonts/noto-cjk/NotoSansCJK-Light.ttc",
            "/usr/share/fonts/noto-cjk/NotoSansCJK-Bold.ttc",
            "/usr/share/fonts/google-noto/NotoSansCJK-Regular.ttc",
            "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
            "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.otf",
            "/usr/share/fonts/truetype/wqy/wqy-zenhei.ttc",
            "/usr/share/fonts/truetype/wqy/wqy-microhei.ttc",
            "/usr/share/fonts/opentype/source-han-sans/SourceHanSansSC-Regular.otf",
            "/usr/share/fonts/opentype/source-han-sans/SourceHanSansCN-Regular.otf",
            "/usr/share/fonts/opentype/source-han-sans/SourceHanSans-Regular.otf",
        ]);
    }

    #[cfg(target_os = "macos")]
    {
        paths.extend([
            "/System/Library/Fonts/PingFang.ttc",
            "/System/Library/Fonts/STHeiti Medium.ttc",
            "/System/Library/Fonts/Supplemental/Songti.ttc",
            "/System/Library/Fonts/Supplemental/Arial Unicode.ttf",
        ]);
    }

    #[cfg(target_os = "windows")]
    {
        paths.extend([
            "C:\\Windows\\Fonts\\msyh.ttc",
            "C:\\Windows\\Fonts\\msyhl.ttc",
            "C:\\Windows\\Fonts\\simhei.ttf",
            "C:\\Windows\\Fonts\\simsun.ttc",
        ]);
    }

    paths.into_iter().map(std::path::PathBuf::from).collect()
}
