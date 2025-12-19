use egui::Ui;

use crate::storage::ResultStatus;

pub struct ResultState {
    pub status: ResultStatus,
    pub message: String,
    pub error: Option<String>,
}

impl Default for ResultState {
    fn default() -> Self {
        Self {
            status: ResultStatus::Unknown,
            message: String::new(),
            error: None,
        }
    }
}

pub enum ResultAction {
    OpenDir,
    BackHome,
}

pub fn draw(ui: &mut Ui, state: &mut ResultState) -> Option<ResultAction> {
    ui.heading("结果");

    let status_text = match state.status {
        ResultStatus::Ok => "成功",
        ResultStatus::Error => "失败",
        ResultStatus::Unknown => "异常",
    };
    ui.label(format!("状态: {}", status_text));

    if let Some(error) = state.error.as_ref() {
        ui.colored_label(egui::Color32::RED, error);
    }

    ui.add_space(8.0);
    ui.label("详情");
    ui.add(
        egui::TextEdit::multiline(&mut state.message)
            .desired_rows(6)
            .hint_text("结果摘要"),
    );

    ui.add_space(12.0);
    let mut action = None;
    if ui.button("打开目录").clicked() {
        action = Some(ResultAction::OpenDir);
    }
    if ui.button("返回首页").clicked() {
        action = Some(ResultAction::BackHome);
    }

    action
}
