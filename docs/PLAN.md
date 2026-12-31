# 目标、范围与开发计划

本文件是项目“定位、范围、能力状态和阶段路线”的唯一来源。功能清单与操作说明见
[README](../README.md)，外部工具验收记录见 [ACCEPTANCE.md](ACCEPTANCE.md)。

> **状态说明（2027-01-01）**：本文件包含后续阶段规划。除非明确标为“已完成/已通过”，
> 下文的后续阶段目标、页面、模型、导出能力和 MATLAB Bridge 扩展都是**计划项，尚未实现**。
> 当前已落地 Phase 0、Alpha 清理、Phase 1、Phase 2 最小 MATLAB/Simulink 集成闭环和基础
> InternalBehavior、Phase 3 的组合/系统映射/完整 System Description/ECU Extract 核心后端、
> ARXML 读写、CLI 与页面、Phase 4 的扩展 InternalBehavior/跨层追溯/影响分析核心，
> Phase 5 的统一 Pre-Build Validation、CLI/CI 报告、自动保存/恢复和基准命令，以及
> Phase 6 的交互式组合/系统映射/内部行为编辑器、工程差异视图、图形追溯视图和带冲突处理的
> 选择性 MATLAB 同步核心；README 只描述当前真实可用的能力；外部工具兼容矩阵、真实 MATLAB
> 选择性同步、`createCompositionAsModel`/系统级预览与更新、完整扩展 InternalBehavior 和
> `updateAUTOSARProperties` 已于真实 MATLAB R2026b 通过（ACCEPTANCE 1.1.7）。按用户
> 2027-01-01 范围约束：通信只围绕 CAN/CAN FD/FlexRay/Ethernet，算法全在 Simulink，不做
> Simulink 不支持的特殊 CompuMethod 或 LIN 等其他协议；不做大型图形化编辑器；性能优化延后；
> DaVinci 由用户后续自测。未执行的外部工具验收不得写成已通过。

- 既有通信/接口工作包继续使用 **G1–G8** 编号，保留其状态和未完成项。
- 新阶段路线使用 **Phase 0–7**，并有一个不设截止时间的 **Future** 区。
- 状态统一使用：**已完成 / 部分完成 / 进行中 / 未开始 / 待确认**。

---

## 1. 新定位

Roxy ARXML 的目标是成为 **A Vendor-Neutral AUTOSAR Classic Engineering Workbench**：
一个供应商中立的 AUTOSAR Classic 系统与软件架构设计工作台，并与 MATLAB/Simulink 协同工作，
逐步连通“整车通信设计 → 软件架构与系统映射 → 应用软件代码生成前 → 下游 BSW/RTE 配置输入”
的工程流程。

当前已经稳定可用的是**通信矩阵与接口材料主线**、独立数据字典、SWC 基础模型/端口、
Composition/Prototype/连接器、SWC-to-ECU 部署、多对多系统映射、扩展 SWC InternalBehavior
（Runnable/Event/DataAccess/ServerCallPoint/PIM/IRV/ParameterAccess/BSW Service Need）、
MATLAB/Simulink Bridge（含选择性同步、冲突处理、Composition 系统级导入/预览/更新、
完整扩展 InternalBehavior 与 `updateAUTOSARProperties` 属性更新）、合并软件与通信的完整
System Description / 目标 ECU System Extract 导出、跨层追溯/系统影响分析、交互式组合/映射/
行为编辑器、语义差异视图、文字节点连线式图形追溯、统一 Pre-Build Validation、自动保存/恢复
和基准计时。范围聚焦 CAN/CAN FD/FlexRay/Ethernet 与 Simulink 可消费的 AUTOSAR SWC 设计；
不规划其他通信协议、大型拖拽图形编辑器或 Simulink 不支持的特殊 CompuMethod 变体。

### 1.1 职责与工具链

```text
                 ┌─（可选协作）System Composer
                 ↓
Roxy ARXML ←→ MATLAB / Simulink
                 ↓
           Embedded Coder
                 ↓
             应用软件代码

Roxy ARXML → System Description / ECU Extract
                 ↓
        BSW / RTE Configuration Tool
                 ↓
           BSW / RTE 与 ECU 集成
```

- **Roxy ARXML**：AUTOSAR Classic 声明式系统设计、通信矩阵、数据字典、软件架构、系统映射、
  内部行为契约、工程数据管理、供应商文件差异/合并、ARXML 输出和跨工具集成。
- **MATLAB / Simulink**：算法实现、行为建模、仿真和算法级验证。
- **Embedded Coder**：应用软件代码生成工具链的一部分，不由 roxy-arxml 实现。
- **System Composer**：可选的协作工具，不再是必经的中间环节；保留导入/对比外部 SWC ARXML
  的能力作为兼容路径。
- **BSW/RTE Configuration Tool**：消费 System Description、ECU Extract、SWC 描述和下游工具
  需要的供应商中立输入，具体 ECU/BSW 配置由供应商工具完成。

**应用软件代码生成**与 **BSW/RTE 配置生成**可以是并行工作流，不应把工具链描述成必须逐级
等待的单向流水线。roxy-arxml 的系统设计、ECU Extract 和导出能力也不能以已运行 Simulink 模型
为前提。

### 1.2 核心边界

**核心范围内**：通信矩阵、独立数据字典、SWC 类型/端口/组合设计、SWC 到 ECU 部署、跨层系统
映射、SWC InternalBehavior 的 AUTOSAR 描述、完整的 System Description/ECU Extract、
供应商中立 ARXML 读写与校验、MATLAB/Simulink 官方 API 集成、工程数据管理与 Pre-Build
Validation。

**不属于核心范围**：实现 AUTOSAR OS、BSW 模块、MCAL、RTE 生成器、供应商专有 BSW/ECUC 代码
生成器、算法框图编辑与行为仿真、直接解析/修改 `.slx` 文件、编译烧写和 HIL。

**供应商中立要求**：核心模型和导出物使用 AUTOSAR 标准结构，不绑定 Vector MICROSAR、
Elektrobit、ETAS 等任一供应商。供应商适配逻辑与标准模型分离；通用 ECUC 浏览/编辑是长期
可选的元数据驱动扩展，不能阻碍系统设计和 Simulink 集成目标。

---

## 2. 架构原则

继续使用 Rust + canvat 技术栈，不做无必要的技术重写。以下原则是所有后续改动的判定依据：

1. **领域模型优先，UI 只是投影**；领域模型不依赖窗口状态。
2. 使用有类型的对象 ID 和显式关系管理引用，避免用无类型整数/字符串路径散落各处。
3. 避免同一事实在多个实体中重复维护；通信、数据字典、软件架构、映射和导出共享同一语义。
4. 每个设计对象保留稳定身份、ARXML 路径、来源文件和生成来源；手工修改与自动生成共存时
   必须可判定所有权、更新规则和冲突。
5. 保留现有工程、编辑操作、撤销/重做和诊断机制；新功能优先扩展已有机制。
6. 所有编辑器、校验器和导出器调用同一领域语义，不各自写一套推断。
7. 标准模型与供应商适配逻辑分离；遇到 AUTOSAR 标准结构优先，不随意发明私有语义。
8. MATLAB Bridge 与 AUTOSAR 核心模型解耦；没有 MATLAB 的用户仍能使用核心设计和导出功能。
9. 保持 CLI、自动化和 CI 可测试；真实工具验收未执行时不得写成“已验证”。
10. 项目格式变化必须递增 `format_version` 并更新往返测试；Alpha 阶段不保留旧格式迁移，
    非当前版本明确拒绝；导入源文件始终只读，不原地改写。
11. 不要求一次性引入完整 AUTOSAR Metamodel；按真实工程流程渐进扩展。
12. 图形化视图不是软件架构功能的前置条件；先把表格、Inspector、引用导航和校验做好。

### 2.1 当前领域模型评估与渐进扩展方案

现状基础是可复用的：

- `src/model/` 已有 `Project`、`Comm`、`IfModel`、`Rules`、诊断、`Key`/类型化 ID、基线和
  可追溯性；通信对象的引用关系集中管理，原生 UI、CLI 和测试共用同一模型。
- `src/arxml/`、`src/fibex_import.rs`、`src/dbc_import.rs` 负责输入；`src/export/`、
  `src/matrix_write/`、`src/dbc_export.rs`、`src/fibex_export.rs` 负责输出。
- `src/arxml/swc_diff.rs` 已经能只读解析外部 SWC ARXML 的组件/端口并与 ECU 端口映射对比，
  但它不保存软件架构对象，也不是 SWC 设计器。
- 当前 `IfModel` 的 `Interface`/`DataElement`/`DataType` 主要服务于“从通信矩阵生成接口材料”，
  数据类型是信号驱动的标量/枚举形态；没有独立数据字典对象、结构化类型成员模型和手工类型
  所有权规则。
- 当前 `Kind`、`ids.rs`、原生页面、属性 Inspector 和导出计划主要覆盖通信与生成接口，没有
  SWC、Port、Composition、Prototype、Connector、Runnable、Event、Mapping 等领域对象。
- 工程后缀为 `.raproj`，当前 `format_version` 为 12（Phase 1 填充 `dictionary`/`software`，
  Phase 2 填充 `behavior` 的最小 Runnable/Event/DataAccess，Phase 3 填充组合/部署与
  `mapping` 系统映射，Phase 4 填充扩展 InternalBehavior，Phase 7 的 version 12 增加 IRV
  Read/Write 访问列表）；Alpha 阶段只接受当前格式版本，
  不保留旧后缀或旧版本迁移胶水；只按源路径重读或在工程内嵌矩阵的边界已经存在，可继续作为
  扩展工程状态的载体。

推荐的渐进方案，而不是推倒重写：

1. 保留 `Comm` 和现有通信导入/写出/校验路径不动，作为稳定的通信子系统。
2. 在 `model/` 内按领域新增模块（Phase 0 已定稿边界与 ID 计划，见
   [ARCHITECTURE.md](ARCHITECTURE.md)），例如：
   - `dictionary`：Application/Implementation Data Type、DataTypeMappingSet、CompuMethod、
     DataConstr、Unit、Constant、Parameter、独立 Interface（Sender-Receiver/Client-Server）；
   - `software`：SWC Type、Port、PortInterface/ComSpec、Composition、Prototype、Connector、
     ECU Deployment；
   - `mapping`：SystemSignal ↔ DataElement ↔ Port ↔ Runnable DataAccess ↔ Simulink 对象的
     显式关系；
   - `behavior`：Runnable、Event、DataAccess、ServerCallPoint、PIM/IRV、Parameter Access、
     BSW Service Needs；
   - 外部 MATLAB Bridge 独立模块和结果 DTO，不把 MATLAB 进程/文件细节塞进领域模型。
3. 新增领域对象使用新的类型化 ID，不把 SWC/Port/Runnable 硬塞进现有 `Kind` 的通信含义；
   只有需要统一搜索/属性导航时才在 UI 投影层组合，不改变底层对象身份。
4. 数据字典若需要吸收现有信号生成类型，先建立明确的来源/所有权字段（手工、通信生成、
   导入、外部更新），再决定 `IfModel` 是逐步迁移还是作为导出视图保留；在行为对齐测试
   完成前不删除现有接口生成链路。
5. `Project` 新增领域状态时递增 `.raproj` `format_version` 并更新往返/拒绝测试；Phase 0
   的 version 7 加入独立 `domains` 容器，Phase 1 的 version 8 填充数据字典与 SWC 状态，
   Phase 2 的 version 9 填充最小 InternalBehavior，Phase 3 的 version 10 填充组合/部署
   和系统映射，Phase 4 的 version 11 填充 ServerCallPoint/PIM/IRV/ParameterAccess/BSW
   Service Need，Phase 7 的 version 12 增加 IRV Read/Write Runnable 访问列表。Alpha 阶段
   不保留旧版本迁移胶水。新的 ARXML 读取/写出先做独立往返测试，
   再接入原生页面。
6. `arxml/` 将通信矩阵读取、接口读取/写出和未来 SWC/System Description/ECU Extract 读写
   的共用路径逐步抽出；不要复制一套 XML 解析器。

---

## 3. 当前实际状态与目标差距

### 3.1 已完成并可回归的能力

截至 2026-12-31，源码与测试确认当前实现包括：

- **通信矩阵主线**：CAN、CAN FD、FlexRay、Automotive Ethernet；Network/ECU/Frame/PDU/
  I-Signal/SystemSignal/Signal Group；Container IPdu、Multiplexed I-PDU、Secured I-PDU；
  VLAN/SoAd/SOME/IP 服务实例、PDU 级网关路由；供应商 ARXML/DBC 导入、FIBEX XML 导入、
  矩阵编辑、供应商对比/字段级合并、基线、traceability、DBC/FIBEX/matrix ARXML 导出。
- **当前接口材料**：Sender-Receiver 接口、由 SOME/IP 生成的 Client-Server 接口、ADT/IDT、
  DATA-TYPE-MAP、单位/线性/文本表 CompuMethod、量程、导出预览/ECU 端口映射、interface
  drift、外部 SWC 端口只读对比。
- **软件行为与 MATLAB 集成**：Phase 2 已实现 RunnableEntity、Init/Timing/DataReceived/
  OperationInvoked Event 和基础 Data Access 的模型/ARXML 读写/校验；独立 MATLAB Bridge
  通过生成脚本 + `matlab -batch` 调用官方 API，支持环境探测、SWC ARXML → 模型创建、
  模型状态/映射读取、只读预览（Rust 侧差异 + SHA-256 令牌）、显式备份、增量更新、失败
  回滚和诊断；CLI `--matlab-*` 与原生「MATLAB 集成」报告页/探测/读取/预览/选择性应用动作
  已接入；预览变更带稳定 ID 与冲突标记，选择性应用通过合并 ARXML 保持未选项的模型值。
  Phase 7 已补齐 `--matlab-import-composition`（`createCompositionAsModel`，支持新建/复用组件
  模型）、Composition 快照/预览/更新（原型/连接器/部署）、`--matlab-update-properties`
  （`updateAUTOSARProperties`），并在 R2026b 验证完整 System Description/ECU Extract 导入、
  ParameterInterface/ParameterAccess、显式 IRV Read/Write 访问、PIM 和 ServiceDependency。
- **软件架构与系统级输出**：Phase 3 已实现 CompositionSwComponentType、ComponentPrototype
  （含嵌套组合/循环检测）、Assembly/Delegation 连接器、SWC-to-ECU 部署、多对多系统映射
  （SystemSignal ↔ DataElement ↔ Port ↔ Runnable DataAccess ↔ Simulink 元素、反向查询与
  SystemSignal 影响分析）、一致性诊断、ARXML 读写，以及合并通信矩阵与软件/字典/行为/组合/
  部署/映射的完整 System Description 和目标 ECU System Extract（带范围说明和无关 ECU 裁剪，
  保留现有通信子集 ECU Extract/matrix ARXML 路径）；提供 CLI `--export-system`/
  `--export-ecu-system`/`--signal-impact` 和原生「SWC 组合」「系统映射 / 部署」页面；Phase 6
  已补齐 Composition/原型/连接器/部署/SystemMapping 交互式新建/编辑/删除与撤销/重做。
- **扩展行为、追溯与影响分析**：Phase 4 已实现 ServerCallPoint（同步/异步调用）、
  ParameterAccess、PerInstanceMemory、Explicit/Implicit InterRunnableVariable、SWC
  Service Dependency/BSW Service Need 的模型、校验、ARXML 读写与往返测试；新增
  `model/system_trace.rs` 跨层正向/反向追溯（Network/Frame/PDU/SystemSignal/接口元素/端口/
  实例/Runnable DataAccess/Simulink/ECU，含未映射 SystemSignal 报告）、扩展 SignalImpact
  （含 Runnable/DataAccess/Simulink 元素）、CLI `--system-trace` 和原生「SWC 内部行为」
  「跨层追溯」页面；Phase 6 补齐 Runnable/Event/DataAccess/ServerCallPoint/ParameterAccess/
  PIM/IRV/BSW Service Need 交互式编辑器、「图形追溯」节点连线视图，以及语义「差异视图」/
  `--diff` CLI（通信/字典/软件/部署/映射/行为 Added/Changed/Removed）。
- **Pre-Build Validation、自动保存与 CLI/CI**：Phase 5 已实现统一 `model/pre_build.rs`，
  汇总通信/生成/字典/软件/部署/行为/映射/接口与系统导出检查，提供
  Error/Warning/NeedsReview/Info 分级、对象定位、建议动作及文本/JSON/CSV 报告；
  `--prebuild` 稳定退出码、`--system-trace`、`--benchmark`、`--autosave-recover`；
  `.raproj.autosave` 原子自动保存、原生窗口每 30 秒草稿、打开时自动恢复并在保存时清除；
  原生「Pre-Build 校验」页面和导出 JSON 动作。
- **工程与质量**：`.raproj` 保存/打开（仅当前格式版本 v12）、原生 canvat 35 个页面和编辑器、
  命令面板、XSD/语义测试期校验、合成样例；当前 `cargo test --all-targets` 为
  **395 passed / 0 failed**。
- **外部验收已有记录**：MATLAB R2025b/R2026b 的接口/矩阵导入实验、MATLAB R2026b Update 3
  + AUTOSAR Blockset 26.2 的最小 SWC/Simulink 集成闭环（含手工算法保留、预览、备份、增量
  更新和失败诊断，见 ACCEPTANCE 1.1.2）、合成 System Description/ECU Extract 的 3 个
  Schema XSD 与严格语义/引用往返测试、Vector CANoe 12 的 ARXML/FIBEX 验收；真实
  MATLAB/DaVinci 对完整 System Extract 的验收和后续阶段能力仍是待验收/未实现，详见第 8 节。

### 3.2 与新目标的主要差距

| 能力 | 当前实现 | 差距 / 规划方向 |
|---|---|---|
| 通信矩阵 | **已完成**（G1），并持续补 G5/G8 缺口 | E2E/NM/PNC、SOME/IP SD 写回、gateway/PduR、FlexRay controller 参数、完整 ECU Extract 仍需推进 |
| 数据字典 | Phase 1 已完成独立 ADT/IDT、固定数组/record/枚举/固定点、单位、CompuMethod、DataConstr、Constant、Parameter、MappingSet 与生成类型同步（**已完成**） | 对外部工具验收与后续扩展属性按实际需求补充；通信矩阵结构化透传见 G3 |
| 接口与 SWC | Phase 1/3/6 已完成独立接口（含 ParameterInterface）、SWC 组件/端口、Composition/Prototype/Connector、嵌套循环检测、部署及交互式组合编辑器（**核心已完成**） | 不做大型拖拽图形化架构编辑器；外部下游工具按需验收 |
| MATLAB/Simulink | Phase 2/6/7 已完成 SWC 最小闭环、选择性同步、`createCompositionAsModel` 系统级导入与预览/更新、`updateAUTOSARProperties` 属性更新，完整扩展 InternalBehavior 与 ECU Extract 在 R2026b 验证（**已完成，R2026b Update 3 + Blockset/System Composer 26.2**） | 其他 MATLAB 版本未验收；DaVinci/Vector/下游 BSW 由用户后续自测；不直接改 `.slx` |
| 系统映射 | Phase 3/4/6 完成显式多对多 SystemMapping、反向查询、扇出/多实例、校验、跨层追溯、SignalImpact、交互式映射编辑器、差异视图和图形追溯（**核心已完成**） | 供应商矩阵变更影响差异 UI 的更深联动与更大规模性能基准仍可增强 |
| 内部行为 | Phase 2/4/6/7 完成最小与扩展 InternalBehavior 的模型/ARXML/校验（含 ParameterInterface/ParameterAccess 和 IRV Read/Write 访问）、交互式行为编辑器、图形追溯、选择性 MATLAB 同步与真实 R2026b 模型验证（**核心已完成**） | OS Task 映射（不属于通用 SWC 描述）不做；其他 MATLAB 版本未验收 |
| System Description / ECU Extract | Phase 3 已完成完整 System Description 和目标 ECU System Extract（依赖闭包、无关对象裁剪、范围诊断、3 个 Schema XSD/严格语义往返），保留通信子集 ECU Extract；Phase 7 已在真实 MATLAB R2026b 通过完整导入/ECU Extract/Composition 创建（**已完成（R2026b 验收）**） | DaVinci/Vector/下游 BSW 由用户后续自测；外部兼容矩阵不在当前自动验收范围 |
| Pre-Build Validation | Phase 5/6 完成统一领域/导出诊断、`--prebuild` 文本/JSON/CSV 与退出码、原生页面/JSON 导出和预览选择（**核心已完成**） | 与真实下游工具兼容矩阵、NeedsReview 自定义规则和更细的图形化问题导航仍可增强 |
| 工程化 | `.raproj` v12（字典/SWC/行为/映射域状态）、原生 GUI 35 页、差异/图形/Pre-Build/选择性 MATLAB CLI、autosave 与 benchmark；G7 仍部分完成 | 双视口/明暗回归、未来领域格式迁移、更大规模性能基准 |

**结论**：现有 `Comm`、`Rules`、诊断、基线、可追溯性、ARXML 读写和 canvat UI 构成了良好
底座；主要缺口不是通信矩阵，而是**可独立设计的软件领域模型、其 ARXML 往返和跨工具桥接**。
新计划不应把通信矩阵改写成另一套模型，也不应把“System Composer 不做/本工具不做 SWC”的
旧规则继续作为架构限制。

---

## 4. 阶段路线

每个阶段都有明确目标、前置依赖、任务、非目标和验收条件。阶段可以并行推进部分工作，
但依赖关系不能假装不存在。

### Phase 0：现状审查与架构准备

**状态：已完成（2026-12-29）**。交付与决策记录见 [ARCHITECTURE.md](ARCHITECTURE.md)。

**目标**：在不破坏现有通信/接口主线的条件下，确定新领域模型的边界、所有权规则、工程格式
迁移方案和 MATLAB Bridge 契约。

**前置依赖**：无；先保持当前 G1/G2 回归基线和 362 个测试稳定。

**任务与交付**：
- [x] 完成现有领域模型、`.raproj` v7、ARXML 读写/导出、原生页面和测试的字段级审计，
  记录在 [ARCHITECTURE.md](ARCHITECTURE.md) 第 1 节。
- [x] 明确新对象的所有权/来源/稳定身份规则：手工对象 vs 通信生成对象 vs 外部导入对象；
  重新生成、导入更新和删除引用时的保护和冲突处理；落地 `model/ownership.rs` 纯决策表和
  契约测试。
- [x] 定稿最小跨模块接口：数据字典、SWC/Composition、系统映射、InternalBehavior 的模块边界
  和类型化 ID 计划；`model/domains.rs` 与四个领域占位模块、统一搜索/Inspector 投影方式见
  [ARCHITECTURE.md](ARCHITECTURE.md) 第 3 节。
- [x] 工程后缀使用 `.raproj`，打开/拖放/命名只接受当前后缀；Phase 0 落地 version 7 的
  严格字段与 `domains` 容器，Phase 1 将当前格式递增到 version 8 并填充数据字典/SWC 状态；
  当前格式往返测试和非当前版本拒绝测试保持通过。按 Alpha 宣言移除旧后缀、旧格式迁移及
  遗留 HTTP 夹具。
- [x] 定义 MATLAB Bridge 的进程边界、JSON 结果/诊断协议 v1、MATLAB 版本/许可证检测和失败
  语义；明确不解析/直接写 `.slx`；落地 `bridge/protocol.rs` 契约测试。
- [x] 梳理需要保留的旧待办（见第 5 节）并映射到新阶段。

**非目标**：不实现大规模新编辑器；不重写现有 `Comm`/导出；不引入 MATLAB 运行时依赖；
不一次性导入完整 AUTOSAR Metamodel。

**验收**：当前全部测试和外部验收夹具保持通过；架构决策文档/接口草案已新增（本仓库
`docs/ARCHITECTURE.md`）；对象所有权和当前工程格式校验已有可执行契约测试（最终回归 362
passed / 0 failed）。

### Phase 1：独立数据字典与 SWC 基础模型

**状态：已完成（2026-12-29）**。已落地 `model/dictionary.rs`、`model/software.rs`、
`domain_export.rs`、`arxml/domains.rs`、工程格式 v8、原生字典/SWC 页面与编辑器；
独立字典对象含 ADT/IDT、Primitive/Enumeration/Fixed-point/固定数组/Record、独立
Sender-Receiver/Client-Server 接口、单位、CompuMethod、DataConstr、Constant、
Parameter、DataTypeMappingSet；SWC 含 Application/SensorActuator/Service 组件与
P/PR/R 端口和基础 ComSpec。通信生成的字典类型通过所有权/更新决策表同步，冲突只报告
不覆盖手工/本地修改。数据字典/SWC ARXML 已通过 3 个目标 Schema 的 XSD 和严格语义加载
测试；外部 MATLAB/Vector/DaVinci 对 domain writer 的实际验收仍待执行。

**目标**：让数据类型、接口和 SWC 类型/端口成为可独立设计、编辑、校验和 ARXML 读写的一等
领域对象，不再只从通信矩阵派生。

**前置依赖**：Phase 0 的模块边界、ID/所有权规则和工程格式版本策略。

**任务**：
- 独立数据字典：Application Data Type、Implementation Data Type、DataTypeMappingSet、
  Primitive、Enumeration、Fixed-point、固定长度 Array、Record、CompuMethod、DataConstr、
  Unit、ConstantSpecification、Parameter。
- 独立接口：SenderReceiverInterface、ClientServerInterface（含当前 SOME/IP 之外的通用
  operation/参数/返回、field 表达边界），并与数据字典、通信矩阵生成结果建立明确关系。
- 手工对象与通信生成对象共存：保留用户手工编辑，重新生成只更新具有生成所有权的对象；
  冲突给出诊断和差异预览，不静默覆盖。
- SWC 基础：ApplicationSwComponentType、SensorActuatorSwComponentType、
  ServiceSwComponentType、P- Port/R-Port/PR-Port、Port Interface、ComSpec 的基础模型。
- 对应 ARXML 读取/写出、Schema/语义测试、合成样例和原生表格/属性 Inspector；保留现有
  通信接口导出和 MATLAB 接口夹具兼容路径。
- 数据字典/软件对象的删除、重命名、引用清理、undo/redo、工程保存/重开和当前格式版本校验测试。

**非目标**：不做 Composition/Connector/Deployment（Phase 3）；不做算法实现或内部行为；
不做通用 ECUC/BSW 配置；暂不承诺所有 SWC 类型和可选 AUTOSAR 属性一次覆盖。

**验收**：
- 手工创建/编辑/保存/重开 ADT、IDT、固定数组、record、枚举、单位和接口不丢失。
- 通信矩阵生成的类型和手工类型可共存，重新生成不会覆盖手工类型。
- 输出 ARXML 通过目标 Schema/XSD 和本仓库语义测试；真实 MATLAB/供应商工具验收按目标
  环境记录，未执行项明确标记。
- 现有通信矩阵、DBC/FIBEX、接口导出和 362+ 回归测试不退化。

### Phase 2：最小 MATLAB/Simulink 集成闭环

**状态：最小闭环已完成（2026-12-31）**。已落地 `model/behavior.rs`、SWC InternalBehavior
ARXML 读写/校验、`bridge/{protocol,runner,sync}.rs` + `bridge/roxy_bridge.m`、CLI
`--matlab-*`、原生「MATLAB 集成」只读报告页/探测/读取动作和 `.raproj` v9；真实 MATLAB
R2026b Update 3 + AUTOSAR Blockset 26.2 验收见 [ACCEPTANCE.md](ACCEPTANCE.md) 1.1.2。
后续 Phase 6/7 已完成并真实验收：选择性同步与冲突处理、`createCompositionAsModel` 系统级
导入/预览/更新、`updateAUTOSARProperties` 属性更新（见 ACCEPTANCE 1.1.2/1.1.6/1.1.7）；
其他 MATLAB 版本未验收。

**目标**：以一个典型 Application SWC 打通“roxy 设计 → SWC ARXML → Simulink 模型 → 读取
模型状态/诊断 → 对比或增量更新”的最小闭环，尽早用真实 MATLAB 环境验证。

**前置依赖**：Phase 1 的 SWC Type/Port/PortInterface/ComSpec、基础 Runnable/Event 描述
和 SWC ARXML 导出。

**任务**：
- 定义最小 Runnable 模型：RunnableEntity、TimingEvent、InitEvent、DataReceivedEvent、
  OperationInvokedEvent、基础 Data Access；算法实现仍留在 Simulink。
- 从 roxy 设计导出可被 AUTOSAR Blockset 消费的 SWC ARXML；有选择地支持 Port 方向和
  Interface 映射。
- 独立 MATLAB Bridge：通过生成的 `.m` 脚本和 `matlab -batch` 调用官方 API，优先研究并使用：
  `arxml.importer`、`createComponentAsModel`、`createCompositionAsModel`、`updateModel`、
  `updateAUTOSARProperties`、`autosar.api.getAUTOSARProperties`、
  `autosar.api.getSimulinkMapping`、`autosar.api.validateModel`。
- 关联已有 `.slx` 模型；从模型读取 AUTOSAR 属性和映射；比较设计差异；更新前备份、生成
  更新预览和冲突/人工修改诊断；保护已有算法实现，不把“重新生成模型”当作唯一更新方式。
- MATLAB 版本/许可证/Blockset 缺失时给出明确诊断；没有 MATLAB 时核心 ARXML 设计和导出
  仍可用。
- 原生 Integration 页面可先用最小只读报告/动作实现；先保证 CLI 和 JSON 结果可自动化。

**非目标**：不在 roxy-arxml 内实现 Simulink 框图编辑、仿真或 Embedded Coder 代码生成；
不直接解析/修改 `.slx`；不强制所有用户安装 MATLAB；不把 MATLAB 作为通信矩阵/System
Description/ECU Extract 的前置条件。

**验收**：
- 在真实 MATLAB（记录具体版本、AUTOSAR Blockset 和许可证）上完成：
  导入矩阵 → 数据字典/接口 → SWC 类型与端口 → 导出 SWC ARXML → 创建/关联 Simulink 模型
  → 手工修改算法 → 读取属性/映射 → 校验/比较 → 增量更新且保留算法实现。
- 对 MATLAB 失败、权限、版本不兼容、模型冲突和更新备份有可检查诊断。
- 无 MATLAB 环境的核心测试全部通过；Bridge 的真实依赖与未验收能力在文档中明示。

### Phase 3：组合架构、系统映射与完整 System Description / ECU Extract

**状态：核心后端/ARXML/CLI/只读页面已完成（2026-12-31）**。已落地 `model/software.rs` 的
Composition/Prototype/连接器/Deployment、`model/mapping.rs` 的多对多系统映射/校验/影响分析、
`domain_export.rs`/`arxml/domains.rs` 的组合与 `SYSTEM` 读写、`system_export.rs` 的完整
System Description 与目标 ECU Extract、CLI `--export-system`/`--export-ecu-system`/
`--signal-impact`、原生「SWC 组合」「系统映射 / 部署」只读页面和 `.raproj` v10；合成系统
与 ECU Extract 已通过 R21-11/R23-11/R4.3.1 XSD、严格语义/引用检查及导出→导入往返测试。
后续 Phase 6/7 已补交互式 Composition/映射编辑器和真实 MATLAB `createCompositionAsModel`/
系统级同步（ACCEPTANCE 1.1.7）；大型图形化架构/部署图不做，DaVinci/下游 BSW 由用户后续自测。

**目标**：建立跨层的系统级关系和 ECU 部署，使通信矩阵、软件架构和下游 ECU Extract 不再
孤立；这是本工具区别于通信矩阵编辑器的核心竞争方向。

**前置依赖**：Phase 1 的 SWC/Dictionary/Interface 模型；Phase 2 的 SWC 描述和 MATLAB
模型状态；稳定的通信矩阵和接口语义。

**任务**：
- CompositionSwComponentType、ComponentPrototype、AssemblySwConnector、
  DelegationSwConnector、多实例与组合层级。
- SWC 实例/原型到 ECU 的部署关系；ECU 内部通信与跨 ECU 通信的区分。
- SystemSignal ↔ DataElement ↔ Port/ComSpec ↔ Runnable DataAccess 的标准映射关系；
  支持扇出、多实例、组合层级和必要的多对多关系，建立双向引用查询。
- 通信需求与实际软件端口的一致性检查：未绑定信号、未连接端口、重复/冲突部署、方向不匹配、
  接口/类型不兼容、组合连接未解析等。
- 完整 System Description/ECU Extract 输出：目标 ECU 相关对象及依赖闭包、SWC/组合/部署/
  映射/服务需求；不夹带无关 ECU 对象；对无法表达内容明确诊断。
- 保留当前通信子集 ECU Extract/matrix ARXML 输出作为可兼容的基础路径，新增完整系统级输出
  的独立入口/版本和测试。
- 原生页面/Inspector/引用导航/差异视图；图形化关系视图可以在同一领域模型稳定后追加，
  不作为表格和导出的前置条件。

**非目标**：不做 OS Task 调度/优先级/资源分配，不做 BSW/RTE 配置或供应商 ECUC 生成；
不要求所有图形化编辑器一次完成；不将 System Composer 作为唯一组件来源。

**验收**：
- 多实例 Composition、映射扇出/多对多、部署和连接器查询/删除/重命名测试。
- 未绑定信号/端口、断开连接、部署冲突和类型不兼容均进入统一诊断并可定位对象。
- 完整 ECU Extract 通过目标 Schema/语义验证，引用可解析、依赖完整、无关 ECU 对象被裁掉；
  真实 MATLAB/下游 BSW 工具验收按目标环境记录。
- 通信矩阵变更能识别受影响的类型、接口、组件、端口、ECU 和映射对象。

### Phase 4：InternalBehavior、Simulink 增量同步与影响分析

**状态：核心领域/ARXML/追溯/影响分析/只读页面已完成（2026-12-31）**。已落地
`model/behavior.rs` 的 ServerCallPoint、ParameterAccess、PerInstanceMemory、
Explicit/Implicit InterRunnableVariable、SWC Service Dependency/BSW Service Need，
`domain_export.rs`/`arxml/domains.rs` 的对应读写与校验，`model/system_trace.rs` 的跨层
追溯/反向查询，扩展 `SignalImpact`、CLI `--system-trace` 和原生「SWC 内部行为」「跨层追溯」
只读页面，以及 `.raproj` v12；生成 ARXML 通过 3 个 Schema XSD、严格语义和导出→导入往返
测试。后续 Phase 6/7 已补交互式行为编辑器、文本图形追溯、差异视图、选择性 MATLAB 同步
以及扩展 InternalBehavior 在真实 R2026b 的导入/验证（ACCEPTANCE 1.1.6/1.1.7）；其他 MATLAB
版本和下游工具未验收。

**目标**：完善 AUTOSAR SWC 内部行为契约，并让 MATLAB/Simulink 同步和跨领域变更影响分析
成为可持续发展能力。

**前置依赖**：Phase 1 的数据字典/SWC/接口；Phase 2 的 MATLAB Bridge；Phase 3 的组合、
部署与系统映射。

**任务**：
- 扩展 RunnableEntity、TimingEvent、InitEvent、DataReceivedEvent、OperationInvokedEvent、
  Data Access、ServerCallPoint、PerInstanceMemory、InterRunnableVariable、Parameter Access、
  BSW Service Needs 的模型、ARXML 读写和编辑器。
- 区分 Runnable 的触发/周期需求与具体 OS Task 的调度、优先级、资源和底层配置；后者保持
  在供应商 BSW/RTE/OS 工具范围，不在通用 SWC 编辑器中臆造。
- MATLAB Bridge 增量同步：对象/属性/端口/Runnable 变化差异、更新预览、备份、选择性应用、
  冲突诊断和人工修改保护；继续不直接编辑 `.slx`。
- 跨层追溯图/查询：Network→Frame→PDU→I-Signal→SystemSignal→DataElement→Interface→
  SWC Instance/Port→Runnable Data Access→Simulink Model Element；提供文本/表格查询作为
  图形视图的前置。
- 跨领域影响分析：供应商通信矩阵更新对数据类型、接口、组件、端口、ECU 部署和 Simulink
  模型的影响；结合现有供应商 diff/merge、基线、traceability 机制。
- 继续并行收口通信侧旧待办：固定数组/record 透传（G3）、E2E/NM/PNC、SOME/IP SD 写回、
  gateway/PduR、SecOC/E2E/NM 标准表达、FlexRay controller 参数等，避免新领域与通信侧脱节。

**非目标**：不实现算法框图或行为仿真；不实现 OS/BSW/MCAL/RTE 配置；不要求无序的大规模
全量模型重生成；不把图形编辑器作为唯一操作路径。

**验收**：
- Runnable/Event/DataAccess 等内部行为 ARXML 往返、引用、删除/重命名和 Schema/语义测试。
- 真实 MATLAB 环境至少验证一次增量更新/冲突诊断/人工修改保护；未安装 MATLAB 时只读
  设计和导出继续可用。
- 跨层查询可从通信信号追到 SWC/映射/Simulink 对象并反向返回；供应商变更影响报告可复查。
- 现有通信矩阵/DBC/FIBEX/接口导出及回归测试保持稳定。

### Phase 5：Pre-Build Validation、工程交付与 CI

**状态：核心已完成（2026-12-31）**。已落地 `model/pre_build.rs` 统一 Pre-Build Validation
及文本/JSON/CSV 报告、`--prebuild` 稳定退出码、`--benchmark`/`--system-trace`/
`--autosave-recover` CLI、`.raproj.autosave` 原子自动保存/打开恢复、原生窗口 30 秒草稿与
「Pre-Build 校验」页面/导出 JSON 动作；故意错误夹具覆盖字典/软件/部署/行为/映射定位与
建议动作。MATLAB R2026b 兼容路径已通过（ACCEPTANCE 1.1.7）；DaVinci/Vector/下游 BSW 由
用户后续自测，双视口/明暗回归与大规模性能基准延后；Pre-Build 通过不保证最终代码生成/编译
成功。

**目标**：把分散在各编辑器和导出器的检查统一为下游交付前的工程校验，并补齐工程化交付。

**前置依赖**：Phase 1–4 的领域对象和 MATLAB/系统映射能力；现有诊断/报告/Baseline 机制。

**任务**：
- 统一 Pre-Build Validation：ARXML Schema、AUTOSAR 语义、跨文件引用、数据类型兼容性、
  Port/Connector、ECU 部署、SystemSignal Mapping、Runnable/Event、Simulink 与 AUTOSAR
  设计一致性、下游导出兼容性。
- 统一分级和定位：Error / Warning / Info / Needs Review，明确区分“阻断导出”“需要复核”
  和“仅信息”；诊断指向领域对象/ARXML 路径/源文件，复用问题面板、报告和基线。
- CLI/CI 入口覆盖导入、生成、校验、导出、完整 ECU Extract、SWC/System Description 和
  Bridge 结果；稳定的退出码和机器可读报告（JSON/CSV）。
- 补齐 G7 工程化：自动保存/恢复、性能基准、双视口/明暗回归、示例工程与完整工作流文档。
- 外部验收：真实 MATLAB/Simulink、Vector 工具、DaVinci/下游 BSW 工具分别记录版本、步骤、
  结果和未通过原因；未执行项目不得标为“已验证”。
- 明确 Pre-Build Validation 通过不等于保证最终代码生成/编译成功。

**非目标**：不实现完整 CANoe/AUTOSAR IDE、通用需求管理/报告平台、供应商代码生成器；
不为通过校验而自动补齐无法从设计推导的数据。

**验收**：
- 校验规则覆盖每个领域对象和跨领域引用，故意构造的错误夹具都能定位并给出建议动作。
- 现有 XSD/语义测试、工程格式版本/往返测试、CLI 退出码/报告测试、样例工程回归全部通过。
- 目标工具链的实际验收有记录；未验收的兼容性只在计划中标为待验收。

### Phase 6：交互式领域编辑器、差异/图形视图与选择性 MATLAB 同步

**状态：核心已完成（2026-12-31）**。已落地 Composition/Prototype/Connector/Deployment/
SystemMapping 与 Runnable/Event/DataAccess/ServerCallPoint/ParameterAccess/PIM/IRV/BSW
Service Need 的原生交互式表单和撤销/重做；新增 `model/diff.rs`、原生「差异视图」页和
`--diff` CLI；新增 `native/graph.rs`、原生「图形追溯」页（节点—连线图、追溯行切换与信号
跳转）；MATLAB Bridge 新增稳定变更 ID、`conflict` 标记、`selective_arxml` 合并生成、
`--select`/`--keep-model`、原生「预览更新…」「选择性应用…」动作及合并 ARXML 协议字段。
真实 MATLAB R2026b 选择性同步（ACCEPTANCE 1.1.6）、`createCompositionAsModel` 系统级导入与
预览/更新、扩展 InternalBehavior 和 `updateAUTOSARProperties` 属性更新（ACCEPTANCE 1.1.7）
均已通过。按用户约束，不做大型图形化架构/部署编辑器或 LIN 等其他协议，性能优化延后，
DaVinci/Vector/下游工具验收由用户后续自测；其他 MATLAB 版本未验收。Pre-Build/同步通过都
不代表下游代码生成或编译成功。

**目标**：把领域模型已有能力变成可交互、可复查、可选择性同步的工程操作面，同时保持表格/
Inspector 与图形/差异视图共享同一领域语义。

**非目标**：不实现完整图形化绘图器/Simulink 框图编辑、不直接修改 `.slx`、不引入 MATLAB
运行时依赖。

**验收**：
- 组合、映射和内部行为对象的原生表单可新建/编辑/删除并进入撤销/重做；未修改表单可往返。
- 两个工程的语义差异在原生页面和 `--diff` CLI 中给出 Added/Changed/Removed 及字段变化。
- 图形追溯视图从选中追溯行投影完整链路并标注未映射 SystemSignal。
- MATLAB 预览变更带稳定 ID/冲突标记；选择性生成 ARXML 在未选变更处保持模型值、选中处应用
  设计值；真实 MATLAB R2026b 选择性应用、Composition 系统级同步、扩展 InternalBehavior
  和属性更新已复验并记录在 ACCEPTANCE 1.1.6–1.1.7。

### Phase 7：MATLAB 系统级集成、扩展行为与属性更新

**状态：核心已完成（2027-01-01，R2026b Update 3 实机验收通过）**。已落地
`--matlab-import-composition` / `createCompositionAsModel`（空目录与复用已有组件模型）、
Composition 快照与预览/更新（原型/连接器/部署）、`--matlab-update-properties` /
`updateAUTOSARProperties`、ParameterInterface/ParameterAccess、显式 IRV Read/Write 访问、
System/ECU Extract 真实导入及扩展行为验证；详见 ACCEPTANCE 1.1.7。其他 MATLAB 版本、外部
下游工具兼容矩阵未验收；DaVinci 由用户后续自测；不做大型图形化编辑器。

### 非目标与延后项（2027-01-01 用户范围确认）

- **通信协议**：只做 CAN / CAN FD / FlexRay / Ethernet；LIN/LDF、J1939 及其他协议不做。
- **图形界面**：保持 canvat 字符/表格/表单/文字节点连线风格；不做大型拖拽/缩放图形架构、
  部署或数据流编辑器，也不以图形编辑器替代表格/Inspector。
- **Simulink 边界**：算法全部在 Simulink；不做 Simulink 无法消费的特殊 CompuMethod 变体、
  不实现 OS Task 调度、BSW/RTE/MCAL 生成器或供应商 ECUC 配置生成；如后续某个 AUTOSAR
  字段 Simulink 无法导入/映射，则不加入导出面，只保留为不导出诊断。
- **性能**：当前性能满足使用，不设自动性能优化任务；大规模基准和优化延后，仅保留
  `--benchmark` 供用户按需测量。
- **外部验收**：DaVinci 当前不安装，由用户以后自行验收；Vector/下游 BSW 兼容矩阵不在当前
  自动交付范围。跨 MATLAB 版本兼容未验收，当前以 R2026b Update 3 + Blockset/System Composer
  26.2 为验证环境。
- **Future 可选**：元数据驱动通用 ECUC 编辑器、DEXT 等其他审计/文档工件、其他供应商适配器
  仅在用户明确需要时再评估。

---

## 5. 保留的原有工作项与排序

以下工作项仍然有效，不在新定位中删除；阶段归属见括号。

| 原工作项 | 状态 | 保留内容 / 新位置 |
|---|---|---|
| G3 结构化类型透传 | 部分完成 | 导入已识别并报告 `RXA-1162`/`RXA-2217`，R2026b 夹具确认固定数组/record 形状；Phase 1 数据字典实现透传/导出，Phase 4 并行收口 MATLAB 兼容回归；可变长数组仍搁置 |
| G4 DaVinci 交付验收 | 延后（用户自测） | 当前不安装 DaVinci；用户以后按 [ACCEPTANCE.md](ACCEPTANCE.md) 在目标环境自行验收 |
| G5 E2E/NM/PNC、SOME/IP SD、gateway/PduR/SecOC 标准表达 | 部分完成 | 通信侧持续补齐，不等待新领域模型；Phase 4/5 纳入下游兼容验收；实际元素按 DaVinci 需求确认 |
| G6 供应商三方合并/大矩阵性能 | 部分完成 | 保留字段级合并；Phase 4/5 做三方合并、基准和影响分析 |
| G7 工程化 | 部分完成 | `.raproj` v12（仅当前格式版本）、原生 GUI 35 页、MATLAB/导出/系统/追溯/差异/Pre-Build/选择性同步 CLI、autosave 恢复和 benchmark 已存在；剩余双视口/明暗回归和更大规模性能基准 |
| G8 FlexRay/FIBEX 收尾 | 部分完成 | FIBEX XML 导入和导出、调度校验已存在；FlexRay controller 参数展开见 5.1 保留；LIN/LDF 不做；TSN/gPTP/VLAN QoS 按需搁置 |
| 旧“System Composer 负责 SWC、不做 SWC”限制 | **已失效** | 新定位中 SWC/数据字典/组合/部署是核心方向；当前版本已支持基础 SWC 组件/端口设计、数据字典和 ARXML 导出，并保留外部 SWC ARXML 只读对比；Composition/完整系统架构仍在 Phase 3 |

### 5.1 仍保留的通信/外部待办

- FlexRay controller 参数展开（当前 ARXML/FIBEX 时序仍用簇级默认值）。
- E2E Profile/E2E 保护、NM-PNC 声明、gateway/PduR、SOME/IP SD 部署写回、SecOC/E2E/NM 的
  标准表达和 schema/版本校验。
- 供应商三方合并；自动保存/恢复、完整 CLI/CI、选择性 MATLAB 同步和系统级 MATLAB 集成已完成。
- 性能基准/大矩阵优化延后（用户当前确认性能足够）；双视口/明暗回归延后。
- LIN/LDF 不做；TSN/gPTP、交换机拓扑、VLAN QoS、可变长数组、序列化/联合类型按实际需要
  继续搁置，不为少见特性提前扩张模型。
- DaVinci 由用户以后自测；Vector/下游工具兼容验收不由当前自动交付阻塞。

---

## 6. 近期核心范围与长期可选

### 近期核心（建议顺序）

1. **Phase 0（已完成）**：所有权/稳定身份/当前工程格式契约/MATLAB Bridge 契约已落地；
   见 [ARCHITECTURE.md](ARCHITECTURE.md)。
2. **Phase 1（已完成）**：独立数据字典 + SWC 基础模型 + ARXML 读写 + 原生页面/编辑器已
   落地；同步推进 G3 固定数组/record 透传和 G5 通信必需补口。
3. **Phase 2（最小闭环已完成）**：典型 Application SWC 的真实 MATLAB/Simulink 最小闭环已
   在 R2026b 上验证；后续组合/选择性同步转入 Phase 3/4。
4. **Phase 3（核心已完成）**：Composition、部署、系统映射和完整 System Description/
   ECU Extract 的核心领域/ARXML/CLI/只读页面已落地；交互编辑/差异视图/图形视图和真实下游
   工具验收待完成。
5. **Phase 4（核心已完成）**：扩展 InternalBehavior、跨层追溯和影响分析核心已落地；交互式
   行为编辑、选择性 MATLAB 同步/冲突合并与真实 MATLAB 回归待完成。
6. **Phase 5（核心已完成）**：统一 Pre-Build Validation、CLI/CI、autosave/benchmark 核心已
   落地；真实下游验收、双视口/明暗回归与更大规模性能基准待完成。
7. **Phase 6（核心已完成）**：交互式组合/映射/行为编辑器、差异视图、图形追溯和选择性
   MATLAB 同步/冲突处理核心已落地；真实 MATLAB 选择性同步复验、外部工具验收和更复杂图形
   架构编辑器待完成。

### 长期可选

- 元数据驱动通用 ECUC 编辑器。
- DEXT、其他 AUTOSAR 工程工件。
- 复杂图形编辑/追溯图（表格/Inspector/引用导航先行）。
- 其他供应商工具适配器、行业扩展；与 Roxy 生态其他工具深度协同。

---

## 7. 当前状态、验收与风险

### 7.1 当前版本状态

- **版本**：`v0.4.0`；当前计划基线日期 2027-01-01。
- **验证**：`cargo test --all-targets` **395 passed / 0 failed**。
- **当前定位**：通信矩阵/接口材料（CAN/CAN FD/FlexRay/Ethernet）、独立数据字典、SWC 组件/
  端口/ComSpec、Composition/Prototype/连接器/Deployment、多对多系统映射、扩展 InternalBehavior
  （Runnable/Event/DataAccess/ServerCallPoint/PIM/IRV 及 Read/Write 访问/ParameterInterface 与
  ParameterAccess/BSW Service Need）、完整 System Description/目标 ECU System Extract、跨层
  追溯/影响分析、交互式组合/映射/行为编辑器、语义差异视图、文字节点连线式图形追溯、MATLAB
  Bridge（最小闭环、选择性同步与冲突、系统级 Composition 导入/预览/更新、
  `updateAUTOSARProperties`）和 35 个原生页面、统一 Pre-Build Validation、自动保存/恢复和
  benchmark CLI 已实现；真实 MATLAB R2026b 已验收系统级/选择性/扩展行为路径。
- **已有外部验收**：MATLAB R2025b/R2026b 的接口/矩阵导入、R2026b Update 3 的 SWC 最小闭环、
  选择性同步、完整 System Description/ECU Extract 导入、`createCompositionAsModel` 系统级
  预览/更新、扩展 InternalBehavior 和 `updateAUTOSARProperties`（见 ACCEPTANCE 1.1.2/
  1.1.6/1.1.7）；仓库级 3 Schema XSD/严格语义；Vector CANoe 12 的 ARXML/FIBEX 导入。
- **未验收/范围外**：DaVinci（用户后续自测）、Vector/下游 BSW 兼容矩阵、其他 MATLAB 版本。
  按用户范围约束不做 LIN 等其他协议、特殊 CompuMethod 变体或大型图形化拖拽编辑器；性能优化
  延后。

### 7.2 风险与主动调整

1. **MATLAB API 能力与许可证差异**：`arxml.importer`、`createComponentAsModel`/`CompositionAsModel`、
   `updateModel`、`updateAUTOSARProperties`、`autosar.api.*` 依赖 AUTOSAR Blockset 和具体
   MATLAB 版本；不同版本对 `UseValueTypes`、结构化类型、Schema 的支持不同。Bridge 必须先
   检测版本/功能/许可证并输出诊断，不能用本机 R2025b 结果推断所有环境。MATLAB 必须是可选
   外部依赖。
2. **不直接解析/修改 `.slx`**：`.slx` 是复杂模型包，直接改会破坏算法实现/Simulink 内部状态；
   Bridge 使用官方 API，模型更新必须支持差异预览、备份、取消和算法保护。
3. **所有权和重新生成冲突**：Phase 0 已定义 `Manual`/`Generated`/`Imported`/`ExternalSync`
   来源与更新决策表（见 [ARCHITECTURE.md](ARCHITECTURE.md)），Phase 1 已把规则接入数据字典
   和 SWC 对象；新对象必须逐对象保存基线/来源并产生冲突诊断，不能另写一套覆盖逻辑。
4. **系统映射不是树**：SystemSignal 可被多个 I-Signal 扇出，SWC Type 可在多个 Composition
   多实例化并部署到不同 ECU；不能用扁平的一对一字段或名称约定代替显式关系。
5. **AUTOSAR 版本/Schema 差异**：R21-11/R23-11/R4.3.1 对 SystemTemplate、SWC、ECU Extract
   元素和引用路径的支持不同；保留现有 schema 可选/诊断机制，新增输出先做 XSD + 语义/引用
   往返测试，不静默丢失不支持内容。
6. **BSW 边界与供应商中立**：OS Task 调度/优先级、BSW/RTE/ECUC 生成属于供应商工具；
   通用 ECUC 编辑器若以后实现，应采用 Module Definition 驱动，不能为单个供应商硬编码，
   也不能阻塞 Phase 1–3。
7. **并行流程**：应用软件代码生成和 BSW/RTE 配置可以并行；ECU Extract/System Description
   不依赖已完成的 MATLAB 模型，MATLAB Bridge 失败不能阻断通信矩阵/ECU Extract 交付。
8. **现有模型/UI 代码体量大**：`model/mod.rs`、`native/app.rs`、`editors.rs` 和导出器已较大；
   应优先按领域新增模块、复用诊断/表格/Inspector，不做无边界的大重构，防止回归当前稳定
   功能。现有 395 个测试与外部验收夹具必须持续通过。
9. **文档与实现差异**：README 只写当前实际能力；未来功能只在本 PLAN/阶段说明中出现。
   旧文档中“不做 SWC/不做数据字典”的永久性表述应立即删除；基础数据字典/SWC 已实现，
   Composition/系统映射/InternalBehavior 交互编辑、差异/图形追溯和选择性同步已进入核心实现；
   真实工具验收、复杂图形架构编辑器和未完成通信项必须继续标清为规划或待验收。

### 7.3 需要优先解决的问题（建议下一步）

1. Phase 0–7 核心（含 MATLAB 系统级/选择性/扩展行为/属性更新）已落地并通过 R2026b 验收；
   后续只按用户实际需要推进 CAN/FlexRay/Ethernet 通信侧与 Simulink 可消费字段，不主动扩展
   LIN、特殊 CompuMethod 或图形拖拽编辑器。
2. 保持 `domains.dictionary`/`domains.software`/`domains.behavior`/`domains.mapping` 的
   既有边界，不在旧 `IfModel` 上堆 SWC、映射或内部行为字段；外部工具验收结果按
   [ACCEPTANCE.md](ACCEPTANCE.md) 记录。
3. 用户使用中若发现某个 AUTOSAR 字段在 Simulink 中无法导入/映射，应将其从导出面移除或
   降级为 Pre-Build 诊断，不继续增加 Simulink 不支持的字段；新增字段先用 MATLAB MCP/真实
   Blockset 验证。
4. 保留通信侧必需项（G3 数组/record 透传、G5 E2E/NM/SD/PduR），按实际工具链需求决定优先级。
5. DaVinci/Vector/下游工具由用户后续按需自测；性能符合当前使用，优化延后。

---

## 8. 外部验收状态

| 目标工具 / 能力 | 状态 | 结论 |
|---|---|---|
| MATLAB（接口/矩阵导入，R2025b/R2026b） | 已有通过记录 | Interface ARXML 导入 DataInterface/ServiceInterface；matrix ARXML 无 XSD 错误/工作区更改；R2026b 固定数组/record 夹具形状已确认 |
| Vector CANoe 12（ARXML/FIBEX） | 已有通过记录 | AUTOSAR 4.3.1 matrix ARXML、FIBEX 3.1 GUI 导入/Simulated Bus 验收见 [ACCEPTANCE.md](ACCEPTANCE.md) |
| DaVinci Configurator | 延后（用户自测） | 当前不安装 DaVinci，由用户以后按 ACCEPTANCE 执行 |
| MATLAB/Simulink Bridge（SWC 最小闭环 + 选择性同步 + 系统级 Composition + 属性更新，R2026b Update 3 + Blockset/System Composer 26.2） | R2026b 已通过 | Phase 2/6/7：完整 System Description/ECU Extract 导入、`createComponentAsModel`（含 ParameterInterface/ParameterAccess、PIM、ServiceDependency、显式 IRV Read/Write 与 ServerCallPoint）通过且 validateModel 无错误；`createCompositionAsModel`（2 原型/6 连接器/2 部署/SystemMapping）与已有组件模型复用通过；Composition 预览/令牌/备份/updateModel 连接器重命名后重新预览 0 变更通过；`--matlab-update-properties` 将 SpeedInterface IsService 0→1 通过；其他 MATLAB 版本未验收 |
| 完整 System Description / ECU Extract | R2026b 已验收 | Phase 3 仓库级 3 Schema XSD/严格语义/往返通过；Phase 7 真实 MATLAB R2026b 接受完整 System 与 EngineControl ECU Extract（仅 Controller）、ECU Extract 成功创建组件模型（验证无错误）和单原型组合模型；DaVinci/Vector/下游 BSW 兼容矩阵未执行（DaVinci 由用户自测） |
| Phase 4 InternalBehavior/追溯/影响分析 | R2026b 核心验收通过 | ServerCallPoint/PIM/IRV（含 Read/Write 访问）/ParameterAccess（ParameterInterface）/BSW Service Need 的模型/ARXML/3 Schema XSD/往返通过；真实 MATLAB R2026b 导入完整 Controller 无验证错误，`--matlab-read` 快照正确返回 ParameterAccess/PIM/ServiceDependency/IrvAccess/DataAccess；交互编辑/追溯/差异图形页面通过；其他 MATLAB 版本未验收 |
| Phase 5 Pre-Build Validation/CLI/工程化 | 核心已实现 | 统一诊断分级/对象定位/建议动作、文本/JSON/CSV、稳定退出码、autosave 恢复、原生页面与 benchmark 已实现；NeedsReview/下游兼容矩阵可增强；性能优化延后；Pre-Build 通过不等于代码生成/编译成功 |
| Phase 6/7 交互式编辑/差异/图形追溯/选择性同步/系统级 MATLAB | 核心已完成（R2026b 验收） | 交互表单、`model/diff.rs`/差异页/`--diff`、`native/graph.rs`/图形追溯页、选择性合并 ARXML/`--select`/`--keep-model`、Composition 系统级导入/预览/应用、`updateAUTOSARProperties` 均已实现并通过仓库级及真实 R2026b 验收；不做大型拖拽图形编辑器；暂不扩展到其他 MATLAB 版本 |

---

## 9. 相关文档

- [README](../README.md)：当前实际功能、页面操作、构建运行、CLI 和诊断码。
- [ARCHITECTURE.md](ARCHITECTURE.md)：Phase 0/1/2 架构决策、所有权/稳定身份契约、模块边界与
  ID 计划、`.raproj` v12 版本策略和 MATLAB Bridge 实现契约。
- [ACCEPTANCE.md](ACCEPTANCE.md)：MATLAB、DaVinci 和 Vector 工具已有验收记录与后续验收步骤。
- [AUTOSAR.md](../AUTOSAR.md)：当前通信模型数据字典参考；新领域模型扩展以本计划和
  [ARCHITECTURE.md](ARCHITECTURE.md) 为准。
- [MATRIX-OUTPUT-CHANGES.md](MATRIX-OUTPUT-CHANGES.md)：矩阵 ARXML 输出变化、测试样本与
  roxy-can 验收清单。
- [MIGRATION.md](MIGRATION.md)：canvat 原生 GUI 迁移记录。
