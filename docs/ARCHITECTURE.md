# Phase 0 架构决策与接口契约

本文件记录 Phase 0（现状审查与架构准备）定稿的架构决策、领域模块边界、所有权/稳定身份
规则、工程格式版本策略和 MATLAB Bridge 协议契约，并随 Phase 1/2 实现更新。当前产品实际
能力仍以 [README](../README.md) 为准，阶段目标和验收见 [PLAN.md](PLAN.md)。

代码契约对应：

- `src/model/ownership.rs`：稳定身份、对象来源/所有权和更新决策表。
- `src/model/domains.rs` 与 `src/model/{dictionary,software,mapping,behavior,diff,pre_build}.rs`：
  领域模块边界；`dictionary`/`software`/`mapping`/`behavior` 已填充领域对象，`diff` 提供跨
  领域语义差异，`pre_build` 统一汇总领域/导出诊断。
- `src/project.rs`：`.raproj` 工程后缀和当前 `format_version` 12 的 `domains` 容器（v7 建立
  容器，v8 填充数据字典与 SWC，v9 填充最小 InternalBehavior，v10 填充组合/部署与系统映射，
  v11 填充扩展 InternalBehavior，v12 增加 InterRunnableVariable Read/Write 访问列表），
  只接受当前格式版本。
- `src/bridge/protocol.rs`、`src/bridge/roxy_bridge.m`、`src/bridge/runner.rs` 与
  `src/bridge/sync.rs`：MATLAB Bridge JSON 协议 v1（`ImportComposition`、`UpdateProperties`、
  `ApplyUpdate` 可带可选 `effective_arxml_path`）、MATLAB 侧官方 API 脚本、进程运行器与
  Rust 侧模型/设计差异比较、稳定变更 ID、冲突标记及选择性合并 ARXML 生成。

项目处于 Alpha 阶段：公共 API 和工程格式不做向后兼容；旧格式、旧后缀与 legacy 兼容层
不再保留，旧的 `src/server/` 测试期 HTTP 契约夹具和不必要的兼容分支已移除。

---

## 1. 现有实现审计（字段级摘要）

### 1.1 `Project` 与 `ProjectFile`

现有工程由内存 `model::Project` 和落盘 `project::ProjectFile` 组成。落盘格式是 JSON，
当前 `format_version = 12`，扩展名为 `.raproj`。Alpha 阶段只读取当前格式版本，其他版本
直接拒绝，不做迁移。

| 区域 | 现有字段 | 所有权/持久化事实 |
|---|---|---|
| 工程身份 | `name`, `path`, `source_file` | `name` 可保存；`path` 是打开位置，不写入 JSON |
| 通信源 | `source_paths`, `source_stamps`, `source_documents` | 源矩阵路径与指纹持久化；仅在无可重读路径时内嵌源文本 |
| 通信模型 | `comm`, `matrix_edited`, `matrix_origin` | 通信矩阵在编辑后嵌入工程；原始名称用于重命名回退 |
| 生成接口 | `model` (`IfModel`), `rules`, `confirmed_types`, `generation` | 由通信矩阵生成的接口/数据元素/类型投影，保留手工编辑状态 |
| 映射/基线 | `mapping_baseline`, `export_report`, `matrix_report`, `last_export`, `supplier_files`, `layout` | 导出与对比记录、表格布局均随工程保存 |
| 诊断 | `diagnostics`, `logs`, `provenance` | `provenance` 是导入时重建的运行时映射，不落盘 |
| 新领域 | `domains` | `dictionary`/`software`（Phase 1）和 `behavior`（Phase 2 最小 Runnable/Event/DataAccess）；`mapping` 留待后续阶段 |

当前 `IfModel` 中的 `DataElement.status`（`GenStatus`）和 `Interface.edited`、`DataType.edited`
已经表达了“生成对象被手工修改/冲突/孤立”的局部规则；`Project::matrix_origin` 与导入
`provenance` 分别记录重命名来源和 ARXML 来源。它们继续保留，不与新领域所有权字段混用。

### 1.2 当前未实现的部分

`IfModel` 只服务通信矩阵生成的接口材料，独立数据字典、SWC、Composition/Prototype/连接器、
Deployment 已位于 `domains.software`，多对多系统映射位于 `domains.mapping`；`src/arxml/swc_diff.rs`
仍只读对比外部 SWC ARXML 端口。Phase 2 已把最小 Runnable/Event/DataAccess 写入
`domains.behavior`，并实现 MATLAB Bridge runner 与官方 API 脚本；Phase 3 已实现完整
System Description/目标 ECU System Extract（`system_export.rs` 合并软件与通信 ARXML）。
Phase 4 已把 ServerCallPoint、ParameterAccess、PerInstanceMemory、Explicit/Implicit
InterRunnableVariable、SWC Service Dependency/BSW Service Need 加入 `domains.behavior`，
并新增 `model/system_trace.rs` 跨层追溯/反向查询及扩展 `SignalImpact`；Phase 5 已新增
`model/pre_build.rs` 统一 Pre-Build Validation 和 `autosave.rs` 崩溃恢复草稿；Phase 6 已
新增交互式组合/映射/行为表单、`model/diff.rs` 语义差异、`native/graph.rs` 文字节点连线式
图形追溯，以及 `bridge/sync.rs::selective_arxml`/`--select`/`--keep-model` 选择性同步与
冲突保留。Phase 7 已增加 `createCompositionAsModel` 系统级导入/快照/预览/更新、
`updateAUTOSARProperties` 属性更新、ParameterInterface/ParameterAccess 与显式 IRV Read/Write
访问，以及 Composition 原型/连接器/部署变化跟踪；R2026b 验收记录在 ACCEPTANCE 1.1.6/1.1.7。
大型图形化架构编辑器不做；DaVinci/Vector/下游工具由用户后续自测。

---

## 2. 稳定身份与所有权规则

### 2.1 稳定身份

- 新领域对象（数据字典、SWC/组合、映射、InternalBehavior）使用独立的 `StableId`（不透明、
  JSON 字符串），在创建时分配一次并随工程保存。
- `StableId` 不从显示名称、数组下标或 ARXML 路径推导；重命名、移动、重开和重新生成后保持
  不变。删除后不复用已有身份。
- ARXML 路径、文件来源和生成器名称是 `Ownership` 的属性/导出投影，不充当身份。
- 现有通信对象继续使用既有的类型化整数 ID；它们不因 Phase 0 改变 wire format。Phase 1
  新增持久化字典对象时使用新的类型化 ID + `StableId`，不复用现有仅用于生成投影的
  `ApplicationDataTypeId`/`ImplementationDataTypeId`/`DataTypeMapId`。

### 2.2 所有权字段

`model::ownership::ObjectMetadata` 包含 `StableId` 与 `Ownership`：

| `OwnershipKind` | 含义 | 是否可被来源更新 |
|---|---|---|
| `Manual` | 工程师在 roxy 手工创建/编辑 | 否 |
| `Generated` | roxy 生成器产生（例如通信/接口生成） | 仅在未手工修改时 |
| `Imported` | 从外部 ARXML 导入并由源文件拥有 | 仅在未手工修改时 |
| `ExternalSync` | 外部工具（例如后续 MATLAB 同步）维护 | 仅在未手工修改时 |

`Ownership` 还保存 `source_file`、`arxml_path`、`generator` 和 `baseline`（所有者上次写入
内容的指纹）。当前内容与 `baseline` 不同即视为本地已修改；不使用“最后一次编辑时间”猜测。

### 2.3 更新决策表

所有生成、导入更新和外部同步在替换对象前调用 `decide_update(existing, local_modified,
incoming)`；`incoming = None` 表示来源不再产生该对象。

| 现有对象 | 本地已修改 | 来源 incoming | 决策 | 调用方行为 |
|---|---|---|---|---|
| 无 | 任意 | 有 | `Create` | 创建对象并记录所有权与基线 |
| 无 | 任意 | 无 | `NoChange` | 不创建 |
| `Manual` | 任意 | 有/无 | `KeepLocal` | 不覆盖、不删除；如与生成对象同名/同路径则产生诊断 |
| 非 `Manual` | 否 | 无 | `Orphan` | 保留对象并标记孤立，等待复核，不静默删除 |
| 非 `Manual` | 是 | 无 | `Orphan` | 同上 |
| 非 `Manual` | 否 | 与 `baseline` 相同 | `NoChange` | 无变化 |
| 非 `Manual` | 是 | 与 `baseline` 相同 | `KeepLocal` | 保留本地修改，不覆盖 |
| 非 `Manual` | 否 | 与 `baseline` 不同 | `Update` | 更新内容并刷新 `baseline` |
| 非 `Manual` | 是 | 与 `baseline` 不同 | `Conflict` | 保留本地内容，报告冲突并等待选择/合并 |

补充约束：

- 自动生成对象和手工对象可并存；生成器只更新具有 `Generated` 所有权且无本地修改的对象。
- 删除/重命名被引用对象时必须先检查显式关系，诊断引用位置；不能通过名称约定自动修复。
- `Conflict`/`Orphan` 必须进入问题面板或差异预览，不能只写入日志。
- 现有 `GenStatus`/`provenance` 在 Phase 1 首次引入字典对象时逐步映射到上述规则；已有通信
  生成链路在行为对齐测试完成前不迁移、不删除。

---

## 3. 领域模块边界、类型化 ID 与 UI 投影

### 3.1 模块边界

`model/` 按领域拆分，不把新对象塞进 `Comm` 或 `IfModel`：

| 模块 | 负责内容 | 不负责内容 |
|---|---|---|
| `model::dictionary` | 独立 ADT/IDT、DataTypeMappingSet、CompuMethod/Unit/BaseType/Constant/Parameter、独立 Sender-Receiver/Client-Server 接口 | 通信矩阵信号布局、生成接口投影 |
| `model::software` | SWC Type、Port/PortInterface/ComSpec、Composition、Prototype、Connector、Deployment | 算法实现、Simulink 框图、OS Task/BSW 配置 |
| `model::mapping` | SystemSignal ↔ DataElement ↔ Port/ComSpec ↔ Runnable DataAccess ↔ Simulink 元素的显式多对多关系 | 用名称/扁平字段隐式推断关系 |
| `model::behavior` | Runnable、Event、DataAccess（Phase 2）；ServerCallPoint、PerInstanceMemory、Explicit/Implicit InterRunnableVariable、ParameterAccess、SWC Service Dependency/BSW Service Need（Phase 4） | OS 调度/优先级、BSW/MCAL 实现 |
| `model::ownership` | 稳定身份、所有权、更新决策纯规则 | 文件读写、编辑器、进程调用 |
| `bridge` | MATLAB Bridge 进程边界与 JSON 协议 DTO | AUTOSAR 领域语义、`.slx` 解析/修改 |

`ProjectDomains` 在 `.raproj` 顶层以 `domains` 保存上述四个子域，和现有 `comm`（通信快照）
及 `model`（生成接口投影）并列；新领域对象始终随工程持久化，不依赖重新读取外部源文件。
`arxml/` 后续按共用读取/写出路径扩展，不复制 XML 解析器。

### 3.2 类型化 ID 计划

沿用现有 `model/ids.rs` 的类型化 ID 定义。Phase 1 起新增持久化对象使用独立的类型化 ID
（在各自模块或统一的 `ids` 中定义，不复用语义不同的旧 ID），每个对象同时携带 `StableId`：

| 领域 | 计划 ID 类型 |
|---|---|
| 数据字典 | `DictionaryDataTypeId`, `DictionaryInterfaceId`, `DictionaryElementId`, `MappingSetId`, `ConstantSpecificationId`, `ParameterId` |
| 软件架构 | `SwComponentTypeId`, `SwPortId`, `SwCompositionId`, `SwPrototypeId`, `SwConnectorId`, `SwDeploymentId` |
| 系统映射 | `SignalMappingId`, `PortMappingId`, `BehaviorMappingId` |
| 内部行为 | `RunnableId`, `RunnableEventId`, `DataAccessId`, `ServerCallPointId`, `ParameterAccessId` |

关系使用这些类型化 ID 或 `StableId` 显式存储；枚举/字符串不得承载对象身份。若后续需要统一
索引，在查询层建立投影，不改变对象身份。

### 3.3 统一搜索与 Inspector 投影

- 领域模型仍是唯一事实源；UI 不直接持有/修改 XML 或 JSON 路径。
- 查询/页面层引入统一的 `ObjectRef`（计划包含 `Comm(Key)`、`Dictionary(DictionaryRef)`、
  `Software(SoftwareRef)`、`Mapping(MappingRef)`、`Behavior(BehaviorRef)`）。每个领域提供
  “列出对象/读取属性/解析引用”的统一描述，搜索索引、表格、属性 Inspector 和引用导航共用
  同一描述，不各自推断。
- 新建领域前不提前把空对象放进现有 `Kind` 枚举；等 Phase 1 有真实对象后再添加 `ObjectRef`
  变体、属性分组和页面投影。
- 诊断对象定位、引用跳转和撤销/重做都使用 `ObjectRef` 或对应的强类型引用。

---

## 4. 工程格式 `.raproj` v12 与版本策略

### 4.1 后缀

- 工程保存/打开对话框与拖放只接受 `.raproj`（大小写不敏感），`default_name` 生成 `.raproj`。
- 不再接受旧后缀 `.roxyproj`；Alpha 阶段不保留后缀兼容分支。
- 原生菜单/帮助、README 和相关文档同步使用 `.raproj`。

### 4.2 版本与字段

`FORMAT_VERSION = 12` 使用强制的顶层 `domains` 字段；Phase 0 的 version 7 建立容器，
Phase 1 的 version 8 将 `dictionary`/`software` 状态持久化，Phase 2 的 version 9 在
`behavior` 中持久化 Runnable/Event/DataAccess，Phase 3 的 version 10 在 `software` 中
增加 Composition/Prototype/连接器/Deployment 并在 `mapping` 中持久化多对多 SystemMapping，
Phase 4 的 version 11 在 `behavior` 中增加 ServerCallPoint/ParameterAccess 以及
PerInstanceMemory/InterRunnableVariable/BSW Service Need，Phase 7 的 version 12 为
InterRunnableVariable 增加 `read_by`/`written_by` 访问列表：

```json
{
  "format_version": 12,
  "name": "Example",
  "model": { "interfaces": [], "elements": [], "types": [] },
  "domains": {
    "dictionary": {},
    "software": { "components": [], "ports": [], "compositions": [], "deployments": [], "next_identity": 0 },
    "mapping": { "mappings": [], "next_identity": 0 },
    "behavior": {
      "runnables": [],
      "per_instance_memories": [],
      "inter_runnable_variables": [],
      "bsw_service_needs": [],
      "next_identity": 0
    }
  }
}
```

- `ProjectFile` 顶层字段均为严格字段；版本号不是当前 `FORMAT_VERSION` 的文件明确拒绝。
  模型内部可选属性的 serde 默认值只服务当前结构解析，不代表旧版本迁移。
- 当前 `comm` 与 `model` 字段语义、源路径/指纹重读规则、内嵌矩阵边界保持不变；新领域状态
  只写入 `domains`，不与内嵌矩阵混用。
- 后续每次新增持久化字段时：递增 `FORMAT_VERSION`、更新本文件/`PLAN.md` 和往返测试；
  破坏性格式变化明确拒绝，不静默重解释。Alpha 阶段不添加迁移胶水。
- `Comm` 的工程 wire 形状只保留当前表达：Frame 使用完整 `pdus` 列表、Network 使用 `vlans`
  列表、PDU 不重复写旧的 `frame`/`sender`/`container`/`multiplexed_parent`/`secured_parent`
  单值投影。

### 4.3 已落地测试

- 当前格式工程保存/重开与 `domains` 往返测试。
- 非当前 `format_version` 文件被拒绝的测试。
- `.raproj` 默认命名、路径识别与当前后缀测试。
- `model::domains` 测试严格字段解析和空 `ProjectDomains` 的 JSON 往返。

---

## 5. MATLAB Bridge 实现契约（Phase 2）

### 5.1 进程边界

- MATLAB 是可选外部依赖；核心模型、通信矩阵、数据字典、SWC/System Description/ECU Extract
  和 Pre-Build Validation 不依赖 MATLAB 运行。
- Rust 侧只生成请求 JSON、启动 MATLAB 批处理进程并读取响应 JSON；不链接 MATLAB 库、不
  解析/修改 `.slx`、不把 MATLAB 对象模型塞进 AUTOSAR 领域模型。
- 调用形态为工作区内生成的 `roxy_bridge.m` + `request.json` + `matlab -batch`，stdout/stderr
  写入工作区日志只作为诊断附件；真实结果以响应 JSON 为准。runner 支持 `ROXY_MATLAB` 指定
  可执行文件、`ROXY_MATLAB_TIMEOUT_SECS` 超时、缺失可执行文件/超时/无响应 JSON 的合成
  `RXB-000x` 诊断。
- 每次调用前通过 `ProbeEnvironment` 检测 MATLAB 版本/release、平台、AUTOSAR Blockset、
  Simulink 与许可证状态；能力缺失或版本不支持返回 `Unsupported`，不得假设所有环境一致。
- `src/bridge/roxy_bridge.m` 只调用官方 API（`arxml.importer`、`createComponentAsModel`、
  `updateModel`、`autosar.api.getAUTOSARProperties`、`autosar.api.getSimulinkMapping`、
  `autosar.api.validateModel`）。创建模型时使用 `FunctionCallSubsystem`、`UseValueTypes=true`
  和同目录 `*_types.sldd` 数据字典，并在保存前 `saveChanges`，确保重开/更新可编译。
- `src/bridge/sync.rs` 将 MATLAB 读回快照与 Rust 解析的 SWC 设计 ARXML 对比，生成端口/
  Runnable/Event/DataAccess 的 added/changed/removed 差异；`preview_update` 只读并返回
  SHA-256 预览令牌（ARXML + 模型 + 组件路径）。`apply_update` 重算令牌，令牌过期返回
  `RXB-1032`；先写显式备份，备份失败返回 `RXB-1033`；`updateModel` 失败时回滚备份并返回
  `RXB-1035`。真实 MATLAB R2026b 验收结果见 [ACCEPTANCE](ACCEPTANCE.md) 1.1.2。

### 5.2 协议 v1

常量 `PROTOCOL_VERSION = 1`，请求/响应结构见 `src/bridge/protocol.rs`：

- `BridgeRequest { protocol_version, request_id, workspace, command }`
- `BridgeCommand`：`probe_environment`、`import_component`、`read_model`、`preview_update`、
  `apply_update`；导入/预览/应用命令可带可选 `component` 指定 ARXML 中的组件路径。
- `BridgeResponse { protocol_version, request_id, status, environment?, diagnostics[], payload? }`
- `BridgeStatus`：`Ok` / `NeedsReview` / `Failed` / `Unsupported` / `Cancelled`；只有 `Ok`
  是成功。
- `BridgeEnvironment`：MATLAB 版本/release/平台、`autosar_blockset`、`simulink`、
  `license_ok`、已探测的官方 API `capabilities`。
- `BridgeDiagnostic { code, severity, message, object_path?, suggestion? }`；Bridge 诊断
  由调用方映射到问题面板/报告，核心模型不直接依赖 MATLAB。

### 5.3 更新与失败语义

- `preview_update` 只读，返回差异计划、受影响对象和 `preview_token`；不写模型。每条
  `PreviewChange` 带稳定 `id`（`chg-xxxxxxxx`）和 `conflict` 标记；`removed` 表示模型有而
  设计无的对象，属于可能丢失人工模型的冲突项。
- 选择性同步：Rust 根据指定 `--select`/勾选集合（及未选/保留冲突项）生成一份合并 ARXML，
  未选 `changed` 回退到模型快照值、未选 `added` 移除设计对象、未选 `removed` 尽力加回模型
  对象（无法从快照重建的模型独有 DataAccess 会明确报错要求显式选择应用设计）；合并文件通过
  `effective_arxml_path` 传给 MATLAB，`preview_token` 仍校验原始 ARXML 与模型，避免把选择
  结果误当作新设计令牌。
- `apply_update` 必须带有效 `preview_token` 和 `backup_path`，MATLAB 侧先确认备份成功，
  再调用官方 API（`arxml.importer` 读取原始/合并 ARXML、`updateModel`、
  `updateAUTOSARProperties`、`autosar.api.*` 等）应用更新；备份失败即中止。该流程同时覆盖
  组件模型与 Composition 模型；Composition 快照/差异覆盖 ComponentPrototype、Connector、
  SwcToEcuMapping，并展示 SystemMapping/Root。
- `import_composition` 调用 `createCompositionAsModel`：空目录用 `UseValueTypes` 和
  `*_types.sldd` 创建组合及组件模型；目录内已有组件 `.slx` 时通过 `ComponentModels` 复用。
- `update_properties` 先备份，再按可选 `RootPath`/`Category`/`Package` 调用
  `updateAUTOSARProperties`；失败恢复备份并返回 `RXB-1035`。只读 Parameter 数据与宽范围更新
  同时出现时 MATLAB 可能报只读错误，因此调用方应给出精确 `RootPath`/`Category`。
- `read_model` 快照包含端口/Runnable/Event/DataAccess、扩展行为对象（ParameterAccess、
  PerInstanceMemory、ServiceDependency、IrvAccess）以及 Composition 原型/连接器/部署；
  DataAccess 列表中过滤 ParameterAccess 与 IrvAccess 子类路径。
- 模型已变化、`preview_token` 过期或存在无法自动合并的手工修改时返回 `Failed` + 冲突诊断，
  保留用户模型并提示重新预览；算法实现冲突不能静默覆盖。
- 协议版本不匹配由 `check_protocol_version`/`BridgeRequest::validate` 在任何 MATLAB 调用前
  拒绝；缺失路径、空 token 等请求同样在调用前失败。
- 当前固定诊断码包含：`RXB-0001` MATLAB 缺失/启动失败、`RXB-0002` 无有效响应、`RXB-0003`
  协议/请求不匹配、`RXB-0004` 超时、`RXB-1001` 许可证/Blockset 缺失、`RXB-1002..1014`
  导入/数据字典错误、`RXB-1020/1021` 模型读取/加载失败、`RXB-1032` 预览令牌过期、
  `RXB-1033/1034` 备份路径/写入失败、`RXB-1035` 更新失败并回滚、`RXB-2002` 模型校验
  需要复核；错误检查与真实 MATLAB 版本/许可证验证结果记录在
  [ACCEPTANCE.md](ACCEPTANCE.md) 1.1.2。

---

## 6. Phase 0 验收对照

| Phase 0 要求 | 交付 |
|---|---|
| 模型/工程格式字段审计 | 本文件第 1、4 节 |
| 所有权/来源/稳定身份与冲突处理 | `model/ownership.rs` + 契约测试；本文件第 2 节 |
| 跨模块边界与类型化 ID 计划 | `model/domains.rs` 及四个领域占位模块；本文件第 3 节 |
| 统一搜索/Inspector 投影方式 | 本文件第 3.3 节 |
| 当前工程版本与严格校验/往返测试 | `.raproj` v12 严格字段与 `domains` 容器；非当前版本拒绝测试 |
| MATLAB Bridge 进程边界/JSON/检测/失败语义 | `bridge/{protocol,runner,sync}.rs` + `bridge/roxy_bridge.m` + 契约/真实 MATLAB 测试；本文件第 5 节 |
| 旧待办保留与映射 | [PLAN.md](PLAN.md) 第 5 节 |

当前全量回归仍须通过；Phase 1/2 已按 PLAN 落地独立数据字典、SWC 对象、最小 InternalBehavior
和 MATLAB Bridge，后续阶段继续复用这些契约。
