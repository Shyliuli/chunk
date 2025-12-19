use crate::storage::{Plan, TaskFile};

pub fn render_agents_md(goal: &str, plan: &Plan, files: &[TaskFile]) -> String {
    let file_list = if files.is_empty() {
        "- (无)".to_string()
    } else {
        files
            .iter()
            .map(|file| format!("- {} ({})", file.name, file.path))
            .collect::<Vec<_>>()
            .join("\n")
    };

    let task_list = if plan.tasks.is_empty() {
        "(无任务)".to_string()
    } else {
        plan.tasks
            .iter()
            .map(|task| format!("{}. {}", task.order, task.description))
            .collect::<Vec<_>>()
            .join("\n")
    };

    let constraints = plan
        .constraints
        .as_ref()
        .map(|c| format!("\n\n# 技术约束\n{}", c))
        .unwrap_or_default();

    format!(
        "# 角色\n{role}\n\n---\n\n# 项目目标\n{goal}\n\n---\n\n# 已有资源\n{file_list}\n\n---\n\n# 工作目录\n/workspace\n├── AGENTS.md\n├── input/\n│   └── {{uploaded_files}}\n└── result.txt  ← 完成后写入\n\n---\n\n# 任务列表\n\n{task_list}\n\n---\n\n# 结果交付\n完成后必须在 workspace 根目录写入 result.txt\n\n---\n\n# 执行规则\n1. 严格按Task顺序执行\n2. 每个Task完成后自测验证\n3. 必须一次性完成所有任务后再退出\n4. 全部完成后，在workspace根目录写入 result.txt：\n   - 成功：第一行写 `Ok`，后续行写完成摘要\n   - 失败：第一行写 `Error`，后续行写失败原因\n5. 遇到无法解决的问题，直接写入Error结果\n\n# 开始\n请执行 Task 1{constraints}\n",
        role = plan.role,
        goal = goal,
        file_list = file_list,
        task_list = task_list,
        constraints = constraints
    )
}
