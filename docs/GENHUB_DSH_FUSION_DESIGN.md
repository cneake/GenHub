# GenHub × deepseek-harness 融合架构设计书

> 版本：v0.3 · 2026-09-01 · 状态：Phase 1 事件溯源日志（后端 event_log.rs + 前端会话回放面板 SessionTimeline）✅；Phase 2 capability seam（后端 capability.rs 决策 + 前端能力权限面板 CapabilityPanel）✅；Phase 3 Plugin 化内核（0.1.11 + v1.2）✅；Phase 4 已并入「技能市场」（外部进程桥插件作为进程桥来源类型，不另开独立市场）✅
> 定位：**混合战略**——保留 GenHub 自研护城河，吸收 deepseek-harness（dsh）架构能力，但全部**自研实现**，不套用其 TypeScript 代码。

## 1. 战略边界

### 1.1 自研护城河（保留，不碰）
| 能力 | 现状 | 说明 |
|---|---|---|
| Tauri 桌面壳层 | 已上线 0.1.8 | 本地优先、隐私/离线、系统原生集成 |
| 可视化任务链 UI | A 完成 | 任务步骤图形化 |
| 子 Agent 编排界面 | C 完成 | delegate_agent + general/plan/build preset |
| 用量计费报表 | P4 完成 | 按工具/模型/日聚合 + 预警 |
| 自动更新 Updater | 已上线 | minisign 免费密钥，无感升级 |

### 1.2 从 dsh 借鉴的能力（吸收后自研）
| 模块 | dsh 做法 | GenHub 借鉴点 |
|---|---|---|
| 插件化内核 | Everything is a Plugin / Cordis 运行时 | 工具即插件，统一生命周期 |
| 事件溯源日志 | event-sourced session log | 每轮循环存不可变事件，可回放/审计 |
| capability seam | 声明式能力模型 | 比 per-category 更细的权限 |
| 插件管理 UI | MCP 管理界面 | 增删改查/启停 MCP server、写外部 CLI 配置、拉起进程（**已完成**） |
| 插件市场/生态 | 动态外部插件 | 用户已有「技能市场」(Skills Marketplace) 已覆盖扩展安装；外部进程桥插件作为技能市场的**一种「进程桥来源」类型**（manifest + ~/.genhub/plugins/ + minisign 签名），**已落地，不另开市场** |

## 2. 借鉴模块设计

### 2.1 Plugin 化内核（Phase 3，动核心，最后做）
**目标**：把现有工具注册表（`harness_tools.rs` 的 read/write/edit/ls/grep/find_files/cmd/web_search/web_fetch + mcp__*）重构为「工具即插件」。

```rust
trait Plugin {
    fn name(&self) -> &str;
    fn version(&self) -> &str;
    fn capabilities(&self) -> Vec<Capability>;
    fn register_tools(&self, reg: &mut ToolRegistry);
    fn init(&self, ctx: &PluginContext) -> Result<()>;
    fn shutdown(&self);
}
```

- 内置插件分组：`core_fs`（read/write/edit/ls/grep/find_files）、`core_shell`（cmd）、`core_net`（web_search/web_fetch）、`mcp_bridge`（mcp__*）
- v1 仅内置编译期插件；v2 支持外部动态插件（独立进程/动态库）
- MCP server 视为「外部插件源」，由 `mcp_bridge` 统一桥接

### 2.2 事件溯源会话日志（Phase 1，先落地）
**目标**：Agent 每次循环的步骤存为不可变事件流，可回放、可审计、可调试。

**事件类型（JSON Lines，每行一个）**：
```
SessionStart { id, model, profile }
UserMessage { content }
AgentThought { text }
ToolCall { tool, args, call_id }
ToolResult { call_id, ok, output, cost_ms }
SubAgentSpawn { preset, budget }
Retry { reason, attempt }
LoopDetected { round }
TokenBudget { used, limit }
SessionEnd { reason }
```

**存储**：`~/.genhub/sessions/<session_id>.jsonl`
**回放器**：从 .jsonl 重建会话状态，前端可「时间线拖拽回看」
**与现有 P2 审计合并**：`get_audit_log` 升级为统一事件总线，审计表由事件流派生
**低风险原因**：纯追加写入，不改现有执行路径；可灰度（先写文件，UI 后接）

### 2.3 capability seam 权限（Phase 2）
**现状**：per-category（read/write/command）+ 用户命令禁用名单
**目标**：声明式能力模型

**capability 枚举**：
```
fs.read, fs.write, net.http, net.search, shell.exec, mcp.use, subagent.spawn
```

**profile**：
- `default`：fs.read + net.search + net.http(高风险 ask) + 无 shell
- `relaxed`：+ fs.write + shell.exec(ask)
- `strict`：仅 fs.read + net.search
- `per-user`：用户自定义开关

**迁移**：现有 read/write/command 策略映射为 capability 组合，白名单/禁用名单保留。

### 2.4 外部插件机制（Phase 4，已并入「技能市场」）

> **范围澄清（2026-09-01 用户拍板）**：
> 1. 界面已有的 **MCP 管理 UI** 即"插件管理"基座（已完成）。
> 2. 用户已有的 **「技能市场」(Skills Marketplace)** —— WordPress 后端 + 本地 `skills/` 安装 —— 已覆盖"用户装扩展"这一层，**就是真正的市场**。
> 3. 因此 Phase 4 不再另开一个独立"插件市场"。原设计书的"动态外部插件"降级为**技能市场底下的一种「进程桥来源」类型**：开发者可发布进程桥插件（manifest + 进程），由 `PluginHost` 经 `ext__<id>__` 路由加载，与技能市场的 ZIP/npm 技能并列展示。

**已完成**
- 插件管理基座：MCP 管理 UI + Plugin 化内核（Phase 3 v1.1 + v1.2）。
- 外部插件进程桥（`plugin_manifest.rs` + `external_plugin.rs`）：`~/.genhub/plugins/` 发现 + manifest 解析 + **minisign 签名校验**（复用 updater 公钥）+ JSON-RPC 2.0 over stdio 桥接 `PluginHost`，工具名前缀 `ext__<id>__`。
- 示例外置插件 `examples/plugins/demo/`（放到 `~/.genhub/plugins/demo/` 即被动态加载）。
- 接入 Agent：主 Agent（`chat.rs`）与子 Agent（`subagent.rs`）均已注入 `ext__*` 工具。

**后续（可选，非里程碑）**
- 在「技能市场」UI 增加"进程桥插件"来源页签，与 ZIP/npm 技能并列。
- 社区仓库（未来）。

## 3. 落地路线图
| 阶段 | 模块 | 风险 | 依赖 | 验收标准 |
|---|---|---|---|---|
| Phase 1 | 事件溯源日志 | 低 | 无 | chat.rs 每轮 append 事件；能回放 |
| Phase 2 | capability seam | 中 | Phase 1 事件总线 | 权限按 capability 决策；审计由事件派生 |
| Phase 3 | Plugin 化内核 | 高 | Phase 1/2 | 内置工具全走 Plugin trait；MCP 桥接 |
| Phase 4 | 外部插件机制并入「技能市场」 | 中 | Phase 3 | 外部进程桥插件经 PluginHost 加载（ext__ 前缀）；示例 demo 插件可动态加载；作为技能市场的进程桥来源类型，不另开独立市场 |

## 4. 设计原则
1. 借鉴理念、自研实现、不引入 dsh 的 TS 依赖
2. 本地优先、隐私优先（会话日志默认本地，不上云）
3. 不破坏现有 A/B/C/P1-P4 + updater 功能
4. 每阶段独立可验收、可灰度

## 5. 与 dsh 的对标结论
- dsh：206k stars / MIT / TypeScript / Cordis 运行时 / 事件溯源日志 / capability seam
- GenHub 已有对应能力：P3(MCP 接入)、P2(权限/审计)、P1(压缩/重试/预算)、C(子 Agent)
- 差异点：GenHub = 桌面原生 + 可视化 + 本地优先；dsh = CLI/Web 服务端
- 中期备选（**未采纳**）：Tauri 壳层包 dsh SDK。用户决策：自研内核，仅借鉴架构。
