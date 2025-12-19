use egui::Ui;

use crate::storage::Task;

pub enum HistoryAction {
    OpenTask(String),
    OpenDir(String),
    ReopenTask(String),
    DeleteTask(String),
}

pub fn draw(ui: &mut Ui, tasks: &[Task], message: Option<&str>) -> Option<HistoryAction> {
    ui.heading("历史记录");
    if let Some(message) = message {
        ui.colored_label(egui::Color32::YELLOW, message);
    }
    ui.separator();

    if tasks.is_empty() {
        ui.label("暂无历史任务");
        return None;
    }

    let mut action = None;
    for task in tasks {
        ui.group(|ui| {
            ui.label(format!("目标: {}", task.goal));
            ui.label(format!("状态: {}", task.status.label()));
            ui.label(format!("时间: {}", task.created_at));
            ui.horizontal(|ui| {
                if ui.button("查看详情").clicked() {
                    action = Some(HistoryAction::OpenTask(task.id.clone()));
                }
                if ui.button("打开目录").clicked() {
                    action = Some(HistoryAction::OpenDir(task.id.clone()));
                }
                if ui.button("重开").clicked() {
                    action = Some(HistoryAction::ReopenTask(task.id.clone()));
                }
                if ui.button("删除").clicked() {
                    action = Some(HistoryAction::DeleteTask(task.id.clone()));
                }
            });
        });
        ui.add_space(6.0);
    }

    action
}
