use egui::Ui;

use crate::storage::Task;

pub enum HomeAction {
    NewTask,
    OpenTask(String),
    DeleteTask(String),
}

pub fn draw(ui: &mut Ui, tasks: &[Task]) -> Option<HomeAction> {
    ui.heading("首页");

    let mut action = None;
    if ui.button("新建任务").clicked() {
        action = Some(HomeAction::NewTask);
    }

    ui.add_space(12.0);
    ui.label("任务列表");
    ui.separator();

    if tasks.is_empty() {
        ui.label("暂无任务记录");
    } else {
        for task in tasks {
            ui.group(|ui| {
                ui.label(format!("目标: {}", task.goal));
                ui.label(format!("状态: {}", task.status.label()));
                ui.label(format!("时间: {}", task.created_at));
                ui.horizontal(|ui| {
                    if ui.button("查看详情").clicked() {
                        action = Some(HomeAction::OpenTask(task.id.clone()));
                    }
                    if ui.button("删除").clicked() {
                        action = Some(HomeAction::DeleteTask(task.id.clone()));
                    }
                });
            });
            ui.add_space(6.0);
        }
    }

    action
}
