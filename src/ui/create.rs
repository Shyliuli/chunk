use egui::Ui;
use std::path::PathBuf;

#[derive(Clone)]
pub struct SelectedFile {
    pub path: PathBuf,
    pub name: String,
    pub size: u64,
    pub is_dir: bool,
}

impl SelectedFile {
    fn display_size(&self) -> String {
        if self.is_dir {
            return "文件夹".to_string();
        }
        const KB: u64 = 1024;
        const MB: u64 = 1024 * KB;
        if self.size >= MB {
            format!("{:.2} MB", self.size as f64 / MB as f64)
        } else if self.size >= KB {
            format!("{:.2} KB", self.size as f64 / KB as f64)
        } else {
            format!("{} B", self.size)
        }
    }
}

#[derive(Default)]
pub struct CreateState {
    pub goal: String,
    pub files: Vec<SelectedFile>,
    pub error: Option<String>,
}

pub enum CreateAction {
    StartPlanning,
}

pub struct CreateResponse {
    pub action: Option<CreateAction>,
}

pub fn draw(ctx: &egui::Context, ui: &mut Ui, state: &mut CreateState) -> CreateResponse {
    if let Some(error) = state.error.as_ref() {
        ui.colored_label(egui::Color32::RED, error);
        ui.add_space(6.0);
    }

    ui.heading("新建任务");
    ui.label("任务目标");
    ui.add(
        egui::TextEdit::multiline(&mut state.goal)
            .desired_rows(6)
            .hint_text("请输入任务目标..."),
    );

    ui.add_space(12.0);
    ui.label("上传文件");
    ui.label("支持拖拽或点击选择文件/文件夹");

    handle_dropped_files(ctx, state);

    ui.horizontal(|ui| {
        if ui.button("添加文件").clicked() {
            if let Some(paths) = rfd::FileDialog::new().pick_files() {
                state.add_paths(paths);
            }
        }
        if ui.button("添加文件夹").clicked() {
            if let Some(path) = rfd::FileDialog::new().pick_folder() {
                state.add_paths(vec![path]);
            }
        }
    });

    ui.add_space(6.0);
    if state.files.is_empty() {
        ui.label("尚未添加文件");
    } else {
        for idx in (0..state.files.len()).rev() {
            let name = state.files[idx].name.clone();
            let size = state.files[idx].display_size();
            let mut remove = false;
            ui.horizontal(|ui| {
                ui.label(format!("{} ({})", name, size));
                if ui.button("删除").clicked() {
                    remove = true;
                }
            });
            if remove {
                state.files.remove(idx);
            }
        }
    }

    ui.add_space(12.0);
    let action = if ui.button("开始规划").clicked() {
        Some(CreateAction::StartPlanning)
    } else {
        None
    };

    CreateResponse { action }
}

impl CreateState {
    pub fn add_paths(&mut self, paths: Vec<PathBuf>) {
        for path in paths {
            if self.files.iter().any(|file| file.path == path) {
                continue;
            }
            if let Some(file) = file_from_path(path) {
                self.files.push(file);
            }
        }
    }
}

fn handle_dropped_files(ctx: &egui::Context, state: &mut CreateState) {
    let dropped = ctx.input(|i| i.raw.dropped_files.clone());
    if dropped.is_empty() {
        return;
    }
    let mut paths = Vec::new();
    for file in dropped {
        if let Some(path) = file.path {
            paths.push(path);
        }
    }
    if !paths.is_empty() {
        state.add_paths(paths);
    }
}

fn file_from_path(path: PathBuf) -> Option<SelectedFile> {
    let name = path.file_name()?.to_string_lossy().to_string();
    let metadata = std::fs::metadata(&path).ok()?;
    let is_dir = metadata.is_dir();
    let size = if is_dir { 0 } else { metadata.len() };
    Some(SelectedFile {
        path,
        name,
        size,
        is_dir,
    })
}
