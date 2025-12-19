use egui::Ui;

pub struct RunningState {
    pub logs: Vec<String>,
    pub status: String,
    pub error: Option<String>,
}

impl Default for RunningState {
    fn default() -> Self {
        Self {
            logs: Vec::new(),
            status: "执行中".to_string(),
            error: None,
        }
    }
}

pub enum RunningAction {
    Cancel,
}

pub fn draw(ui: &mut Ui, state: &mut RunningState) -> Option<RunningAction> {
    ui.heading("执行中");
    ui.label(&state.status);

    if let Some(error) = state.error.as_ref() {
        ui.colored_label(egui::Color32::RED, error);
    }

    ui.add_space(8.0);
    ui.label("日志输出");
    egui::ScrollArea::vertical().auto_shrink([false; 2]).show(ui, |ui| {
        for line in &state.logs {
            ui.label(line);
        }
    });

    ui.add_space(12.0);
    if ui.button("取消执行").clicked() {
        return Some(RunningAction::Cancel);
    }

    None
}
