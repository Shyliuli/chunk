use egui::Ui;

#[derive(Clone)]
pub struct PlanTaskDraft {
    pub description: String,
}

pub struct PlanState {
    pub role: String,
    pub tasks: Vec<PlanTaskDraft>,
    pub constraints: String,
    pub is_loading: bool,
    pub error: Option<String>,
}

impl Default for PlanState {
    fn default() -> Self {
        Self {
            role: String::new(),
            tasks: Vec::new(),
            constraints: String::new(),
            is_loading: false,
            error: None,
        }
    }
}

pub enum PlanAction {
    AddTask,
    RemoveTask(usize),
    ConfirmExecution,
}

pub fn draw(ui: &mut Ui, state: &mut PlanState) -> Option<PlanAction> {
    ui.heading("规划预览");

    if let Some(error) = state.error.as_ref() {
        ui.colored_label(egui::Color32::RED, error);
    }

    if state.is_loading {
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label("正在生成规划...");
        });
        return None;
    }

    ui.add_space(8.0);
    ui.label("角色描述");
    ui.add_sized(
        [ui.available_width(), 72.0],
        egui::TextEdit::multiline(&mut state.role)
            .desired_rows(3)
            .hint_text("角色描述")
            .desired_width(f32::INFINITY),
    );

    ui.add_space(8.0);
    ui.label("任务列表");
    ui.separator();

    let mut action = None;
    egui::ScrollArea::vertical()
        .auto_shrink([false; 2])
        .max_height(360.0)
        .show(ui, |ui| {
            for idx in 0..state.tasks.len() {
                let task = &mut state.tasks[idx];
                ui.group(|ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(format!("任务 {}", idx + 1));
                        if ui.button("删除").clicked() {
                            action = Some(PlanAction::RemoveTask(idx));
                        }
                    });
                    ui.add_sized(
                        [ui.available_width(), 64.0],
                        egui::TextEdit::multiline(&mut task.description)
                            .desired_rows(2)
                            .hint_text("任务描述")
                            .desired_width(f32::INFINITY),
                    );
                });
                ui.add_space(6.0);
            }
        });

    if ui.button("新增子任务").clicked() {
        action = Some(PlanAction::AddTask);
    }

    ui.add_space(8.0);
    ui.label("技术约束(可选)");
    ui.add_sized(
        [ui.available_width(), 56.0],
        egui::TextEdit::multiline(&mut state.constraints)
            .desired_rows(2)
            .hint_text("技术约束")
            .desired_width(f32::INFINITY),
    );

    ui.add_space(12.0);
    if ui.button("确认执行").clicked() {
        action = Some(PlanAction::ConfirmExecution);
    }

    action
}
