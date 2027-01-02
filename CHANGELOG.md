# GenHub 更新日志

## v0.2.6 (2027-01-02)

### 新功能
- **多会话多任务真正并行**：所有聊天标签常驻挂载，切换话题、切换侧栏视图均不卸载流式监听；新建会话不再顶掉原话题，后台任务继续运行
- **浏览器式无限标签栏**：标签无数量上限、横向滚动；新建或切换标签自动滚入视野，溢出时显示左右滚动箭头，支持滚轮横滑、中键关闭、双击重命名
- **会话级事件与审批隔离**：`chat_token` / `chat_error` / `chat_done` / `tool_exec` / `skill-executing` / `permission_request` 均携带 `session_id`，由发起会话单独接收，杜绝流式串台与审批互抢
- **运行中标签指示**：后台运行中的标签显示绿色脉冲点，需审批时自动切回对应标签

### 修复
- 标题栏长话题名与操作按钮互相挤压、按钮文字竖排换行；标题单行省略、按钮不折行、公告独占第二行，操作按钮统一合并进标签栏一排
- `permission_request` 使用自增序号，避免同毫秒并发请求 ID 碰撞

## v0.2.5 (2027-01-02)

### 新功能
- **首次启动自检免费额度**：启动即对内嵌 CC0 清单中的免 Key 厂商发最小对话探活，只填入并启用实测可用者；已导入但不可用者自动清理；无可用免费 Provider 时继续使用自有 Key
- **免费额度巡检与优先级开关**：「免费额度」面板新增「免费额度优先」开关与「检测失效」按钮；明确 4xx 失效自动删除，网络异常不误删；需申请 Key 的厂商卡片提供「申请 API Key ↗」官方超链
- **一键配置自有 Key 开关**：与免费额度优先互斥联动，用户可随时切回自有 Key；免费额度全部失效时自动回退
- **圆形发送按钮**：发送按钮改为正圆渐变 + 实心凹底上箭头图标

### 修复
- 重复导入同一 Provider 不再覆盖已有 API Key（`ON CONFLICT DO UPDATE`）
- 删除 Provider 前清理 `cli_tools.active_provider_id` 外键引用，避免巡检报 `FOREIGN KEY constraint failed`
- 免 Key 厂商写入 `no-key` 占位令牌，请求时不发 `Authorization` 头，避免「未配置 API Key」
- 免费 Provider 默认模型改从内嵌 CC0 清单读取，不再误落 `gpt-3.5-turbo`

## v0.2.4 (2026-12-31)

### 新功能
- **免费额度面板**：左侧边栏「模型 → 免费额度」内置 [mnfst/awesome-free-llm-apis](https://github.com/mnfst/awesome-free-llm-apis)（CC0-1.0）官方免费 API 目录，含 23 厂商 / 96 模型、6 个需求预设、搜索与分类筛选、官方领取入口、模型与限额展示
- **一键导入 Provider**：复用现有配置链路，将免费额度厂商的 baseURL / API Key / 默认模型导入本地配置
- **内置 CC0 智能体技能**：`skills/free-llm-apis/` 提供免费额度推荐、官方入口与厂商配置说明，可在「智能体技能」中查看与调用

### 合规说明
- 仅提供官方免费额度目录、官方领取入口与本地配置导入；不代领、不共享 API Key，不绕过风控或服务商条款

## v0.2.1 (2026-09-06)

### 新功能
- **浏览器式多标签页**：每个标签独立会话；`Ctrl+T` 新建 / `Ctrl+W` 关闭；双击重命名、中键关闭、滚轮横滑；至少保留一个标签
- **右侧栏「概览」标签**：会话轮次 / 提问与回复数 / 代码块 / 附件统计，最近 5 条用户诉求与最新进展一目了然

### 修复
- **右侧栏默认收起**：不再读取 localStorage 记忆展开态；仅回复含 Markdown 代码块 / 总结类关键词（总结|概览|摘要|梳理|汇总|综述|要点|重点|结论|小结|归纳）/ 超过 500 字时自动展开「预览」；容器级底部留白 20px
- bundle 离线安装链路 hotfix：Windows 文件占用场景下跨盘 rename 改为 `copy_dir_recursive`
- 修正关于页 / 标题栏 / i18n 的版本号显示；补齐 v0.1.7 ~ v0.2.2 更新日志

## v0.2.2 (2026-09-05)

### 修复
- 工具离线安装三个真根因：
  1. 安装/升级两条路径增加 5s 等待，规避文件句柄未释放
  2. 新增 `kill_orphaned_tool_processes`，升级/安装前清理 `.old-*` 路径下残留的 node/npm 二进制
  3. 版本号优先读 `manifest.json`，npm registry 仅作 fallback

### 新功能
- 右侧栏「概述 / 预览」面板（工具元数据卡片 + Markdown 渲染）

## v0.2.0 (2026-09-04)

- 工具安装/升级失败时弹窗直接显示失败原因（预构建包缺失 / 清单读取失败 / bundle 未上传等）
- 失败自动回退 npm 安装时给出明确提示与进度
- bundle 直装：从 agent.eake.cn 下载预构建包解压即装，不跑 postinstall、不碰 GitHub

## v0.1.12 (2026-09-02)

- 工程化加固与构建链路修复
- 外部插件 ext__ 工具路由与权限链路完善
- 多次同版本覆盖部署，持续完善工具安装链路

## v0.1.11 (2026-09-01)

- 子 Agent 委派（delegate_agent）
- 三档权限模式 + 状态条 + 完全访问按钮

## v0.1.10 (2026-09-01)

- Phase 3 Plugin 化内核 v1：Plugin trait + ToolRegistry + 内置插件分组，零行为变更

## v0.1.9 (2026-08-31)

- 修复 MCP / 外部插件子进程弹出命令符黑窗口（CREATE_NO_WINDOW）
- 修复「刷新 MCP 工具」卡死（并发连接 + 单服务器超时，120s→32s）
- filesystem 预设 %USERPROFILE% 未展开修正；默认禁用已下线 MCP 模板
- MCP 工具可视化改读运行时注册表

## v0.1.8 (2026-08-30)

- Phase 4 外部插件注册表链路端到端验证
- 修复外部插件工具绕过权限检查、硬拒绝在自动模式下失效
- 修复主链路 ext__ 工具误判为技能调用

## v0.1.7 (2026-08-29)

- Phase 1 事件溯源会话回放面板
- Phase 2 capability seam 能力权限面板（7 项能力 + 硬拒绝开关）
- Phase 3 Plugin 化内核 v1.2（内置工具迁入 plugins/ 模块）
- 技能市场面板改为顶部标签页（技能库 / 外部插件）

---

## v0.1.6 (2026-08-09)

### 核心功能修复
- **Function Calling 完整循环**：修复 `stream_chat` 中断裂的函数调用链 — AI 调用技能后实际执行脚本、结果回传、第二轮 API 请求输出最终回复
- **WebView2 缓存自动清理**：`build.rs` 编译时注入 `BUILD_TIMESTAMP`，每次重新编译后首次运行自动清缓存，彻底解决白屏问题

### 安全加固
- **CSP 策略**：`tauri.conf.json` 添加 Content Security Policy 配置
- **API Key 加密存储**：新增 `crypto.rs` 模块，XOR + SHA-256 机器绑定密钥，API Key 不再明文存入 SQLite

### 架构重构
- **Rust 后端模块化**：`lib.rs` 从 2958 行拆分为 7 个命令子模块（`commands/{mod,settings,tools,provider,mcp_cmd,chat,memory,misc}.rs`）
- **前端组件提取**：`App.tsx` 提取 `ModelDropdown`、`types.ts`、`constants.tsx`、`ErrorBoundary` 组件
- **React 懒加载**：`SkillsPanel`/`AgentManager`/`OrchestratorPanel` 改为 `React.lazy()` + `Suspense` + `ErrorBoundary`

### 代码质量
- **Rust 错误处理**：修复 21 个高风险 `unwrap()`，改用 `expect`/`unwrap_or`/`unwrap_or_else`
- **日志系统**：release 模式启用文件日志，所有 `eprintln!`/`println!` 替换为 `log::` 宏
- **零编译警告**：Rust 编译零警告，TypeScript 编译零错误

### i18n 国际化
- **语言持久化**：`localStorage` 保存语言偏好，`t()` 支持 fallback 参数
- **翻译键扩展**：zh.json / en.json 从 ~35/52 键扩展到 ~250 键，完全对齐
- **UI 深度集成**：App.tsx ~140 处硬编码中文替换为 `t()` 调用，设置页新增语言切换

### 项目治理
- **品牌统一**：全项目 CodexHub → GenHub（托盘菜单、关于页、赞助页、聊天页等）
- **版本统一**：package.json / tauri.conf.json 统一为 0.1.6
- **临时文件清理**：删除 80+ 临时 Python 脚本和日志文件

---

## v0.1.5 (2026-08-06)

### 品牌
- 全项目品牌名从 CodexHub 更名为 GenHub
- README 重写，添加完整功能介绍和截图

---

## v0.1.4 (2026-07-26)

### 编辑器功能
- **三屏布局**：左侧 EXPLORER 220px / 中间 Monaco 编辑器 / 右侧输出区 360px
- **文件树重写**：嵌套结构、展开/折叠动画、右键菜单（新建/重命名/删除）、顶部 📄+/📁+ 按钮
- **VS Code 风格文件图标**：Python 🐍、JS/TS、HTML/CSS、Go 等语言徽章
- **Monaco 主题跟随系统**：dark→`vs-dark`，light→`light`
- **错误高亮**：`MarkerSeverity.Error` + `revealLineInCenter` 自动滚动到错误行
- **文件树持久化**：`localStorage` 键 `genhub_filetree`，5 个写入点同步
- **全屏功能**：窗口最大化 + 隐藏左右栏，Esc 退出

### Git 面板
- **GitHub 按钮**：内联 SVG logo + 文字 + 下拉箭头
- **GitHub 菜单**：克隆仓库 / 在 GitHub 上查看 / 创建仓库 / 设置 Token
- **打开文件夹**：`pick_folder` 选择目录，切换工作区
- **非 Git 目录浏览**：显示文件列表，点击文件夹进入
- **中文化**：主分支/拉取/推送/提交/暂存/修改/未跟踪/已同步 等
- **加载提示**：文件列表加载中显示旋转图标 + "正在加载文件，请稍后……"

### 性能优化
- **目录读取**：排除 `.fingerprint`/`.cargo` 等 Rust 构建目录，避免显示 4 万+ 临时文件
- **GitHub 菜单**：`transition: all` → `transition: background-color`，`React.memo` 包裹菜单项
- **fetchStatus**：移除 `workspaceDir` 依赖，避免循环重渲染

### 修复
- GitHub 菜单连续点击卡死（`menuClosingRef` 标记）
- GitHub 菜单点击无反应（`window.open` → Tauri shell `open`）
- 目录加载性能问题（排除构建目录）
- Shell 多行执行（临时 `.bat` 文件）

---

## v0.1.3 (2026-07-25)

### 新功能
- Code Runner 多语言执行支持（Python/JavaScript/Shell）
- stdin 输入支持（后端 `Stdio::piped()`）
- Git 操作面板（状态/提交日志/分支三 Tab）
- 公告系统（WordPress CPT `announcement`）
- 本地反向代理网关（127.0.0.1:7899）

### 改进
- 产品页 Hero 区域重构
- Logo 替换为 GenHub
- 使用手册旧文清理

### 修复
- 文章 ID 207 截断问题
- 火山引擎（doubao）配置修复

---

## v0.1.2 (2026-07-18)

### 新功能
- 截图三件套（全屏截图→overlay 选区→canvas 裁剪→保存）
- 会员 + Token 全链路打通（WordPress 注册 → One API 账户自动创建）

### 改进
- 产品页兼容性标记
- 头像方案改为渐变首字母 div

---

## v0.1.0 (2026-07-04)

### 首次发布
- 8 个 CLI 工具管理（Claude Code/Claude Desktop/Codex/Gemini CLI/OpenCode/OpenClaw/Hermes Agent/Qoder CLI）
- 10 个 Provider 预设
- Token 计量统计（SQLite 持久化）
- 统一两栏 UI（32px 图标轨道 + 主区域）
- 浅色/深色主题切换
- 技能系统（npm 安装 + ZIP 安装）
- 环境检测汇总页面
