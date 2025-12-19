use egui::{Grid, Ui};

use crate::config::{Config, ExecutionMode, ExecutionModelConfig, PlanningApiType};

pub struct SettingsResponse {
    pub save_clicked: bool,
}

pub fn draw(ui: &mut Ui, config: &mut Config) -> SettingsResponse {
    ui.heading("设置");
    ui.label("规划模型配置");
    ui.add_space(6.0);

    Grid::new("planning_config_grid")
        .num_columns(2)
        .striped(true)
        .show(ui, |ui| {
            ui.label("Provider");
            ui.text_edit_singleline(&mut config.planning_model.provider);
            ui.end_row();

            ui.label("Model");
            ui.text_edit_singleline(&mut config.planning_model.model);
            ui.end_row();

            ui.label("API Key");
            ui.add(egui::TextEdit::singleline(&mut config.planning_model.api_key).password(true));
            ui.end_row();

            ui.label("Base URL");
            ui.text_edit_singleline(&mut config.planning_model.base_url);
            ui.end_row();

            ui.label("API 类型");
            ui.horizontal(|ui| {
                ui.radio_value(
                    &mut config.planning_model.api_type,
                    PlanningApiType::Chat,
                    "Chat Completions",
                );
                ui.radio_value(
                    &mut config.planning_model.api_type,
                    PlanningApiType::Responses,
                    "Responses",
                );
            });
            ui.end_row();
        });

    ui.add_space(12.0);
    ui.label("执行模式");
    ui.horizontal(|ui| {
        ui.radio_value(&mut config.execution_mode, ExecutionMode::Api, "API配置");
        ui.radio_value(&mut config.execution_mode, ExecutionMode::Chatgpt, "ChatGPT登录");
    });

    if matches!(config.execution_mode, ExecutionMode::Api) {
        ui.add_space(6.0);
        ui.checkbox(
            &mut config.execution_use_existing_config,
            "使用现有Codex配置（不写入~/.codex）",
        );
        ui.checkbox(
            &mut config.execution_skip_git_repo_check,
            "跳过Git仓库检查（--skip-git-repo-check）",
        );
        ui.add_space(6.0);
        ui.label("Codex CLI 参数");
        ui.checkbox(
            &mut config.codex_bypass_sandbox,
            "使用 --dangerously-bypass-approvals-and-sandbox",
        );
        if config.execution_model.is_none() {
            config.execution_model = Some(ExecutionModelConfig {
                provider: "openai".to_string(),
                model: "gpt-5.2-codex".to_string(),
                api_key: String::new(),
                base_url: "https://api.openai.com/v1".to_string(),
                reasoning_effort: "high".to_string(),
            });
        }

        if let Some(model) = config.execution_model.as_mut() {
            ui.add_space(6.0);
            ui.label("执行模型配置");
            ui.add_enabled_ui(!config.execution_use_existing_config, |ui| {
            Grid::new("execution_config_grid")
                .num_columns(2)
                .striped(true)
                .show(ui, |ui| {
                    ui.label("Provider");
                    ui.text_edit_singleline(&mut model.provider);
                    ui.end_row();

                    ui.label("Model");
                    ui.text_edit_singleline(&mut model.model);
                    ui.end_row();

                    ui.label("API Key");
                    ui.add(egui::TextEdit::singleline(&mut model.api_key).password(true));
                    ui.end_row();

                    ui.label("Base URL");
                    ui.text_edit_singleline(&mut model.base_url);
                    ui.end_row();

                    ui.label("Reasoning Effort");
                    ui.text_edit_singleline(&mut model.reasoning_effort);
                    ui.end_row();
                });
            });
        }
    }

    ui.add_space(12.0);
    let save_clicked = ui.button("保存配置").clicked();
    SettingsResponse { save_clicked }
}
