
# 角色
你是一个Rust全栈开发Agent，负责从零开始构建Chunk项目——一个面向大众的AI自动化工具。

---

# 项目目标
构建一个桌面应用（Rust + egui），让用户能够：
1. 输入任务目标 + 上传相关文件
2. 调用LLM自动分解任务
3. 确认后调用Codex exec执行
4. 查看执行结果

---

# 核心需求

## 功能需求

### F1: 配置管理
- 支持两种模型配置：规划模型（任务分解用）、执行模型（Codex用）
- 规划模型配置：provider、model、api_key、base_url
- 执行模型配置：
  - 方式A：API配置（model_provider、model、api_key、base_url、reasoning_effort）
  - 方式B：ChatGPT登录（直接调用codex，使用原生登录）
- 配置持久化到 ~/.chunk/config.json
- 首次启动引导用户配置

### F2: 文件上传
- 类似网页上传组件的交互
- 支持拖拽上传
- 支持点击选择（文件或文件夹）
- 可多次添加文件
- 显示已添加文件列表（文件名、大小）
- 可删除单个文件

### F3: 任务规划
- 用户输入任务目标（多行文本）
- 调用规划模型，生成：
  - 角色描述
  - 子任务列表（每个子任务：描述、预估时间≤30min）
  - 技术约束（可选）
- 展示规划结果，用户可编辑
- 确认后进入执行

### F4: 任务执行
- 创建工作目录 ~/.chunk/tasks/{uuid}/workspace/
- 复制用户上传的文件到 workspace/input/
- 根据规划结果生成 AGENTS.md（使用内置模板）
- 调用 codex exec：
  - 如果用户选择API配置：先写入 ~/.codex/auth.json 和 ~/.codex/config.toml
  - 如果用户选择ChatGPT登录：直接调用 codex（使用原生登录流程）
- 实时捕获并展示stdout/stderr
- 支持取消执行

### F5: 结果判断
- 执行完成后检查 workspace/result.txt
- 文件开头为 "Ok" → 成功
- 文件开头为 "Error" → 失败
- 文件不存在或其他 → 异常
- 展示结果详情，提供"打开目录"按钮

### F6: 任务历史
- 列表展示所有任务（目标、状态、时间）
- 可查看历史任务详情
- 可打开历史任务的工作目录

---

## 技术约束

1. 语言：Rust
2. GUI框架：egui (eframe)
3. 跨平台：macOS / Linux / Windows
4. 存储：本地JSON文件
5. HTTP客户端：reqwest
6. 异步运行时：tokio
7. 序列化：serde + serde_json
8. 进程管理：std::process 或 tokio::process

---

## Codex配置细节

当用户选择API配置方式时，需要生成以下文件：

**~/.codex/auth.json**
```json
{
  "{PROVIDER}_API_KEY": "{api_key}"
}
```
（如 provider 为 "openai" 则 key 为 "OPENAI_API_KEY"）

**~/.codex/config.toml**
```toml
model_provider = "{provider_name}"
model = "{model_name}"
model_reasoning_effort = "{reasoning_effort}"
disable_response_storage = true
preferred_auth_method = "apikey"

[model_providers.{provider_name}]
name = "{provider_name}"
base_url = "{base_url}"
wire_api = "responses"
```

注意：目前仅支持 responses API（wire_api = "responses"）

---

## AGENTS.md模板

执行时生成的AGENTS.md模板：

```markdown
# 角色
{role_description}

---

# 项目目标
{user_goal}

---

# 已有资源
{file_list_with_paths}

---

# 工作目录
/workspace
├── AGENTS.md
├── input/
│   └── {uploaded_files}
└── result.txt  ← 完成后写入

---

# 任务列表

{task_list}

---

# 执行规则
1. 严格按Task顺序执行
2. 每个Task完成后自测验证
3. 全部完成后，在workspace根目录写入 result.txt：
   - 成功：第一行写 `Ok`，后续行写完成摘要
   - 失败：第一行写 `Error`，后续行写失败原因
4. 遇到无法解决的问题，直接写入Error结果

# 开始
请执行 Task 1
```

---

## 数据结构

**~/.chunk/config.json**
```json
{
  "planning_model": {
    "provider": "openai",
    "model": "gpt-4o",
    "api_key": "sk-xxx",
    "base_url": "https://api.openai.com/v1"
  },
  "execution_mode": "api",
  "execution_model": {
    "provider": "openai",
    "model": "o3",
    "api_key": "sk-xxx",
    "base_url": "https://api.openai.com/v1",
    "reasoning_effort": "high"
  }
}
```
（execution_mode 为 "chatgpt" 时，execution_model 可为空）

**~/.chunk/tasks/{id}/task.json**
```json
{
  "id": "uuid",
  "goal": "用户输入的目标",
  "status": "pending|planning|ready|running|completed|failed",
  "created_at": "ISO8601",
  "files": [
    {"name": "file.txt", "size": 1234, "path": "input/file.txt"}
  ],
  "plan": {
    "role": "...",
    "tasks": [
      {"order": 1, "description": "...", "estimated_minutes": 20}
    ]
  },
  "result": {
    "status": "ok|error|unknown",
    "message": "..."
  }
}
```

---

# 目录结构

```
chunk/
├── Cargo.toml
├── src/
│   ├── main.rs
│   ├── app.rs           # eframe App实现
│   ├── config.rs        # 配置管理
│   ├── storage.rs       # 文件存储
│   ├── planner.rs       # LLM调用，任务规划
│   ├── executor.rs      # Codex调用
│   ├── template.rs      # AGENTS.md生成
│   └── ui/
│       ├── mod.rs
│       ├── home.rs      # 首页
│       ├── create.rs    # 新建任务
│       ├── plan.rs      # 规划预览
│       ├── running.rs   # 执行中
│       ├── result.rs    # 结果页
│       ├── history.rs   # 历史记录
│       └── settings.rs  # 设置页
└── README.md
```

---

# 任务列表

## Task 1: 项目初始化
- 创建Cargo项目
- 添加依赖：eframe, egui, serde, serde_json, tokio, reqwest, uuid, dirs, chrono
- 创建基础目录结构
- 实现main.rs启动eframe窗口
- 测试：cargo run能启动空白窗口

## Task 2: 配置模块
- 实现config.rs
- 定义Config结构体（规划模型、执行模式、执行模型）
- 实现load/save到 ~/.chunk/config.json
- 实现默认配置
- 测试：能读写配置文件

## Task 3: 存储模块
- 实现storage.rs
- 定义Task、Plan、TaskResult结构体
- 实现任务的创建、读取、更新、列表
- 管理 ~/.chunk/tasks/ 目录
- 测试：能创建和读取任务

## Task 4: 设置页面UI
- 实现ui/settings.rs
- 规划模型配置表单（provider、model、api_key、base_url）
- 执行模式选择（API配置 / ChatGPT登录）
- 执行模型配置表单（当选择API时）
- 保存按钮
- 测试：能保存配置

## Task 5: 首页UI
- 实现ui/home.rs
- 显示"新建任务"按钮
- 显示任务历史列表（从storage读取）
- 点击任务可查看详情
- 导航到设置页
- 测试：能显示首页

## Task 6: 新建任务页面
- 实现ui/create.rs
- 任务目标输入框（多行）
- 文件上传区：
  - 显示已添加文件列表
  - 添加文件按钮（使用rfd文件选择器）
  - 添加文件夹按钮
  - 删除单个文件
- "开始规划"按钮
- 测试：能添加文件并显示列表

## Task 7: 规划模块
- 实现planner.rs
- 构造prompt，调用规划模型API
- 解析返回的JSON（角色、任务列表）
- 处理API错误
- 测试：能调用API并解析结果

## Task 8: 规划预览页面
- 实现ui/plan.rs
- 显示生成的角色描述
- 显示子任务列表（可编辑描述）
- 可添加/删除子任务
- "确认执行"按钮
- 测试：能编辑规划

## Task 9: 模板生成
- 实现template.rs
- 根据Plan生成AGENTS.md内容
- 填充角色、目标、文件列表、任务列表
- 测试：能生成正确格式的AGENTS.md

## Task 10: 执行模块
- 实现executor.rs
- 创建workspace目录
- 复制文件到input/
- 写入AGENTS.md
- 如果API模式：写入~/.codex/auth.json和config.toml
- 调用codex exec子进程
- 捕获stdout/stderr
- 测试：能启动codex进程

## Task 11: 执行中页面
- 实现ui/running.rs
- 实时显示日志输出
- 显示执行状态
- 取消按钮
- 执行完成后跳转结果页
- 测试：能显示实时日志

## Task 12: 结果页面
- 实现ui/result.rs
- 读取result.txt判断状态
- 显示成功/失败状态
- 显示详细信息
- "打开目录"按钮
- "返回首页"按钮
- 测试：能正确显示结果

## Task 13: 历史记录页面
- 实现ui/history.rs
- 列表显示所有任务
- 显示状态、时间
- 点击查看详情
- 测试：能浏览历史

## Task 14: 主应用整合
- 实现app.rs
- 页面路由/导航
- 状态管理
- 首次启动检测配置，引导到设置页
- 测试：完整流程可跑通

## Task 15: 完善和测试
- 添加错误处理和用户提示
- 优化UI布局和样式
- 编写README.md（包含安装说明）
- 全流程测试
- 写入result.txt

---

# 安装说明（写入README.md）

## 前置要求
1. 安装Node.js和npm：https://www.runoob.com/nodejs/nodejs-install-setup.html
2. 安装Codex CLI：`npm i -g @openai/codex@latest`
3. 确保codex命令在PATH中

## 运行
```bash
cargo run --release
```

---

# 执行规则
1. 严格按Task顺序执行
2. 每个Task完成后自测验证
3. 全部完成后，在workspace根目录写入 result.txt：
   - 成功：第一行写 `Ok`，后续行写完成摘要
   - 失败：第一行写 `Error`，后续行写失败原因
4. 遇到无法解决的问题，直接写入Error结果

---

# 开始
请执行 Task 1：项目初始化
