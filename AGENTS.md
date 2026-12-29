# roxy-arxml 协作约定

## 与 canvat 的边界

- 能用 canvat 原生能力实现的 UI/交互/样式，优先直接使用 canvat，不在应用层重复手写。
- 如果认为 canvat 能力不够，不要在本仓库做 workaround，也不要复制、内联或改写一份 canvat 框架代码。
- 遇到 canvat 缺口时，先征得用户同意，再唤醒 canvat session：先按标题搜索标题含 `canvat` 的 session：

  ```powershell
  opencode api session.list --param "search=canvat"
  ```

- 找到已有 canvat session 后，通过 opencode API 的 `tools.opencode.session.prompt` 向其发消息，复用它按 canvat 仓库自身的 `AGENTS.md` 流程完成修改、验证和提交。
- 没有找到时，通过 opencode 接口新建一个指向 canvat 仓库、标题含 `canvat` 的 session，再让其按 canvat 自身的 `AGENTS.md` 流程处理。
- canvat 侧提交完成后，回到本仓库升级 `Cargo.toml` 中 canvat 依赖的 `rev`，并同步更新相关文档（如 `docs/MIGRATION.md`、`docs/PLAN.md`）。

## 产品定位（2026-12-29 更新）

- Roxy ARXML 的长期目标是 **A Vendor-Neutral AUTOSAR Classic Engineering Workbench**：保留通信矩阵主线，逐步扩展到独立数据字典、SWC/组合架构、系统映射、SWC 内部行为、完整 System Description/ECU Extract、MATLAB/Simulink 集成和 Pre-Build Validation。完整路线和当前差距以 `docs/PLAN.md` 为准。
- **不要继续把旧限制当成永久规则**：SWC 设计、数据字典、组合、部署、内部行为已经进入规划核心范围；System Composer 是可选协作工具，不再是必经中间环节。当前版本仍只支持外部 SWC ARXML 的只读端口对比，这是实现状态，不是长期边界。
- **实际能力与规划必须分开写**：README、帮助、诊断和界面文案只能声明已经实现的能力；尚未实现的 Stage/Phase 目标只写在 PLAN/设计文档中，并明确标为规划/待验收。不要因为 PLAN 中存在某个页面或导出器就提前把它写成已实现。
- 供应商中立是核心约束：领域模型、ARXML 输出和诊断优先使用 AUTOSAR 标准结构，不绑定特定供应商；不实现 AUTOSAR OS、BSW、MCAL、RTE 生成器或供应商专有 ECUC 生成器。通用 ECUC 编辑属于后续可选元数据驱动扩展，不能阻碍系统设计与 MATLAB 集成。

## 领域模型与新功能

- 保持**领域模型优先、UI 只是投影**。新对象使用 `model/ids.rs` 的类型化 ID 和显式关系，不把 SWC/Port/Runnable 等对象塞进只表示通信矩阵的字段或字符串约定中。
- 不重复维护同一事实；通信矩阵、独立数据字典、SWC/组合、系统映射和导出计划共享同一语义。系统映射必须支持扇出、多实例和多对多关系，不假设它是一棵简单树。
- 区分 SWC Type 与 ComponentPrototype/Instance；区分 ECU 内部通信与跨 ECU 通信；区分 Runnable 的触发需求与 OS Task 的调度/优先级/资源/底层配置。
- 自动生成对象和手工设计对象必须能共存：新增或修改数据字典/接口/SWC 功能前，先明确**所有权、生成来源、稳定身份和重新生成规则**，不得无条件覆盖用户手工编辑；冲突和无法自动更新的内容写入诊断/差异报告。
- 渐进扩展现有 `Comm`/`IfModel`/`Project`，不做无边界重写。新领域优先新增模块并复用现有诊断、基线、可追溯性、表格/Inspector 和 canvat 原生能力；修改工程格式必须递增 `format_version` 并提供迁移/往返测试；不要删除现有通信、DBC/FIBEX、接口导出路径直到替代实现有等价测试覆盖。
- 图形化视图（Composition/Deployment/Data Flow/Traceability 图）不是前置条件；优先表格、属性 Inspector、引用导航、筛选和批量编辑；图形视图必须与表格共享同一模型。

## MATLAB / Simulink 集成

- 不实现 Simulink 框图编辑、仿真引擎或应用代码生成；不直接解析/修改 `.slx` 文件。
- MATLAB Bridge 是独立可选模块，通过官方 API（`arxml.importer`、`createComponentAsModel`、`createCompositionAsModel`、`updateModel`、`updateAUTOSARProperties`、`autosar.api.*`）和 `matlab -batch` + JSON/诊断报告集成；核心领域模型和 ARXML 设计/导出在没有 MATLAB 时必须继续可用。
- 模型同步必须考虑权威来源、手工修改保护、差异预览、更新前备份、破坏性操作确认、失败处理和 MATLAB 版本/许可证差异；不能只靠全量重新生成模型。
- 应用代码生成与 BSW/RTE 配置生成可以并行，不要把流程写成必须等待 MATLAB 的单一线性链；真实 MATLAB/下游工具验收未执行时只能标为待验收，不得声明兼容已验证。

## 验证与文档

- 领域模型、引用删除/重命名、ARXML 读写往返、Schema/语义校验、工程保存/重开与格式迁移、样例回归、原生 GUI 编辑和 CLI/CI 都必须有对应测试；纯 XSD 通过不等于功能完成。
- 外部工具验收记录集中在 `docs/ACCEPTANCE.md`；记录具体 MATLAB/Vector/DaVinci 版本、步骤、失败原因和日期。合成夹具优先，真实供应商文件不得引入仓库。
- 修改定位、范围、阶段计划时同步 `docs/PLAN.md`、`README.md` 和本文件；修改已完成能力时同步 README/README 的页面与诊断说明，删除过时说法，不把计划项混入实际能力清单。
