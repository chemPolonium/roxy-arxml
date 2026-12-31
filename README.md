# Roxy ARXML

**当前实现**：AUTOSAR Classic 的整车通信矩阵、接口材料与基础软件架构工作台。以工具内矩阵为主数据，编制
和编辑 CAN、CAN FD、FlexRay 与车载以太网通信；供应商 ARXML/DBC/FIBEX XML 可导入（ARXML
可追加）；按规则生成 MATLAB System Composer 可导入的 Sender-Receiver / Client-Server
接口、数据元素和数据类型；提供独立数据字典（ADT/IDT、固定数组、Record、枚举、单位、
CompuMethod、DataConstr、常量、参数、接口与类型映射集）、SWC 基础模型（Application /
SensorActuator / Service 组件、P/ R/ PR 端口、ComSpec）、最小 SWC InternalBehavior
（RunnableEntity、Init/Timing/DataReceived/OperationInvoked Event、基础 Data Access）、
Composition 架构（原型、Assembly/Delegation 连接器）、SWC-to-ECU 部署和多对多系统映射
（SystemSignal ↔ DataElement ↔ Port ↔ Runnable DataAccess ↔ Simulink 元素），以及扩展
InternalBehavior（ServerCallPoint、PerInstanceMemory、Explicit/Implicit InterRunnableVariable
及其 Read/Write 访问、ParameterAccess 与 ParameterInterface、SWC Service Dependency/BSW
Service Need），提供可交互的组合/原型/连接器/
部署、系统映射和内部行为编辑器，跨层正向/反向追溯、文字节点连线式图形追溯视图、工程语义
差异视图与 CLI、SystemSignal 影响分析、统一 Pre-Build Validation（Error/Warning/NeedsReview/
Info 分级、对象定位与建议动作、文本/JSON/CSV 报告）、工程自动保存/恢复和基准计时 CLI；
检查问题并输出 DBC、FIBEX、matrix ARXML、接口 ARXML、数据字典/SWC ARXML，或合并软件与通信
的完整 System Description / 目标 ECU System Extract。另提供可选 MATLAB/Simulink Bridge：
通过生成的 `.m` 脚本和 `matlab -batch` 调用官方 AUTOSAR Blockset API，完成环境探测、SWC
ARXML → 模型创建、模型状态/映射读取、只读更新预览、令牌校验、备份、增量更新，以及带稳定
变更 ID 的选择性应用和冲突移交（未选/冲突项保持模型当前值）；没有 MATLAB 时核心设计/导出
仍可用。

**发展目标**：**A Vendor-Neutral AUTOSAR Classic Engineering Workbench**。在保留通信矩阵
能力的基础上，逐步支持独立数据字典、SWC/组合架构、系统映射、SWC 内部行为、完整
System Description/ECU Extract、MATLAB/Simulink 集成（通过官方 API）和 Pre-Build
Validation。目标工具链中 System Composer 是可选协作工具，不再是必经中间环节：

```text
                 ┌─（可选协作）System Composer
                 ↓
Roxy ARXML ←→ MATLAB / Simulink
                 ↓
           Embedded Coder

Roxy ARXML → System Description / ECU Extract
                 ↓
        BSW / RTE Configuration Tool
```

**当前版本的实际能力仍以本文后续的功能、页面和 CLI 说明为准**。当前已实现独立数据字典、
SWC 基础模型、Composition/Prototype/连接器、SWC-to-ECU 部署、系统映射、扩展
InternalBehavior（Runnable/Event/DataAccess/ServerCallPoint/PIM/IRV/ParameterAccess/BSW
Service Needs）的设计、ARXML 读写、完整 System Description / ECU Extract 合并导出、跨层
追溯/影响分析、交互式组合/映射/行为编辑器、差异视图、图形追溯、统一 Pre-Build Validation、
自动保存/恢复和原生页面，以及基于官方 API 的 MATLAB/Simulink Bridge（最小闭环、选择性同步
与冲突处理、`createCompositionAsModel` 系统级导入/预览/更新、
`updateAUTOSARProperties` 属性更新，以及扩展 InternalBehavior 验证；真实 MATLAB R2026b
验收记录见 [ACCEPTANCE](docs/ACCEPTANCE.md)）。DaVinci/Vector/下游 BSW 兼容矩阵不在当前
自动验收范围（DaVinci 由用户后续自测）；README 不把未执行的真实工具验收写成已通过。外部
System Composer 导出的 SWC ARXML 只读端口对比仍保留作为兼容检查路径；不做大型图形化架构
/部署编辑器，保持 canvat 表格/表单/文字节点连线风格。

**范围约束（2027-01-01）**：通信侧只围绕 **CAN / CAN FD / FlexRay / Ethernet** 深化；不新增
LIN/LDF 或其他非目标通信协议。应用算法全部留在 Simulink，因此只做 Simulink/AUTOSAR Blockset
能消费的 SWC/ARXML 字段与行为对象（支持 ParameterInterface/ParameterAccess、显式/隐式 IRV
及 Read/Write Runnable 访问、PIM、ServerCallPoint、ServiceDependency），不实现 Simulink
不支持的特殊 CompuMethod 变体或下游 BSW/RTE/OS 生成。图形界面保持 canvat 的字符/表格/表单/
文字节点连线风格，不做大型拖拽图形编辑器；性能优化延后，DaVinci 验收由用户后续自行执行。

- [目标、范围与进度](docs/PLAN.md)
- [Phase 0 架构决策与契约](docs/ARCHITECTURE.md)
- [MATLAB / DaVinci / Vector 验收](docs/ACCEPTANCE.md)
- [AUTOSAR 数据模型参考](AUTOSAR.md)
- [canvat 原生 GUI 迁移](docs/MIGRATION.md)

Rust 侧负责解析、生成、校验、矩阵编辑和写出，并通过 `canvat` 原生窗口直接操作共享领域
模型。程序不需要浏览器、本地 HTTP 端口或前端构建；旧 Preact 工作台、Axum 运行服务及其
测试期夹具、`web/` 目录已从程序中移除。

## 技术栈

| 层 | 技术 | 职责 |
|---|---|---|
| 核心与 GUI | Rust + canvat | 通信矩阵、规则、生成、校验、ARXML 读写、原生窗口页面与编辑器 |
| 测试 | autosar-data | XSD/语义校验与领域回归 |

## 构建与运行

```powershell
cargo build --release
target\release\roxy-arxml.exe
```

默认打开 `canvat` 原生窗口：顶部菜单、左侧页面列表、中央虚拟化表格、右侧属性
Inspector、底部报告/校验/导出标签。`工程 / 导入 / 导出 / 视图 / 帮助` 菜单和 `Ctrl+K`
命令面板提供加载示例、导入/追加矩阵、供应商对比合并、打开/保存工程、生成、校验、导出
ARXML/DBC/FIBEX/CSV、基线、接口/SWC 对比、Roxy / Orange / Dark 主题切换（也可用 `Ctrl+T`）、表格随内容自动列宽（双击表头列分隔线自动适配左侧列宽）等全部操作；
支持 Windows 原生文件对话框、拖放、
关闭确认、后台任务和动态标题。所有页面（含以太网、SOME/IP、网关、网络流量、布局可视化、
规则、导出预览）和对象/目录/生成模型/SoAd/SOME/IP/网关编辑器都在原生窗口内实现，详见
[docs/MIGRATION.md](docs/MIGRATION.md)。
- 空工程从“导入矩阵”开始；“加载示例”载入内置示例矩阵。
- 界面和帮助为简体中文；Help 页附 AUTOSAR 中英词汇对照表和译法来源。本文件描述界面操作时
  使用界面上的中文标签，AUTOSAR 元素名（`FLEXRAY-CLUSTER`、`PDU-TO-FRAME-MAPPING` 等）
  和 ECU、PDU、ARXML 这类缩写保留英文；全局操作在顶栏的 `工程` / `导入` / `导出` 菜单里。

### 命令行（CI 与回归）

```text
roxy-arxml.exe --selfcheck
roxy-arxml.exe --import <矩阵.arxml|dbc|fibex.xml…>
roxy-arxml.exe --import <矩阵.arxml|dbc|fibex.xml…> --generate
roxy-arxml.exe --export-arxml <出.arxml> <矩阵.arxml|dbc|fibex.xml…>
roxy-arxml.exe --export-domains <出.arxml> <字典或SWC.arxml…>
roxy-arxml.exe --export-dbc <出.dbc> [--network <名称>] <矩阵.arxml|dbc|fibex.xml…>
roxy-arxml.exe --export-sample <出.arxml>
roxy-arxml.exe --write-matrix <出.arxml> <矩阵.arxml|dbc|fibex.xml…>
roxy-arxml.exe --write-sample-domains <出.arxml>
roxy-arxml.exe --write-sample-system <出.arxml>
roxy-arxml.exe --export-system <出.arxml> <matrix/dictionary/SWC.arxml…>
roxy-arxml.exe --export-ecu-system <出.arxml> --ecu <ECU名> <matrix/dictionary/SWC.arxml…>
roxy-arxml.exe --signal-impact <SystemSignal名> <matrix/dictionary/SWC.arxml…>
roxy-arxml.exe --system-trace <all|ecu|component|prototype|simulink> <query> <matrix/dictionary/SWC.arxml…>
roxy-arxml.exe --diff <before.raproj|arxml> <after.raproj|arxml> [--json|--csv]
roxy-arxml.exe --prebuild <matrix/dictionary/SWC.arxml…|Project.raproj> [--json|--csv] [--out <报告>]
roxy-arxml.exe --autosave-recover <Project.raproj>
roxy-arxml.exe --benchmark <matrix/dictionary/SWC.arxml…|Project.raproj>
roxy-arxml.exe --matlab-probe
roxy-arxml.exe --matlab-import <SWC.arxml> <Model.slx> [--component <组件路径>]
roxy-arxml.exe --matlab-import-composition <System.arxml> <Composition.slx> [--composition <组件路径>]
roxy-arxml.exe --matlab-update-properties <arxml> <Model.slx> [--backup <备份.slx>] [--root <路径>] [--category <类别>] [--package <包>]
roxy-arxml.exe --matlab-read <Model.slx>
roxy-arxml.exe --matlab-preview <SWC.arxml|System.arxml> <Model.slx> [--component <组件路径>]
roxy-arxml.exe --matlab-apply <SWC.arxml|System.arxml> <Model.slx> --token <预览令牌> [--backup <备份.slx>] [--component <组件路径>] [--select <变更ID,变更ID|all>] [--keep-model <变更ID,变更ID>]
```

`--import` 在存在 Error 级诊断时以退出码 1 结束，可用作回归检查。多份文件按给出顺序合并成
一张矩阵，对象按 ARXML 路径去重；跨文件引用在全部文件里查找。`--export-domains` 读取
ARXML 中的数据字典/SWC 对象并写出经过引用检查的 domain ARXML；`--write-sample-domains`
写出合成 SWC/字典样例。`--write-sample-system` 写出含组合、部署和系统映射的完整合成 System
Description；`--export-system` 把通信矩阵与软件/字典/行为/组合/部署/映射合并成一个自包含
ARXML；`--export-ecu-system` 只保留目标 ECU 部署的组件/原型及其组合、端口、行为、映射和
通信子集并输出范围说明；`--signal-impact` 输出一个 SystemSignal 影响到的映射、字典类型、
接口、组件、端口、组合、Runnable/DataAccess、Simulink 元素和 ECU 的 JSON；
`--system-trace` 按全部/ECU/组件/原型/Simulink 关键字输出从通信网络、帧、PDU、SystemSignal
到数据字典、SWC 实例/端口、Runnable/DataAccess、Simulink 映射和 ECU 的跨层 JSON（`all`
模式的 query 可传任意占位参数）。`--prebuild` 对通信/数据字典/软件/组合/部署/行为/映射/
接口与系统导出执行统一 Pre-Build Validation，默认输出文本，`--json`/`--csv` 输出机器可读
报告，退出码 0 表示无 Error（Warning/NeedsReview/Info 保留在报告中），1 表示被阻断；
`--diff` 对两个工程/ARXML 做语义对比（通信、字典、软件、组合、部署、映射、行为），输出
Added/Changed/Removed 与字段变化，支持文本/JSON/CSV。`--autosave-recover` 把同名
`.raproj.autosave` 恢复到工程文件；`--benchmark` 输出导入、Pre-Build、System 导出和追溯的
毫秒耗时 JSON。原生窗口每 30 秒对已保存且已修改的工程写自动保存草稿，并在再次打开时自动
恢复；保存工程会清除草稿。Pre-Build 通过不等于保证下游代码生成/编译成功。

`--matlab-*` 命令输出与 `src/bridge/protocol.rs` 一致的 JSON 响应（诊断码 `RXB-*`）；
`--matlab-import-composition` 通过 `createCompositionAsModel` 创建系统组合模型（可复用已存在的
组件 `.slx`），`--matlab-update-properties` 通过 `updateAUTOSARProperties` 更新组件/数据字典
属性（可指定 `--root`、`--category`、`--package` 并先写备份）。`--matlab-preview`/`--matlab-apply`
同时支持组件 SWC 模型和 Composition 模型；Composition 预览/同步覆盖原型、Assembly/Delegation
连接器、SWC-to-ECU 部署，并读取 SystemMapping/Root 信息。可用 `--matlab-preview` 输出的
`preview_token` 和 `preview.changes` 检查差异后再用 `--matlab-apply` 应用更新。每条 preview
change 都有稳定 `id` 和 `conflict` 标记；`--matlab-apply` 同时带 `--select`/`--keep-model` 时，
Rust 生成一份把未选/保留冲突项还原为模型当前值的合并 ARXML，再交给 MATLAB
`arxml.importer`/`updateModel`，因此只应用所选变更，`removed` 冲突默认可通过取消勾选来保留
模型对象，勾选则显式应用设计删除。原生「MATLAB 集成」页也提供「预览更新…」和「选择性应用…」
后台动作，使用同一套变更 ID、令牌和冲突规则。Bridge 默认调用 `matlab`，可用环境变量
`ROXY_MATLAB` 指定 `matlab.exe` / 批处理入口，`ROXY_MATLAB_TIMEOUT_SECS` 调整超时。更新前会
先写显式备份；模型或 ARXML 在预览后变化会以 `RXB-1032` 拒绝应用。不直接解析或修改 `.slx`，
也不链接 MATLAB 运行时；未安装 MATLAB 时返回 `RXB-0001` 诊断而核心功能不受影响。组件导入
生成的 `*_types.sldd` / Composition 导入生成的 `*_types.sldd` 与模型一起保存，以便
`UseValueTypes` 类型在重开/更新时可编译。`--matlab-read` 的快照还列出 ParameterAccess、
PerInstanceMemory、ServiceDependency、IRV Read/Write 访问，以及 Composition 的原型/连接器/
部署/SystemMapping 信息。

## 使用流程

界面里的按钮、页面和菜单都是中文，本文件沿用的英文功能名对应关系见上面的入口说明。

1. 顶栏 `加载示例` 直接载入内置示例并生成接口，适合逐页查看全部功能；真实工程用
   `导入 → 导入矩阵` 选择供应商 ARXML/DBC/FIBEX XML（XML 文件按内容识别 FIBEX）开始。已导入的 ARXML 工程可以用
   `导入 → 追加 ARXML` 继续追加供应商文件，或用 `导入 → 对比文件` 先做只读对账。
2. 按左侧分组的顺序检查矩阵：通信（通信矩阵、信号 / 槽位布局、网络流量、网关）→
   建模对象（网络、以太网、SOME/IP 服务、ECU、帧、PDU、信号组、信号）→ 编码字典
   （计算方法、基础类型、单位）→ 生成与导出（接口、数据元素、数据类型、导出预览）。
   帧 / PDU / 信号组 / 信号页共用一条 `范围` 栏，可按网络、ECU 和收发方向过滤；
   范围在页面间保持，`清除` 取消，右侧显示 `1 / 1 帧` 这样的计数。
3. 在 `映射规则` 选择分组、命名、类型映射，设置包路径、接口前缀和排除的 PDU。
4. `生成接口`：生成 Interface、Data Element，并为每个 Data Element 生成独立的
   ApplicationDataType，显示逐条报告。
5. 在 `接口 / 数据元素 / 数据类型` 页检查结果；按位宽猜测的类型标为待复核，
   可一次性 `确认 N 个数据类型`。
6. `校验`，在 `问题` 面板处理 Error/Warning。
7. `导出 → 导出预览` 检查将写出的对象、排除原因、每个 ECU 的端口映射和相对基线的变化；
   可选择导出 schema（R21-11 / R23-11 / AUTOSAR 4.3.1），也可上传 System Composer 使用的
   interface ARXML 做 drift 对比，然后 `导出 → 导出接口 ARXML` 下载文件。
8. `概览 → CAN / DBC 导出` 或 `导出 → 导出矩阵 ARXML`：前者把一个 CAN/CAN FD 网络写成
   DBC，后者把当前通信矩阵写成新的 ARXML；都不会覆盖源文件。
9. `工程 → 保存工程` 把矩阵、规则、接口模型、基线、供应商记录和布局下载为 `.raproj`；
   `工程 → 打开工程…` 读回该文件。工程文件记录源 ARXML/DBC 路径，源文件仍在时重新读取并
   检查指纹，源文件不在时使用工程内嵌的矩阵。

底部 `导入日志` 记录本次读取的文件和对象；`问题` 只列需要处理的 Error/Warning，
Info 级事实留在对应的日志里。

### 页面与常用操作

| 页面 | 用来做什么 |
|---|---|
| 概览（Overview） | 载入示例、查看汇总、按 ECU 或 Network 导出、导出单 ECU 的 ECU Extract、导出 CAN DBC / FlexRay FIBEX、查看供应商文件记录和最近导出报告。 |
| 通信矩阵（Communication Matrix） | 按 ECU 行/列查看消息方向和数量；选中格子列出 Frame/SoAd bundle；页尾列出缺少发送方/接收方的消息和网关路由。 |
| 信号 / 槽位布局 | 按 Frame 查看 PDU 色带、Signal 位范围和高亮；FlexRay 按 slot × cycle 查看静态段调度和动态段帧。 |
| 网络流量（Network Traffic） | 按 Network 查看 Frame、周期、负载和发送方，用于检查总线压力。 |
| 网络（Networks） | 新建/修改/删除 Network；设置 CAN/CAN FD 速率、FlexRay 簇参数、Ethernet VLAN 列表和 PHY。 |
| 以太网（Ethernet） | 查看和编辑 SocketAddress、IPv4/掩码/网关、UDP/TCP 端口、SoAd Connection Bundle、PDU 路由和 routing group；校验问题进入问题面板。 |
| SOME/IP 服务 | 新建/修改/删除 SOME/IP 服务实例，维护 service/instance ID、版本、provider ECU、event group、event、field、method、消费者和 SD 配置；查看服务矩阵并导出 CSV。 |
| 网关（Gateways） | 新建/修改/删除 PDU 级网关路由；可选信号级改名/缩放；查看源/目标网络、PDU 和周期；导出 CSV。 |
| ECU | 维护 ECU、所属 Network、Ethernet MAC、VLAN 成员和默认 VLAN。 |
| 帧（Frames） | 维护 Frame、CAN ID、FlexRay slot/base cycle/repetition、长度、周期、发送方、Ethernet VLAN；`范围` 栏按 Network/ECU/方向过滤；页头可直接进信号布局或 FlexRay 槽位。 |
| PDU | 维护 PDU 类型（Signal、Container、Multiplexed、Secured）、长度、父 PDU、发送方/接收方和帧映射。 |
| 信号（Signals） | 维护信号布局、位宽、字节序、因子/偏移、量程、单位、编码、初始值和 update bit。 |
| 信号组（Signal Groups） | 维护信号组成员和组发送方。 |
| 计算方法（Compu Methods） | 查看/编辑缩放和文本表；导入时保留文件里的方法名称，编辑或生成时自动建立信号对应的条目。 |
| 基础类型（Base Types） | 查看平台基础类型和每个信号的存储类型。 |
| 单位（Units） | 维护单位、显示名和 SI 换算；短名仅大小写冲突时可合并到另一个单位。 |
| 接口 / 数据元素 / 数据类型 | 检查生成结果、确认需要复核的类型、修改数据元素和类型引用。 |
| 数据字典类型 | 新建/编辑 ADT/IDT：Primitive、Enumeration、Fixed-point、固定数组、Record；查看所有权、包和描述；受引用保护的删除/重命名。 |
| 数据字典接口 | 新建/编辑 Sender-Receiver 元素、Client-Server 操作/参数/返回值和 Parameter 接口元素，解析字典型引用并检查 SWC 端口引用；ParameterAccess 通过 R/P 端口绑定 ParameterInterface。 |
| 数据字典单位 | 维护独立数据字典单位、显示名、SI 换算和描述；删除时清理引用。 |
| SWC 组件 / SWC 端口 | 维护 Application/SensorActuator/Service 组件及 P/R/PR 端口、接口绑定、ComSpec 队列与初始值。 |
| SWC 组合 | 交互式页面：新建/编辑/删除 Composition；维护 ComponentPrototype（组件或嵌套组合）、Assembly/Delegation 连接器（provider/requester 或 outer port/inner endpoint）。右键菜单提供组合、原型、连接器的新建/编辑/删除，全部进入撤销/重做。 |
| 系统映射 / 部署 | 交互式页面：新建/编辑/删除 SWC-to-ECU Deployment（组件/组合/原型目标 + ECU）和多对多 SystemMapping（SystemSignal、DataElement、Composition/Prototype、Port、Runnable/DataAccess、方向、Simulink 元素）。使用 CLI `--export-system` / `--export-ecu-system` 和命令面板「导出完整 System Description ARXML」输出完整系统/ECU Extract。 |
| SWC 内部行为 | 交互式页面：新建/编辑/删除 Runnable、Init/Timing/DataReceived/OperationInvoked Event、DataAccess、ServerCallPoint、ParameterAccess、PerInstanceMemory、Explicit/Implicit InterRunnableVariable（含 Read/Write Runnable 访问，显式 IRV 需至少一个写者、一个读者且跨两个 Runnable）和 BSW Service Need；右键菜单按 Runnable 新增子对象，全部进入撤销/重做。 |
| 跨层追溯 | 只读表格：按 SystemSignal/SystemMapping 把通信网络、帧、PDU、接口元素、SWC 端口/实例、Runnable DataAccess、Simulink 元素和 ECU 连成一行，同时显示未映射 SystemSignal；CLI `--system-trace` 提供同源 JSON 查询。 |
| 图形追溯 | 图形化追溯视图：选中一条追溯行后，把 Communication → SystemSignal → 接口/端口 → Composition/Prototype → Runnable/DataAccess → Simulink/ECU 画成文字节点—连线图；Up/Down 切换追溯行，Enter 跳转到对应通信信号，未映射 SystemSignal 在图中以警告标出。 |
| 差异视图 | 语义差异视图：通过命令面板「对比工程文件…」选择另一个 `.raproj`/ARXML/DBC/FIBEX，按通信/字典/软件/部署/映射/行为列出 Added/Changed/Removed 及字段变化；CLI `--diff` 提供同源文本/JSON/CSV。 |
| Pre-Build 校验 | 只读表格：汇总通信、生成、数据字典、软件、部署、行为、系统映射、接口/系统导出检查的 Error/Warning/NeedsReview/Info 诊断，列出代码、域、对象、消息和建议动作；命令面板可导出 JSON 报告，CLI `--prebuild` 提供文本/JSON/CSV 与稳定退出码。 |
| MATLAB 集成 | 报告页：显示 MATLAB/Simulink/AUTOSAR Blockset 许可证与 API 探测结果、模型读取摘要、更新预览差异（稳定变更 ID、冲突标记、令牌）和选择性应用结果/诊断；命令面板提供「探测环境」「读取模型」「预览更新」「选择性应用」后台动作。完整导入与精细选择可同时使用 `--matlab-*` CLI/JSON。 |
| 导出预览（Export Preview） | 检查将写出的对象、排除项、ECU 端口映射、网关路由、基线变化和 interface drift；选择 AUTOSAR schema 后导出 ARXML。 |
| 映射规则（Mapping Rules） | 设置接口分组、命名、包路径、接口前缀、类型映射和排除的 PDU。 |
| 帮助（Help） | 查看命名、编码、诊断说明和中英词汇对照。 |

表格行支持右键菜单（检查、编辑、重命名、删除、在关联页面打开）、双击打开编辑器和
`Ctrl+K` 全局搜索；选中对象后右侧 `属性` 面板可编辑字段、查看引用，并提供对象相关的
快捷动作。所有编辑都在内存中完成，`撤销` / `重做` 可回退；只有 `工程 → 保存工程`、
`导出 → 导出矩阵 ARXML`、`导出 → 导出接口 ARXML`、`导出 → 导出数据字典 / SWC ARXML`
或 `导出 DBC` 会把内容下载/写成文件。

`导入 → 追加 ARXML` 把新文件追加到当前矩阵，而不是替换工程。当前工程优先：已有对象的字段、
手工改名、手工增删和已有关系都保留；按 ARXML 路径匹配已有对象，路径相同的新定义忽略并报告
`RXA-1114`，没有匹配的新对象及其相关关联才追加。新文件对已有对象内部的映射或关系的修改不会
覆盖当前值。追加后 `映射规则` 和生成对象的手工编辑保留，工程状态回到 `Imported`，
`校验` / `导出接口 ARXML` 暂时禁用，需要再次 `生成接口` 才会把新信号加入接口。追加后的源
ARXML 文本会随工程文件保存（仅在没有可重读的源路径时），重开工程后仍可继续追加；
普通从文件读取的工程仍只记录源路径，避免工程文件重复嵌入矩阵。SocketAddress/SoAd bundle
也按对象名合并，新的 bundle 路由会重映射到当前矩阵的 PDU。DBC 是自包含矩阵，不能用
`追加 ARXML` 混合追加。

当前 `追加 ARXML` 以主数据优先：新对象追加，供应商文件对已有对象的内部修改不会覆盖当前值。
`对比文件` 先把供应商 ARXML/DBC 与主数据做对象级和字段级只读对比，列出 Added / Changed /
Conflict / Missing 及字段变化，并可 `Download CSV`。无法自动合并的变化（PDU 类型或
Container/Multiplexed/Secured 结构、主数据中不存在的 CompuMethod/PDU/ECU/网络引用）标为
**Conflict**，不能勾选应用。对比后可以勾选 **Changed** 对象执行
`Apply selected`：Changed 行可以展开后逐个字段勾选，只取需要的字段，其余字段保留主数据；
不展开时按对象整体合并。全部成功或全部回滚，引用按名称映射到主数据；
Added 对象可逐项选择，选中对象所需的依赖会自动一起加入。也可用 `Add all new objects`
一次追加全部新增对象；`Missing` 只提示不删除。
PDU 类型或 Container/Multiplexed/Secured 结构变化、无法自动映射的 CompuMethod 会拒绝自动合并，
需要人工复核；SoAd SocketAddress/Bundle 仍按整对象合并。每次成功合并会记录供应商文件名、指纹、时间、对比计数、应用内容和文件涉及的 Network，并在
`概览` 的供应商文件记录中保留，随工程文件保存；记录中的 CAN/CAN FD 网络可直接链接到
DBC 导出，`ARXML` 链接会按记录涉及的 Network 生成范围化的 matrix ARXML（只含这些网络、
其 Frame/PDU/Signal/ECU/SoAd 及依赖）。

`导出预览` 的导出范围至少保留一个 ECU：取消最后一个勾选会被拒绝并提示原因，
因为“一个都不选”在工程文件里表示“全部 ECU”。范围摘要同时给出需要数据映射的应用数据类型数量。
规则输入（包路径或接口前缀）非法时，预览会列出 `RXA-2206` 并禁用导出按钮；即使从工具栏
发起导出，写出也会被拒绝，不会生成带非法 ARXML 名称的文件。

`概览` 的 **ECU Extract** 面板按单个 ECU 导出通信子集：目标 ECU、它连接的网络、它发送/接收的 Frame/PDU/Signal、相关 SoAd/SOME/IP 关系和以它为网关的路由；无关的总线内容会被裁掉。matrix ARXML 可直接用 `arxml.importer` + `updateArchitecturalData` 导入；各目标工具的实际验收结果见 [ACCEPTANCE.md](docs/ACCEPTANCE.md)。R23-11 没有可移植的 SOME/IP service instance 部署元素，服务部署保留在工程、CSV 和 Client-Server interface 导出（`RXA-3320`）。同一面板的 **ECU DBC** 是该 ECU CAN/CAN FD 网络当前可直接使用的 DaVinci Com/CanIf 输入；当前版本可在独立 SWC 页面定义基础组件/端口、组合/部署和系统映射并导出数据字典/SWC ARXML；该通信 ECU Extract 仍不自动生成 SWC 部署，完整系统映射/部署由「SWC 组合」「系统映射 / 部署」页面和 `--export-system` / `--export-ecu-system` 提供。

`导出预览` 还按当前选中的 ECU 列出 **ECU 端口映射**：每个 ECU 需要作为 System Composer
组件端口的 Send (Tx) / Receive (Rx) Interface、每个 Interface 包含的数据元素数量、Server
(provides) / Client (requires) 服务端口，以及“信号已经到达该 ECU 但没有生成数据元素”的缺口。它把通信矩阵、生成的 Interface 和组件端口对应起来，
但只导出 Interface；SWC 基础组件/端口可在独立页面设计并导出，Composition、部署、系统映射和内部行为也可在各自页面交互维护。端口映射与导出使用同一组
发送者/接收者关系：优先采用 I-Signal 的发送者覆盖，其次沿 Container/Multiplexed/Secured 父 PDU
汇总，最后在 PDU 没有关系时回退到所属 Frame 的发送者。端口表可 `Download CSV`，列为
`Ecu, Direction, Interface, Package, Name, Exported, Note`，服务端口以 `Server`/`Client` 行列出；
未映射信号以 `Missing` 行列出，
便于在 MATLAB/Excel 中继续处理。导出预览 顶部的 `Traceability CSV` 导出逐 Signal 的
`Signal, PDU, Frame, Network, Senders, Receivers, Interface, DataElement, DataType, Status,
Exported`，用于评审和确认矩阵信号没有在生成/导出过程中丢失；原生窗口通过
`导出` 菜单、命令面板或导出预览右键菜单调用同一追踪查询。

同一页的 **Interface drift check** 可上传 System Composer 当前使用的 interface ARXML。工具按
`SENDER-RECEIVER-INTERFACE` 短名、`VARIABLE-DATA-PROTOTYPE` 短名和 `TYPE-TREF` 的最后一段，
以及 `CLIENT-SERVER-INTERFACE` 的 operation 名称和参数签名与当前生成的模型比较，报告改名、
增删数据元素/operation 和类型/参数签名变化；它只做差异检查，不会把外部文件合并进当前工程。这样“矩阵 → 生成 Interface → 在外部 System Composer 中建组件 → 修改后回流检查”有
了一个闭环入口；该检查仍只读，不合并外部文件。独立 SWC 基础模型可在 SWC 页面维护。

**SWC 端口检查** 上传 System Composer 导出的 SWC ARXML（组件、`P-PORT-PROTOTYPE`/
`R-PORT-PROTOTYPE` 及其接口引用，可与接口定义在同一文件）。工具按当前导出 ECU 范围比较每个 ECU
应有的 Tx/Rx/Server/Client 端口：组件缺失、端口缺失、端口不在导出范围、以及端口绑定接口的
数据元素/operation 与生成模型不一致都会逐行报告；接口定义不在文件中时按接口名称匹配、不比较
元素，无法判定方向的端口只计数不评判。与 drift 检查一样只读，不合并外部文件，结果可下载 CSV。

**Changes since baseline** 在每次成功 `导出接口 ARXML` 时自动记录当前 Interface/DataElement/
Type 映射和 SOME/IP 服务契约，也可用 `Set baseline` 手工设基线。之后修改矩阵或生成对象，
导出预览 会列出 Changed / Added / Removed 的 Interface/Service 及具体变化（例如
`element EngineSpeed type A → B`、`operation GetCameraStatus ...` 或 source signal 改变），
同时比较每个 ECU 的 Tx/Rx、Server/Client 端口列表和通信矩阵关键字段：
Signal 的 PDU/Frame/Network、length、factor/offset、min/max、unit、init value、base type；
Frame 的 network、length、cycle、CAN ID 和 senders。端口变化显示如
`Tx -EngineStatus` / `Tx +EngineStatus`。基线随工程文件保存，面板可 `Download CSV` 导出
`Kind, Name, Status, Change` 的变更清单。原生窗口可在导出预览右键菜单、`导出` 菜单或命令面板
执行 `设为基线`。

导出的接口文件只包含绑定 interface 所需的内容：Sender-Receiver Interface 及其数据元素、
Client-Server Interface 及其 operations、每个数据元素各自的 ApplicationDataType、同名
ImplementationDataType、基础类型、单位、计算方法、数据约束、元素 INIT-VALUE 和数据映射集。软件组件、端口和内部行为不在该接口导出中自动生成（基础组件/端口可在数据字典/SWC 模型单独维护），它们在 Simulink
System Composer 中建立；导出报告的信息行 `RXA-3212` 会说明这一点，并给出组件需要引用的
数据映射集路径。当前接口导出器生成的是 Interface/数据类型材料，不包含 SWC/组件；基础数据
字典/SWC 组件和端口由独立模型及 `导出数据字典 / SWC ARXML` 导出；Composition、部署、系统
映射和完整 System Description / 目标 ECU Extract 由系统域页面与 `--export-system` /
`--export-ecu-system` 输出，真实外部工具验收状态见 [ACCEPTANCE](docs/ACCEPTANCE.md)。

### DBC 导出

`概览` 的 **CAN / DBC 导出** 按网络写出一个 Vector DBC，可选任意 CAN 或 CAN FD 网络
（原生窗口使用 `导出 → 导出 DBC…` 或网络右键菜单，选择网络）。写出内容：

- `BU_` 节点表、`BO_` 报文（扩展帧 ID 带 `0x80000000`）、`SG_` 信号；
- AUTOSAR 与 DBC 的起始位约定相同（Motorola 为最高有效位、Intel 为最低有效位），因此不改写
  起始位；`@0` 表示 Motorola、`@1` 表示 Intel，`+`/`-` 表示无/有符号；
- factor/offset、物理上下限、单位、`VAL_` 值表、`CM_` 注释、信号组、`GenMsgCycleTime`、
  `VFrameFormat`、`GenSigStartValue` 和浮点 `SIG_VALTYPE_`；
- 没有声明物理范围时写 `[0|0]`，重新导入时按“未声明范围”处理，不会变成真实量程；
- 一个帧有多个发送 ECU 时，DBC 只能写一个 transmitter，报告 `RXA-3403`；
- 无 header 的 ContainerIPdu 按显式 offset 展平为普通信号，并报告 `RXA-3407`；Short/Long
  header 的容器没有稳定 offset，导出被阻断（`RXA-3402`），不会静默丢失子 PDU；
- SecOC 结构不进入 DBC，只写应用信号或认证帧本身，报告 `RXA-3404`。

CLI 也可在 CI/测试台架生成：

```text
roxy-arxml.exe --export-dbc out.dbc --network CanPt matrix.arxml
```

只给一个 CAN 网络时可省略 `--network`；工程有多个 CAN 网络而未指定时命令列出网络名并以
退出码 2 结束；网络名不存在同样以退出码 2 结束。写出前会打印 `RXA-340x` 报告。

DBC 只描述通信矩阵，不包含生成的 Interface/ADT；需要 System Composer 时仍使用导出接口 ARXML。

### 交给 System Composer / Simulink（当前流程）

当前版本的交付链仍是 roxy-arxml → System Composer → Simulink → DaVinci Configurator（或
下游 BSW/RTE 配置工具）：System Composer 可直接消费的接口材料由本工具导出；接口导出不自动
生成组件/端口绑定；本工具另提供基础 SWC 模型编辑与导出，并保留对外部 SWC ARXML 的只读端口
对比；ECUC/BSW/RTE 和 ECU 代码由 DaVinci Configurator 等工具负责。Frame/PDU、SoAd、SOME/IP
部署、SecOC/E2E/NM 等内容留在矩阵/DBC/ARXML，并按 G5 补齐。

新定位下的目标不是把 System Composer 变成必经中间环节：roxy-arxml 已提供独立数据字典、
基础 SWC 模型与最小 InternalBehavior，并提供通过官方 API 的 MATLAB/Simulink Bridge 最小
闭环（探测、创建/读取、预览、备份、增量更新和选择性冲突处理，保留已有算法实现）；
Composition/系统映射、完整 InternalBehavior、完整 System Description/ECU Extract、差异/
图形追溯和 Pre-Build Validation 已在仓库内实现并通过 Schema/语义/回归测试。当前 Bridge 不
提供 Simulink 框图编辑、仿真或 Embedded Coder 代码生成，也不直接修改 `.slx`；未在真实工具
上执行的组合/选择性与下游验收保持“待验收”。

- 生成器为每个 Data Element 建立一个独立的 ApplicationDataType；即使两个元素的基础类型和
  编码相同，也不共享类型，便于逐个元素修改而不影响其他元素。类型名取信号的语义名（如
  `EngineSpeed`）；基础类型和位宽只写在同名实现类型上。每个应用类型都配一条
  `DATA-TYPE-MAP`，枚举、单位和 factor/offset 都写在应用类型上。
- 当前版本可在独立 SWC 页面建立基础组件、端口和最小 InternalBehavior（Runnable/Event/
  DataAccess），并导出带 `INTERNAL-BEHAVIORS`、`DATA-TYPE-MAPPING-REFS` 和端口 ComSpec 的
  SWC ARXML；也可在外部 System Composer 中建立 SWC 并把 `DATA-TYPE-MAPPING-REF` 指向
  `<包路径>/DataTypeMappings/RoxyDataTypeMappings`。Composition/原型/连接器、部署、系统映射
  和扩展 InternalBehavior 由原生交互式页面维护；SWC 模型可用 `--matlab-*` Bridge 创建、
  读取、预览、选择性更新并保留算法实现。
- 外部 System Composer 导出的 Simulink ARXML + C 代码交给下游配置工具，由其生成
  BSW/RTE/ECUC 和 ECU 代码。
- 报告里的 `RXA-3212` 列出当前接口导出文件没有组件这一事实，并写明映射集的完整路径。

内置示例矩阵覆盖完整功能面：55 个全局唯一命名的 Signal、13 个 Frame、20 个 PDU、6 个 ECU、4 个 Network（CAN、CAN FD、Ethernet）、5 个 Signal Group，以及独立的 Unit / CompuMethod 目录。它包含 Standard / Extended CAN ID、CAN FD 帧、Ethernet 帧、LINEAR 与 TEXTTABLE 编码、ContainerIPdu（SensorContainer）、Multiplexed I-PDU（BodyCommand）、Secured I-PDU（SecurePowertrain）、SoAd SocketAddress/Connection Bundle/routing group、2 个 SOME/IP 服务实例（含 event group、field、method、消费者和 SD 配置）、两个 Ethernet VLAN 和一条跨总线网关路由。`加载示例` 会同时生成 Interface/Data Element/DataType，打开后各页面和 导出预览 都有内容；生成保持 0 warnings。保存示例的 matrix ARXML 时会按预期出现 `RXA-3320`/`RXA-3321`/`RXA-3322`：SOME/IP 部署、非信号根 PDU 的周期和 PDU 组成员不写入 ARXML，数据仍保留在工程、CSV 和 interface 导出中。

页面表格支持按列排序和文本过滤；右侧 `属性` 面板显示所选对象的详情，引用项和
`Used by` 列表均可点击跳转，能指向另一个对象的名称也显示为链接。表格行和
Communication Matrix 的 Frame 消息也支持右键菜单：`Edit` / `Rename` / `Copy name`，打开关联的
Frame、PDU、Secured payload、Data Element、Data Type 或 Interface，按 Network/ECU 设置
`范围` 栏，显示某个 PDU 的信号，或从 Data Type / Unit / Base Type 反查使用它的对象。菜单在
视口边缘会向内收，方向键移动，Escape、点击空白或窗口变化关闭；删除仍在菜单最后并保留确认。

AUTOSAR 中给人看的说明用 `DESC`（`MULTI-LANGUAGE-OVERVIEW-PARAGRAPH`，语言段落如 `L-2`），
`LONG-NAME` 是人类可读名称，`ANNOTATIONS` 用于结构化/工具特定附加信息。本工具在属性面板
的 `Description` 中编辑 Ecu、Network、Frame、PDU、Signal、Signal Group、Interface、Data Element
和 Data Type 的说明，写出为 `<DESC><L-2 L="FOR-ALL">…</L-2></DESC>`；导入时读取 `DESC` 的
`L-2`/`L-4` 文本。修改生成对象的 Description 会同时标记其手工编辑，重新生成后保留。

Data Type 的属性面板
同时列出 Unit、Compu method 和 `Derived From` 的源信号链接。Interface、Data Element 和
Data Type 都可以从属性面板 `Edit`：Interface 可改名，Data Element 可改 Name、owner Interface、
Type 和 Note，Data Type 可改 Name、Base type、Unit、Factor 和 Offset。Data Element 的字段也
可直接在属性面板内联编辑；这些手工改动在重新生成时以 Kept 行保留。Sender、Rules 的 PDU
选择、ECU 导出范围和 Signal Group 成员等多选用下拉按钮加勾选清单，不铺开成大列表。
ECU 编辑页包含 `Networks` 归属，Network 编辑页也包含 `ECUs` 成员，两边保存时同步更新；
Signal Group 编辑页先选 `Members`，再选由成员 PDU 推导出的 `Senders`。Signal 编辑页按
`Placement` / `Encoding` / `Relations` 分组，PDU 的属性面板列出可点击的 `Signals`。
长对象列表（PDU、Frame、Interface、Data Type、Compu Method、Unit 等）使用按名称排序、
可输入筛选的单选下拉；多选清单（PDU 范围、Sender/Receiver、ECU 导出范围等）超过 8 项时
也提供同样的筛选框。

`Communication Matrix` 页按 `Frame_ECU_Relation` 和 SoAd bundle 把通信摊成 ECU × ECU 网格：
行是发送方，列是接收方，蓝色信封格显示该方向上的消息数量。Frame 的接收方来自它承载的 PDU
的接收方（当前模型一个 Frame 承载一个 PDU）。Ethernet 的 PDU 方向优先读取 PDU triggering 的
`I-PDU-PORT-REFS` 及其 `COMMUNICATION-DIRECTION`；没有端口方向时，按 SoAd bundle 的
server/client socket 角色补成 server→client，并由 `RXA-1152` 说明。SoAd bundle 作为独立消息
显示，选中格子后列出 bundle 名称及其 PDU、Network 和信号数；点 bundle 进入 Ethernet 页，
点 Frame 进入 Frame 检查器。ECU 发给自己的通信不占格子；缺少发送方或接收方的 Frame 和
SoAd bundle 不会悄悄消失，而是列在页尾 `Messages outside the matrix`。矩阵由后端从当前
Frame 和 SoAd sender/receiver 推导，页面上的数量与矩阵对象一致。
矩阵对象（ECU、Network、Frame、PDU、Signal、Signal Group）
可以直接 `New` 新建，或从属性面板 `Edit` 修改字段、`Rename` 改名、`Delete` 删除。
Network 的 Cluster 不要求手写字符串：编辑器用 `Medium`（CAN / Ethernet）和 `Nominal bit rate`
生成速率文本；CAN 勾选 `Supports CAN FD` 后，再单独填写 `CAN FD data bit rate`，
表格显示为 `500 kbit/s nominal / 2 Mbit/s data`，不再需要数零。只有选择
“Advanced: raw cluster text”时才直接编辑原文。

`Network Traffic` 页按网络给出周期负载的一阶估算：每个 Frame 的 CAN ID/扩展帧、Cycle、帧率、
Payload B/s、Payload share、Bus share，以及网络的 Payload、Capacity、Payload load、Bus load、
标准/扩展 ID 数量、最长单帧总线时间和 `OK` / `High load` / `Over capacity` 状态。页首还列出
`Gateway candidates`：连接多个网络的 ECU 及其 Tx/Rx 帧数；它只表示拓扑候选，不表示已建模的
转发/路由规则。CAN 使用 Cluster 中的 nominal bit rate，Bus load
按 47/67 + 8N bit（标准/扩展帧，含 IFS）计算；Ethernet 使用 PHY 速率，并按 PDU 长度加 38 B
帧开销估算；CAN FD 使用 data-phase rate，但只给 payload 口径，因为完整 bus load 还需要
arbitration/data 位时序和 BRS 位置。超过 80% 标为 High，超过 100% 标为 Over。页首和每个网络
都明确说明：**这是估算，不是 CANoe/CANalyzer 认证的 bus load**；bit stuffing、网关转发和重传
未计入，发布决策仍应使用总线分析或时序模型。一个没有正 Cycle 的 Frame 按 event 处理，不计入
周期负载。原生窗口 `网络流量` 页面直接使用同一估算查询并支持当前表 CSV 导出。
状态、标称/数据速率、负载口径、CAN ID/扩展帧、长度、周期、帧率、Payload/S share、Bus bit/
share 和单帧 Bus time。

`Compu Methods` 的 `Text Table` 和 `Linear + Text Table` 可以增删值表行：值是原始整数，
标签是枚举名。后者把值表写成精确例外，其余原始值仍按 Factor/Offset 线性换算。
非空值表会让使用该方法的生成 Data Type 成为带 `TEXTTABLE` compu method 的枚举类型；
值必须唯一，标签不能为空。值表属于共享的 Compu Method，Data Types 页展示生成结果的
`Values` 行，确认后重新生成即可。

默认导出把信号位宽向上取到 8/16/32/64 bit 的 AUTOSAR 平台类型，以便兼容通用工具。
`映射规则` 的 `Share data types with the same encoding` 默认关闭：每个 DataElement 拥有
自己的 ApplicationDataType，编辑一个类型不会影响另一个。打开后，基础类型、位宽、factor/offset、
单位和文本表相同的元素共用一个类型，类型名取第一个使用它的信号；报告 `RXA-2213` 会说明采用
哪种策略。

`映射规则` 的 `Preserve exact signal width in numerictype` 开关会改用精确位宽的自定义
`SW-BASE-TYPE`（例如 3 bit 的 `uint3`、12 bit 的 `sint12`），让 Simulink 导入后得到对应的
非标准 `numerictype`。该模式面向 Simulink 工作流，默认关闭；启用后应先在目标 AUTOSAR
导入器中验证。

Frame 编辑器按 `Placement` / `Content` / `Sender / Receiver` 排列：名称、网络、CAN ID、
Addressing mode（Standard/Extended）、长度、周期、PDU 映射和 Sender / Receiver 双侧列表。
PDU 映射还可以填写 `PDU start (bit)` 和 `PDU byte order`，它们写到
`FRAME/PDU-TO-FRAME-MAPPINGS/PDU-TO-FRAME-MAPPING` 的 `START-POSITION` 和
`PACKING-BYTE-ORDER`；起点必须字节对齐，PDU 必须放得进 Frame。
CAN 网络的 `Supports CAN FD` 和 data-phase bit rate 表示总线能力；CAN 帧自己的
`CAN FD frame` 开关表示该帧使用 FD 数据段。FD 帧 1–64 字节，经典 CAN 帧 1–8 字节；
Frame 表在 CAN ID 后标 `· FD`，写回时带 `CAN-FD-FRAME-SUPPORT`。

### ContainerIPdu（CAN FD）

导入 `CONTAINER-I-PDU`：`HEADER-TYPE` 可为 `SHORT-HEADER`、`LONG-HEADER` 或 `NO-HEADER`；
容器通过 `CONTAINED-PDU-TRIGGERING-REFS` 引用子 PDU 的 `PDU-TRIGGERING`，子 PDU 的
`CONTAINED-I-PDU-PROPS` 给出 header ID（无 Header 时是 offset）。PDU 页用 `Kind` 列区分
Container / Signal，`Frame / Container` 列显示所属容器；属性面板列出 `Contained PDUs` 和全部
子 PDU 的信号。Frame 仍然只有一个 PDU，在 CAN FD 下这个 PDU 可以是容器；容器只能放在 CAN FD
帧上，子 PDU 不能直接映射到 Frame。校验覆盖：子 PDU 必须是单层 Signal PDU、Header ID 唯一且
符合位宽、NO-HEADER 的 offset 不重叠、Header 与载荷总和不超过容器长度、容器不超过 Frame 长度。
`导出矩阵 ARXML` 写回 `CONTAINER-I-PDU`（含 `HEADER-TYPE`、`RX-ACCEPT-CONTAINED-I-PDU`）、
`CONTAINED-I-PDU-PROPS`（含 `COLLECTION-SEMANTICS`）、所需的 PDU-TRIGGERING 和容器的
PDU 映射；路由写在子 PDU 的 PDU group 上，报告用 `RXA-3309` 说明这一点。

当前 PDU 编辑器可以新建 Container PDU、选择 Header type，并从“未映射到 Frame 的 Signal PDU”
中添加或移除成员；每个成员填写 header ID（或 NO-HEADER 的 offset）。容器只能挂 CAN FD Frame，
子 PDU 不能直接挂 Frame；删除容器后子 PDU 保留为未挂 Frame 的普通 PDU。嵌套容器和其他非
ISignal PDU 类型不在支持范围内。

### Multiplexed I-PDU（CAN / CAN FD）

导入 `MULTIPLEXED-I-PDU` 的 `SELECTOR-FIELD-START-POSITION`、`SELECTOR-FIELD-LENGTH`、
`SELECTOR-FIELD-BYTE-ORDER`，以及 `DYNAMIC-PARTS` 下每个带 `SELECTOR-FIELD-CODE` 的
`I-PDU-REF` 和 `STATIC-PARTS`。动态/静态子 PDU 都按普通 `I-SIGNAL-I-PDU` 保存，选择器信号
由子 PDU 中位于选择器位段的 I-Signal 推导。DBC 的 `M` 信号成为选择器，`mN` 信号按 N 分组为
动态子 PDU，普通信号进入静态子 PDU；嵌套 `mNM` 会按外层条件展平并提示。

PDU 页把 Multiplexed 父 PDU 和子 PDU 都列出来，子 PDU 的 `Frame / Container` 显示所属父 PDU。
父 PDU 编辑器可设置选择器起始位、长度、字节序、选择器信号，并添加/移除动态和静态子 PDU、
填写选择器 code 和 initial 标记。Frame 只映射父 PDU；子 PDU 不能直接映射 Frame，也不能同时
属于 Container。写回时，选择器信号会在每个动态子布局中重复写出（AUTOSAR 的布局方式），模型里
仍只保存一份映射。当前只支持一个选择器层级；生成接口时所有分支的数据元素都会生成，DBC 中带
`VAL_` 标签的选择器生成 TextTable 枚举类型，否则是整数类型。`RXA-2215` 按 PDU 列出选择器和
每个 selector code 对应的信号；`导出预览` 的 `Multiplexed variants` 面板同样按分支列出
将写出的信号。选择器条件尚未作为接口门控；当前版本需要在外部 System Composer 组件中按
选择器值选择分支，SWC 行为契约可在「SWC 内部行为」页维护。
Multiple-PDU-to-Container 的动态映射不在支持范围内。

### Secured I-PDU（SecOC）

导入 `SECURED-I-PDU`：读取 `LENGTH`、`USE-AS-CRYPTOGRAPHIC-I-PDU`、
`USE-SECURED-PDU-HEADER`、`DYNAMIC-RUNTIME-LENGTH-HANDLING`、`PAYLOAD-REF`、
`SECURE-COMMUNICATION-PROPS`，以及 `AUTHENTICATION-PROPS-REF` / `FRESHNESS-PROPS-REF`
指向的可复用 `SECURE-COMMUNICATION-AUTHENTICATION-PROPS` /
`SECURE-COMMUNICATION-FRESHNESS-PROPS`。`PAYLOAD-REF` 指向 `PDU-TRIGGERING`，再解析到受保护的
PDU；模型用 `SecuredPduPayload` 关联表保存这一引用，不在 PDU 内嵌 payload。payload 可以是
`I-SIGNAL-I-PDU`、`ContainerIPdu` 或 `MultiplexedIPdu`，不能是另一个 SecuredIPdu，也不能同时是
Container / Multiplexed 的成员。

两种 SEC 形式按规范区分：

- `USE-AS-CRYPTOGRAPHIC-I-PDU=false`：payload 与认证信息在同一个 SecuredIPdu 中传送。payload
  不能单独映射 Frame；SecuredIPdu 的信号通过 payload 递归得到。长度至少是 payload 加上
  `AUTH-INFO-TX-LENGTH`。
- `USE-AS-CRYPTOGRAPHIC-I-PDU=true`：SecuredIPdu 只携带认证信息，payload 在另一帧中单独传送；
  payload 必须有 Frame 映射。生成接口时只从 payload 所在帧产生应用信号，认证信息不生成数据元素。

PDU 页把 SecuredIPdu 和 payload 都列出，payload 的 `Frame / Parent` 显示所属 SecuredIPdu；属性面板
列出 payload、传输形式、Header、Data ID、Freshness value ID 以及可复用的认证/新鲜度属性。Secured
PDU 编辑器可以改 payload、Data ID、Freshness value ID、secured header、动态长度和 cryptographic
开关；其余 `SECURE-COMMUNICATION-PROPS` 数值原样保留。写回输出 `SECURED-I-PDU`、
`PAYLOAD-REF`、`SECURE-COMMUNICATION-PROPS` 和引用到的属性对象，并为 payload 创建
`PDU-TRIGGERING`；路由写在 payload 的 `I-SIGNAL-I-PDU-GROUP` 上，因为该组不能引用 SecuredIPdu。
生成报告 `RXA-2216` 说明信号来自 payload、认证信息不进入应用接口。

结构问题在导入时报告 `RXA-1148`（payload 引用、类型、长度或 Frame 映射），写回时报告
`RXA-3314` 并阻止写出。SecOC 的密钥、CryptoServiceMapping 和认证算法配置不在通信矩阵模型的
范围内，需要由 BSW/SecOC 配置提供。

Sender 是分层可多选的：

```text
Frame.senders
  → PDU.senders（只能是所属 Frame senders 的子集）
    → SignalGroup.senders（只能是成员 PDU senders 的并集子集）
      → Signal.senders（仅限不属于 SignalGroup 的 Signal，且是所属 PDU senders 的子集）
```

属于 Signal Group 的 Signal 不单独选择 Sender，而是继承该组的 Sender。
本工具里的 Signal 就是 I-Signal：它的接收者严格等于所属 PDU 的接收者，不能单独添加 PDU 之外的
接收者。要改接收者，在 PDU 编辑页修改；Signal 编辑页只读显示这一列表。DBC 的每信号接收者在导入
时按 PDU 取并集，差异由 `RXA-1132` 说明。多个 I-Signal 可以引用同一个 SystemSignal（`SYSTEM-SIGNAL-REF`），
这就是 AUTOSAR 的扇出：一个逻辑信号、每个 PDU 一个实例；它们不是重复定义，生成时也不会按重复信号跳过。
每个 I-Signal 仍然只能映射到一个 PDU。Signal 编辑页的 `System signal` 字段可以创建或复用这个逻辑信号；
留空表示该 I-Signal 以自身名字作为独立逻辑信号。
Signal 只引用一个 `Compu Method`，编码（Factor/Offset/Unit/文本表）在 `Compu Methods`
页编辑；Signal 页显示所选方法的只读摘要，不再提供独立的编码编辑。物理量程仍属于
Signal，作为 `DATA-CONSTR` 与 Compu Method 分开维护。CAN 按 AUTOSAR constr_3036 /
constr_3516 强制一帧一个 PDU；本模型的 PDU 与 Frame 因此保持一对一映射，Ethernet 也按一帧
一个 PDU 处理。

Signal 的 `Minimum [physical]` / `Maximum [physical]` 是物理值；写回通信矩阵时按
factor/offset 换算成原始码值，负 factor 仍按小到大写出上下限。量程可以来自 I-Signal 或
SystemSignal 的 `DATA-CONSTR-REF`（读取 `PHYS-CONSTRS`，没有时读取 `INTERNAL-CONSTRS` 并按
factor/offset 换算），显式 DATA-CONSTR 优先于 Compu Method；`DATA-CONSTR` 有多个
`DATA-CONSTR-RULE` 时取各规则的交集。若 I-Signal/SystemSignal 引用 Application 或
Implementation DataType，类型上的 DATA-CONSTR 作为最后回退。支持 `INTERVAL-TYPE` 的
`OPEN`/`CLOSED` 和 `-INF`/`INF` 无界侧，编辑器可勾选 Open bound。没有 DATA-CONSTR 时才使用
Compu Method 的上下限。未声明量程的信号 `min`/`max` 为空，属性面板显示 `not specified`，
编辑框保持空白；不能把 Compu Method 的 offset 当成上下限。编辑时两侧可以同时填写，也可以只
填一侧表示无界；全空表示未声明。未声明量程的信号不写 `LOWER-LIMIT` / `UPPER-LIMIT`，保持
开区间，避免被当成只允许一个原始值。换算得到的数值按 15 位有效数字写出，不带二进制浮点尾巴
（例如 102.3 不会写成 102.30000000000001）。导出接口时，数据元素的信号声明了量程，就把物理
范围、开闭区间和单位写进该应用类型的 `DATA-CONSTR`；没有量程就保持开区间，不把未声明的边界
当成事实。导入时会用 `RXA-1149` 报告下限高于上限、开区间上下限相等、原始范围超出信号位宽或
初始值越界。同一套检查也在 Signal 保存后和每次生成前运行：导入、编辑和生成不会各用一套标准。
保存不会被这类问题阻断，`问题` 面板中不会因阶段不同重复同一信号的范围问题；生成报告另以
`Needs Review` 列出并进入复核队列，但不会在 `问题` 面板中重复计数。初始值按 factor/offset 换算成物理值后与
物理量程比较；修正范围或初始值后，对应的 `RXA-1149` 会立即消失。

Signal 的 `Initial value (raw)` 是原始码值，写到 `I-SIGNAL/INIT-VALUE`，导入时也读回；
`Update bit` 写到该信号 `I-SIGNAL-TO-I-PDU-MAPPING` 的 `UPDATE-INDICATION-BIT-POSITION`，
必须落在 PDU 内、不能压住任何信号或另一个更新位。两者都在 Signal 编辑页修改。

`Base Types` 页面列出 `SW-BASE-TYPE` 目录：名称、位宽和编码按源文件保留，并显示它对应的
平台类型和引用它的信号。Signal 编辑页的 `Base type` 下拉框从目录选择存储类型；选择后
Signed 由编码（`2C`/`NONE`/`IEEE754`/`BOOLEAN`）决定，不能再单独修改，清空下拉框才回到
按位宽推断。信号位宽大于所选 Base Type 的位宽时保存被拒绝。写回矩阵时只写被引用的目录项，
名称、`BASE-TYPE-SIZE` 和 `BASE-TYPE-ENCODING` 原样保留；标准平台类型（`uint8`、`sint16`、
`float32` 等）始终在目录中，DBC 没有声明基础类型时也能手动选择。

供应商 ARXML 用数组、记录或联合类型给信号定类型时（`APPLICATION-ARRAY-DATA-TYPE`、
`APPLICATION-RECORD-DATA-TYPE`，或 `CATEGORY=ARRAY/STRUCTURE/UNION` 的实现类型），本工具
目前没有结构化类型模型。信号仍按位宽保留在矩阵中，导入用 `RXA-1162` 报告类型名和路径，
生成时用 `RXA-2217` 跳过该信号，不再按位宽猜成标量数据元素；结构化类型的透传见
[目标、范围与进度](docs/PLAN.md) 的 G3。

Signal 的布局在新建和编辑时按 AUTOSAR 约束校验：一个 Signal 只映射到一个 PDU；同一 PDU 内
任意两个信号的比特区间不得重叠（constr_3009）；信号结束位不能越过 PDU 长度（constr_3010）。
违反时保存被拒绝，错误会指出冲突信号的名字和区间。导入的源文件不做改写；源数据本身如果重叠，
需要在源数据或 PDU 编辑页修正。CAN 的 Frame↔PDU 一对一来自 constr_3036/constr_3516；CAN FD
的 ContainerIPdu 打包见上文。FlexRay 不在本工具范围内。

Units 和 Compu Methods 是与 Signal 同级的独立目录页：

- `Units` 编辑 Short Name、Long Name、Display Name、Factor SI → Unit、Offset SI → Unit；
- `Compu Methods` 编辑名称、Category、Unit 引用和编码；Linear 只显示 Factor/Offset，
  Text Table 只显示值表，Linear + Text Table 同时显示两者，保存时清掉不具有类别意义的字段；
- Signal 的 `Compu Method` 下拉框只选择目录中的共享方法；编码在 `Compu Methods` 页编辑，
  Signal 页显示 Factor/Offset/Unit/文本表的只读摘要；
- Signal 的 Minimum/Maximum 是独立的数据约束，不写进 Compu Method；
- Signal / Data Type 只保存对 Compu Method 的引用，Unit 又被 Compu Method 引用，避免同一编码和单位被重复定义。

顶栏把全局操作收进 `工程` / `导入` / `导出` 菜单，只保留搜索、`撤销` / `重做`（图标按钮）、
`校验` 和主操作 `生成接口`；矩阵为空时额外显示 `加载示例`。所有改变工程的操作都进入撤销历史，
工具栏的 `撤销` / `重做` 或 `Ctrl+Z` / `Ctrl+Shift+Z`（`Ctrl+Y`）可以前后移动；在输入框里时
保留浏览器原生的文本撤销。

左侧页面栏、右侧属性面板和底部日志栏之间的分隔线可以拖动调整大小，双击分隔线恢复默认布局；
布局保存在浏览器本地。属性面板和报告面板都可以折叠：窗口窄于 1300px 时属性面板自动收起，
出现 Error 时报告面板自动展开；报告面板收起后保留标签条，点击标签或 `展开 ▲` 即可展开。

## 内部模型与查询

通信模型按 ARXML 对象保存，而不是把映射字段塞进信号或帧：

- `FRAME/PDU-TO-FRAME-MAPPINGS/PDU-TO-FRAME-MAPPING` 由 `FramePduMapping` 表示，含
  `START-POSITION` 与 `PACKING-BYTE-ORDER`；
- `I-SIGNAL-I-PDU/I-SIGNAL-TO-I-PDU-MAPPINGS/I-SIGNAL-TO-I-PDU-MAPPING` 由
  `IsignalPduMapping` 表示，含 `START-POSITION`、`PACKING-BYTE-ORDER` 和可选的
  `UPDATE-INDICATION-BIT-POSITION`；
- `SYSTEM-SIGNAL` 是独立对象，I-Signal 通过 `SystemSignalId` 引用它；多个 I-Signal 共享一个
  SystemSignal 就是扇出；
- `SW-BASE-TYPE` 目录由 `BaseType` 表示（名称、位宽、编码），I-Signal 通过 `BaseTypeId`
  引用；接口生成按编码和位宽得到平台类型，写回时保留声明本身；
- `I-SIGNAL/INIT-VALUE` 属于 I-Signal，不属于 PDU 映射；
- `CONTAINER-I-PDU/CONTAINED-PDU-TRIGGERING-REFS` 由 `ContainedPduMapping` 表示，记录容器、子 PDU
  以及该触发关系上的 Header ID 或 NO-HEADER 偏移；
- `MULTIPLEXED-I-PDU` 由父 PDU 的 `SelectorField` 和 `MultiplexedPduPart` 关联表表示：静态子 PDU
  没有 selector code，动态子 PDU 各带一个 code 和 initial 标记；子 PDU 仍是普通 `I-SIGNAL-I-PDU`；
- 发送者/接收者是关联记录：帧级 `FrameEcuRelation`、PDU 级 `PduEcuRelation`、
  I-Signal 覆盖 `SignalEcuRelation`、信号组共享 `SignalGroupEcuRelation`；实体本身不再保存
  `senders`/`receivers` 向量；
- ECU 与网络的成员关系保存在 `EcuNetworkRelation`，网络上的 `ecus` 和 ECU 上的 `networks`
  只在 JSON 投影中出现。

PDU 实体只保留自身属性（名称、长度、类型、Header type、Multiplexed 的 SelectorField）；它的信号成员、
所在帧和容器归属分别由 `IsignalPduMapping`、`FramePduMapping` 和 `ContainedPduMapping` 派生，
不再在实体上保存 `signals`、`frame`、`contained` 或 `container` 等反向字段。

`src/model/ids.rs` 为所有实体、映射和类型定义 Newtype ID（`EcuId`、`PduId`、`IsignalId` 等），
编辑器和查询层共用；serde 使用 transparent，因此 JSON、项目文件和前端仍看到普通数字。
`src/model/query.rs` 从编辑器模型构建只读的 `AutosarModel`：包含 `EcuNetworkRelation`、
`FrameEcuRelation`、Frame/PDU 与 I-Signal/PDU 映射、信号组成员和 `DataTypeMap`，并在构建时
一次性生成反向索引（如 `frames_by_network`、`isignals_by_pdu`、`isignals_by_ecu`）。查询只读
这些索引，提供：

- `get_signals_by_ecu`：一个 ECU 发送/接收的 I-Signal，解析出 PDU、网络、SystemSignal 和数据元素；
- `get_physical_signals_by_network`：一个网络上的信号，JOIN 到应用数据类型、实现数据类型和单位。

编辑器为 UI 保留的扁平字段（信号上的 `pdu`、`start_bit` 等，帧上的 `pdu`、PDU 上的 `frame`、
`contained`、`container`）只是保存/接口投影；项目 JSON 和前端仍按旧形状读写，后端在序列化时从
映射对象展开，在加载时重建映射对象。发送者/接收者、ECU 网络成员、信号组成员和容器成员都不在
实体里保存 `Vec`，JSON 仍展开为 `senders`/`receivers`、`networks`/`ecus`、`signals` 和
`contained`/`container` 数组。

## 车载以太网

Network 的 `Medium` 可选 `CAN` 或 `Ethernet`。CAN 可以单独勾选 `Supports CAN FD`，
并填写 data-phase bit rate；CAN FD 网络上的每个帧再用 `CAN FD frame` 决定是否使用 FD 数据段，
经典帧与 FD 帧可以在同一 CAN FD 总线上共存。Ethernet 的 Cluster 同样是结构化编辑，例如：

```text
Ethernet, 100000000 bit/s
```

支持的基本模型：

- 导入 `ETHERNET-CLUSTER`、`ETHERNET-PHYSICAL-CHANNEL`、`ETHERNET-FRAME`、
  `ETHERNET-FRAME-TRIGGERING`、`COMM-CONNECTORS`、`PDU-TRIGGERING` 和 `SO-AD-CONFIG`；
- 同时识别并写回标准的 `GENERIC-ETHERNET-FRAME`、`USER-DEFINED-ETHERNET-FRAME` 和
  `IEEE-1722-TP-ETHERNET-FRAME`；没有 PDU 映射的标准帧只作为帧列出（`RXA-1141`），
  PDU 交换由 SoAd 路由承载；
- 帧只使用 `FRAME-LENGTH`，不使用 CAN ID；AUTOSAR 的 `ETHERNET-FRAME` 没有
  `FRAME-TYPE`，本工具不再写这个标签，`frame_type` 只作为导入后的显示标签；
- 帧在工具内仍映射一个 `I-SIGNAL-I-PDU`，信号、PDU、信号组和生成/导出流程与 CAN 共用；
  这是本工具的往返扩展，标准以太网路由同时写在 SoAd 中（`RXA-3310`）；
- 写出 `ETHERNET-CLUSTER`、physical channel、`VLAN`、Ethernet frames、
  `COMM-CONNECTORS`、Ethernet ECU controller/connector，以及受支持的 SoAd 子集；
- Ethernet 帧最长 9000 字节，PDU 最长 1500 字节；
- Ethernet Network 可填写多个逗号分隔的 `VLAN ID`（0..4095，空表示 untagged）；每个 VLAN
  写成一个独立的 `ETHERNET-PHYSICAL-CHANNEL/VLAN/VLAN-IDENTIFIER`；
- Ethernet Frame 可选择所属 `VLAN`（或 untagged）；导入时按触发帧所在的 physical channel
  读取 VLAN，写回时把帧的 triggering 放进对应 VLAN 的 channel；
- ECU 编辑页按 Ethernet Network 选择 coupling port 的 VLAN memberships 和 default VLAN；
  写出为 `COUPLING-PORT/VLAN-MEMBERSHIPS/VLAN-MEMBERSHIP`（`DEFAULT-PRIORITY` 0）和
  `DEFAULT-VLAN-REF`；default VLAN 必须包含在 memberships 中；
- 新加入 Ethernet 网络的 ECU 默认拥有该网络全部 VLAN，第一个 VLAN 为 default；网络新增 VLAN
  会加入已参与该网络的 ECU，删除 VLAN 会同步清理无用的 membership/default；
- Ethernet Network 可选择 `Physical layer`（10BASE-T1S / 100BASE-T1 / 1000BASE-T1 /
  100BASE-TX / 1000BASE-T / IEEE 802.11p）；链路速率由它决定，写到每个 Ethernet ECU 的
  `COUPLING-PORT/PHYSICAL-LAYER-TYPE`，不再写 cluster `SPEED`；
- ECU 可填写 unicast EUI-48 `Ethernet MAC`，统一为 `02:00:00:00:00:01` 形式，写出为
  `ETHERNET-COMMUNICATION-CONTROLLER/MAC-UNICAST-ADDRESS`；同一矩阵内 MAC 必须唯一；

AUTOSAR 的 `ETHERNET-FRAME` 本身不能携带 `PDU-TO-FRAME-MAPPING`。本工具为了保存和重新读取矩阵，
仍把这一帧→PDU 链接写进文件（`RXA-3310`），同时把 SoAd PDU 路由写成标准的
`SOCKET-CONNECTION-IPDU-IDENTIFIER` / `PDU-TRIGGERING` 对象；两部分都保留，便于在不同工具链间
往返。

`EthernetCluster` 的 baudrate 对以太网没有意义；链路速率由 CouplingPort 的 physical layer 决定。
本工具把可识别的速率映射为 PHY 并写到每个 Ethernet ECU 的 coupling port；无法映射时不再写
cluster `SPEED`，并在 Matrix Log 中用 `RXA-3308` 说明。
Generic / User-defined / IEEE1722 帧按标准标签写回；IEEE1722 会保留 relative representation time、
stream identifier、sub-type 和 version。无法识别的类型标签才退回基础 `ETHERNET-FRAME`，由 `RXA-3311` 记录。
一个 Ethernet cluster 的多个 VLAN 会全部导入，并分别写成物理通道；同一帧如果在多个 VLAN 上
触发，当前模型只能保留第一个，并由 `RXA-1143` 说明。导入时会读取每个 ECU coupling port 的
VLAN memberships 和 default VLAN；矩阵没有成员信息时按旧行为给每个 ECU 全部 VLAN、第一个为
default。无标签（untagged）membership 当前不建模，导入时由 `RXA-1147` 说明。

Ethernet PDU 的发送/接收方向优先来自 PDU triggering 的 `I-PDU-PORT-REFS`；缺少时按 SoAd bundle
的 server/client socket 角色补成 server→client（`RXA-1152`），使纯 SOME/IP 矩阵也能进入
Communication Matrix 和接口 sender/receiver。

`Ethernet` 页列出源矩阵中的 `SOCKET-ADDRESS` 和 `SO-AD-CONFIG`：
SocketAddress 名称、ECU、Network、IPv4 地址、网掩码、地址来源、默认网关、UDP/TCP 端口、
SOME/IP provided/consumed 服务，以及 SoAd connection bundle 的 client/server、PDU 路由和
header ID。`导出矩阵 ARXML` 会把受支持的子集写回所属 physical channel：`PDU-TRIGGERINGS`、
`NETWORK-ENDPOINTS`、`SO-AD-CONFIG` 下的 `SOCKET-ADDRESSS` 与 `CONNECTION-BUNDLES`，
包括 IPv4 地址、`IPV-4-ADDRESS-SOURCE`、`NETWORK-MASK`、`DEFAULT-GATEWAY`、UDP/TCP 端口、
client/server 引用、header ID 和 routing group；地址来源缺省时不再擅自写成 `FIXED`。
routing group 会在 `/Matrix/RoutingGroups` 写成定义，路由引用改指向该定义；只保留短名，
`EVENT-GROUP-CONTROL-TYPE` 不建模（`RXA-3318`）。物理通道写 `COMM-CONNECTORS`，指向所属
ECU 的 Ethernet connector；SoAd `PDU-TRIGGERING` 还会带 `I-PDU-PORT-REFS`，对应 ECU connector
中的 `I-PDU-PORT` 及其 `COMMUNICATION-DIRECTION`。

物理通道同时写 `I-SIGNAL-TRIGGERINGS` 和 ECU connector 中的 `I-SIGNAL-PORT`，并在信号触发上带
`I-SIGNAL-PORT-REFS`。信号触发不是冗余：Vector AUTOSAR Explorer 的 Cluster/Channel/ECU 信号视图
按信号触发枚举信号，缺少时只显示帧和 PDU，Signals 列表为 0。容器、多路复用和安全 PDU 内的信号
沿其父 PDU 找到承载帧，再写到该帧所在的物理通道。

**旧版 Vector AUTOSAR Explorer 兼容**：`导出矩阵 ARXML` 始终写规范的 `/ECU` 包、通信连接器和端口；
CAN 和 Ethernet 物理通道都写 `COMM-CONNECTORS`。Vector 的 Frame 表从 `FRAME-PORT-REF` 取
sender/receiver 名称，但 Communication Matrix 和 Edit Frame 的 ECU 列表按通道
`COMM-CONNECTORS` 解析；缺少它时表里能看到名字，ECU 下拉框和矩阵却是空的。Frame triggering
还会写 `PDU-TRIGGERINGS/PDU-TRIGGERING-REF` 指向通道内的 PDU 触发；Vector 的
PDU-Frame-Mapping 表按这个引用列出帧内 PDU，只有 `CAN-FRAME/PDU-TO-FRAME-MAPPINGS` 时该表
仍为空。文件头默认声明 `AUTOSAR_00050.xsd`（AUTOSAR R21-11）；导出预览 的 `Schema`
还可切换 `AUTOSAR_00052.xsd`（R23-11）和 `AUTOSAR_00044.xsd`（AUTOSAR 4.3.1）。
`00050/00052` 已通过 MATLAB R2025b XSD；`00044` 也通过了 AUTOSAR 4.3.1 XSD 校验，
并已用 CANoe 12 验证：`Databases.Add` 成功，AUTOSAR Explorer 能读出 Frames、Schedule
Table、PDUs、Signals 和 sender/receiver 关系。
顶层还写 `SYSTEM/FIBEX-ELEMENTS`，列出本文件写出的 cluster、ECU、frame、PDU、
I-SIGNAL、I-SIGNAL-GROUP 和 PDU 组，旧 Vector 用它作为可编辑对象集合；I-SIGNAL 写
`DATA-TYPE-POLICY>OVERRIDE`，声明基类型和计算方法来自本地的
`NETWORK-REPRESENTATION-PROPS`，否则旧 Vector 会把它们视为来自缺失的 ComSpec 而只读。
`COMPU-METHOD` 按目录名写出：同一编码只写一次并保留 `计算方法` 页里的名称；物理量程不同的信号即使共用同一编码，也会各写一个方法（名称加后缀），所以 `导出矩阵 ARXML` → `导入矩阵` 不会把计算方法改名，供应商对比也不会因此产生冲突。
没有 SYSTEM-SIGNAL 的 I-SIGNAL 仍会写出一个包装用的 SYSTEM-SIGNAL（承载物理属性），但带 `Roxy synthetic SYSTEM-SIGNAL` 标记；导入时识别该标记并保持 `system_signal` 为空，因此往返不会凭空增加扇出，供应商对比也不会出现 `System signal: — → 名字` 这类假变更。
每个 `PDU-TRIGGERING` 还通过 `I-SIGNAL-TRIGGERINGS` 反向引用其 PDU 的信号触发；缺少这层
关联时，Signals 视图能列出信号，但 `Edit Signal` 对话框不会打开。旧 Vector 自己生成的信号
不带 `I-SIGNAL-TYPE`、`TRANSFER-PROPERTY` 和 `SYSTEM-SIGNAL/DYNAMIC-LENGTH`，本项目也不再写
这些可选属性。信号组同时写 `I-SIGNAL-GROUP` 与 `SYSTEM-SIGNAL-GROUP`，用
`SYSTEM-SIGNAL-GROUP-REF` 相连；通道写带 `I-SIGNAL-GROUP-REF` 的组触发，PDU 内写
`I-SIGNAL-TO-I-PDU-MAPPING/I-SIGNAL-GROUP-REF`。缺少这些时旧 Vector 的 Signal Groups 视图是空的，
Signals 表也不会显示 Signal Group 列。AUTOSAR 的 COM 信号组属于单个 PDU，因此工程里跨 PDU 的
逻辑组写出时会按 PDU 拆成多个同名 `I-SIGNAL-GROUP`（各自位于 `/Matrix/SignalGroups/<PDU>/`），
共享一个 `SYSTEM-SIGNAL-GROUP`；导入时按 `SYSTEM-SIGNAL-GROUP-REF` 合并回一个逻辑组。
Vector 的 Signal Groups 视图会按 PDU 各列一行，每行都能双击或 `Edit` 编辑，PDU 列不再为空。旧版 Vector 可直接读取 ECU、Frame、Signal、
Signal Group 和 Sender/Receiver。打开被旧版 Vector 保存过的文件时，导入器检测
`VectorAutosarExplorerGeneratedObjects` 或同名 ECU（`RXA-1158`），把同名 ECU 合并为一个规范
ECU（`RXA-1156`），并让物理通道的 `COMM-CONNECTORS` 决定网络归属；旧端口若指向已不在通道上的
ECU，会被忽略（`RXA-1157`）。再次 `导出矩阵 ARXML` 即得到不含 Vector 生成包和重复实例的规范化文件。
SOME/IP 服务实例、服务标识、event group 和 SD 时序不写回，由 `RXA-3315` 说明；
没有可归属 Ethernet network 的对象由 `RXA-3316` 说明。多播、服务发现、TSN、交换机配置和
IP/socket 拓扑仍未建模。VLAN 属于 physical channel，帧和 SoAd 对象记录其所属 VLAN；
MAC 属于 Ethernet controller。Ethernet 页现在可以直接新建、修改、删除 SocketAddress 和
SoAd connection bundle；点击行打开编辑器，校验问题进入 `问题` 面板（`RXA-1153` / `RXA-1154`）。
路由组在 SoAd 路由中以引用编辑；Ethernet 页的 Routing groups 面板可统一重命名和删除，
重命名会更新所有引用，写出时在 `/Matrix/RoutingGroups` 生成定义。

`Gateways` 页维护 PDU 级跨总线路由：网关 ECU、源网络/源 PDU、目标网络/目标 PDU。每条路由
可选配置信号级映射：把源 PDU 的信号转发为目标 PDU 的信号，并按
`target = source × factor + offset` 缩放；源/目标信号必须属于各自 PDU，同一信号不能重复映射，
factor 必须有限且非零。保存前要求网关同时连接两侧网络，两个 PDU 分别通过 Frame 或 SoAd bundle
到达对应网络；重复路由和不可达路径会被拒绝，已失效的路由进入 `问题` 面板（`RXA-1155`）。
Communication Matrix 页列出每条路由的源端与目标端，路由表和信号映射可导出 CSV；Export
Preview 的 `Gateway mapping` 表列出两侧周期和信号映射数量，目标帧更慢时提示转发消息会被丢弃。
标准 R23-11 SystemTemplate 没有可移植的 gateway-route 元素，因此 `导出矩阵 ARXML` 不写这些路由，
由 `RXA-3319` 在报告中说明；按网络导出时只保留两侧都在范围内的路由。删除网络、PDU 或 ECU
会同时删除引用它们的路由。

`SOME/IP Services` 页维护服务实例部署：service ID、instance ID、major/minor version、
provider ECU、event group（event ID、名称、关联 I-Signal）、field（field ID、getter/setter/
notifier ID、关联 I-Signal）、method（method ID、参数名称、方向、关联 I-Signal）、消费者
（ECU、SocketAddress、订阅的 event group）以及 SD 多播地址/端口、TTL 和 offer 时序。R23-11
SystemTemplate 没有可移植的 SOME/IP service instance 元素，因此 `导出矩阵 ARXML` 不写这些部署，
由 `RXA-3320` 在报告中说明；服务数据保留在工程、CSV 和界面中。导出接口 ARXML 把 method 和
field getter/setter 写成 `CLIENT-SERVER-INTERFACE` 的 operation，参数类型引用该信号生成的
ApplicationDataType（`RXA-3209`）。operation 和 argument 名称按 AUTOSAR 短名规则清洗并在同一
接口内去重（`RXA-3210`）；参数找不到生成的数据元素或类型时以 `RXA-3213` 阻断导出，不再静默
省略。页面下方的 `Service matrix` 汇总 provider、consumers、
endpoint 和 SD 多播。event group 留在矩阵中，不写成 operation；完整 SD 传输部署、事件组订阅
语义和 field notifier 行为仍不携带。

## FlexRay

Network 的 `Medium` 可选 `FlexRay`。新建 FlexRay 网络时使用默认簇参数，随后在 Network 编辑器
中设置：

- `Cycle`、`静态槽数`、`静态槽长`、`静态 payload（16-bit word）`；
- `Mini slot 数/长度`、`Symbol window`、`NIT`、`Coldstart attempts`、`Cycle counter max`；
- `通道`：A、B 或 A+B。

Frame 编辑器在 FlexRay 网络上改为填写 `Slot ID`、`基础周期`、`周期重复`（1/2/4/8/16/32/64）、
`通道`、`Payload preamble` 和可选 `Message ID`。一个 FlexRay 帧可以映射多个信号 PDU，每个
PDU 有自己的起始位和字节序；静态帧的 payload 长度必须等于簇的 `payload_length_static * 2`，
动态段帧使用更大的 slot ID。信号、PDU、CompuMethod、量程和接口生成流程与 CAN 共用。

`导出 → 导出矩阵 ARXML` 会写出：

- `FLEXRAY-CLUSTER`、`FLEXRAY-PHYSICAL-CHANNEL`（A/B）、`FLEXRAY-FRAME`、带 slot/base cycle/
  repetition 的 `FLEXRAY-FRAME-TRIGGERING`，以及 `PDU-TO-FRAME-MAPPINGS`；
- 文件头按 `导出预览` 的 Schema 选择写 `AUTOSAR_00050.xsd`、`AUTOSAR_00052.xsd` 或
  `AUTOSAR_00044.xsd`（4.3.1）；
- 同一份 FlexRay 矩阵已用 MATLAB R2025b 的 `arxml.importer` 通过 XSD 校验；
- FIBEX 已用 Vector FIBEX Explorer 的 `FbxConsistencyChecker` 检查：在含 2 个 ECU、
  controller、connector 和 frame input/output port 的矩阵上为 **0 errors / 0 warnings**；
  如果矩阵没有 ECU 或帧没有 sender/receiver，则只剩 startup/sender/receiver 警告。

`导入 → 导入矩阵` 也会读回 FlexRay：

- `FLEXRAY-CLUSTER` 的 `BAUDRATE`/`CYCLE`/`NUMBER-OF-STATIC-SLOTS`/`STATIC-SLOT-DURATION`/
  `NUMBER-OF-MINISLOTS`/`MINISLOT-DURATION`/`SYMBOL-WINDOW`/`NETWORK-IDLE-TIME`/
  `PAYLOAD-LENGTH-STATIC`/`COLD-START-ATTEMPTS`/`CYCLE-COUNT-MAX`；
- AUTOSAR 把 FlexRay 的时长写成 **macrotick**，读取时按 `MACROTICK-DURATION` 换算成 µs；
  只写 `MACRO-PER-CYCLE` × `MACROTICK-DURATION` 的旧描述同样能算出 cycle；
- 物理通道的 `CHANNEL-NAME`（`CHANNEL-A`/`CHANNEL-B`，或 Vector 的 `FlexrayChannelA`/`B`）
  决定 `通道`；同一帧在 A、B 两个通道都有 triggering 时合并为一个 A/B 帧；
- `FLEXRAY-ABSOLUTELY-SCHEDULED-TIMING` 的 `SLOT-ID`、`BASE-CYCLE` 和
  `CYCLE-REPETITION-4` 这类符号值读成 `slot_id`、`base_cycle`、`cycle_repetition`；
- 通道 `COMM-CONNECTORS` 决定 ECU 的网络归属，PDU 组决定 sender/receiver；
- `导出矩阵 ARXML` → `导入矩阵` 的往返在测试里校验簇参数、帧调度和 ECU 归属完全一致；
- FIBEX XML 导入支持 FIBEX 3.x 的 `.xml` 文件（按根元素识别，不依赖后缀）：
  - `CLUSTER` 读取 `SPEED`、`MACROTICK`、`CYCLE`、静态/动态槽数、`STATIC-SLOT`/`MINISLOT`/`SYMBOL-WINDOW`/`N-I-T`、`PAYLOAD-LENGTH-STATIC`、`COLD-START-ATTEMPTS` 与通道集合；
  - `CHANNEL/FRAME-TRIGGERINGS` 中的 `SLOT-ID`、`BASE-CYCLE`、`CYCLE-REPETITION` 读成帧调度，A/B 两个通道的同一帧合并为 A/B；
  - `PDU-INSTANCE`、`SIGNAL-INSTANCE` 的位位置与字节序、`CODING` 的位宽/基础类型/线性缩放/文本表/物理量程/单位，以及 `UNIT-SPEC` 单位目录；
  - `ECU/CONNECTORS` 的 `CHANNEL-REF` 决定网络归属，`INPUT-PORT`/`OUTPUT-PORT` 的 `FRAME-TRIGGERING-REF` 决定 frame/PDU sender/receiver；
  - 导出 FIBEX → 导入往返在测试里校验簇参数、帧调度、PDU/signal 映射、编码与方向。

`概览` 的 FlexRay / FIBEX 导出（原生窗口 `导出 → 导出 FIBEX…` 或网络右键菜单）把一个 FlexRay 网络写成
ASAM FIBEX 3.1.0：簇、通道、静态 slot、cycle-multiplexed frame triggering、动态段
frame triggering、PDU、signal 和 coding；ECU 会写出 FlexRay controller/connector，
帧的 sender/receiver 会写成 connector 的 output/input port。动态段帧写成带 slot ID 的
frame triggering；簇上同时写出 `NUMBER-OF-MINISLOTS` 和 `MINISLOT-DURATION`。
FIBEX 本身是 XML，导出文件名使用 `.xml` 后缀，不使用 `.fibex`。

`校验` 也会检查 FlexRay 调度，问题以 `RXA-2106`–`RXA-2109` 进入 `问题` 面板：同一 slot
上周期和通道都重叠的两个帧、slot 越界（0、超过 2047、超出静态槽数与 minislot 数之和）、
带 Message ID 的动态帧占用静态 slot、base cycle 不小于 cycle repetition（或 repetition 不是
1/2/4/8/16/32/64）。这些检查跨越多个帧，帧编辑器无法完成；`导出矩阵 ARXML` 和
`导出 → FIBEX` 会以同样的代码阻断，不写出有歧义的调度。

当前限制（验收结果见 [ACCEPTANCE.md](docs/ACCEPTANCE.md)）：

- FIBEX 3.1 在 CANoe 里只能导出、还不能导入，COM `Databases.Add` 返回 `E_FAIL`；GUI 导入
  尚未验收，当前验证以 Vector FIBEX Explorer 检查器为准；
- FlexRay physical channel 的 `CHANNEL-NAME` 必须是 `CHANNEL-A` / `CHANNEL-B`，不能写成
  `A` / `B`；写成 `A/B` 时 AUTOSAR Explorer 可能直接抛 `Index was out of range`；
- FIBEX 的 controller 参数目前使用一组簇级默认值，尚未按每个 ECU 的实际配置展开；
- ARXML 的 FlexRay controller 时序属性仍是空默认值，尚未按簇参数展开；
- 导入支持 FlexRay 的 ARXML（簇、帧、调度、ECU 归属）和 ASAM FIBEX 3.1 XML（后缀 `.xml`，按内容识别）：读取簇时序、通道/frame triggering、PDU/signal 实例、CODING/UNIT-SPEC 以及 ECU connector 的 input/output frame port；一次导入一个 FIBEX 文件，controller 内部参数仍不导入；
- FlexRay 不用 DBC，`CAN / DBC export` 不适用于 FlexRay 网络。

## 全局搜索与属性快捷动作

按 `Ctrl+K` 打开全局对象搜索，可直接查找 Frame、PDU、Signal、ECU、Network、Interface、
DataElement 和 DataType。Frame 结果右侧可以直接进入 `信号布局` 或 `FlexRay 槽位`。

![全局搜索](docs/images/command-palette.png)

选中对象后，右侧属性面板显示领域模型属性与引用，引用对象显示为青色下划线链接，点击即可
跳转并选中目标；`Enter`、右键菜单或 `Ctrl+K` 可打开对象编辑器，Frame 可进入信号布局或
FlexRay 槽位，Signal 可打开所属 PDU。

![属性面板快捷动作](docs/images/inspector-actions.png)

## 信号与槽位可视化

侧边栏的 `信号 / 槽位布局` 页面按 Frame 列出调度地址和信号位布局；在 `帧` 页面选中
Frame 后按 `Enter`、或右键 `在信号布局中打开` / `查看 FlexRay 槽位`，可直接跳到该 Frame
的布局或调度视图。FlexRay 调度视图列出 slot、base cycle、repetition、通道和周期，信号
布局视图列出每个信号的起止位、位宽、字节序与所属 PDU。

## AUTOSAR 命名

生成器按 AUTOSAR Classic 建模指南处理 Interface、Data Element 和数据类型的名称。
当前接口导出不生成 SW-C；基础 SWC 组件/端口、Composition/部署/映射和内部行为已有独立模型、页面与编辑器，外部 SWC ARXML 仍可做只读
端口对比。下面引用 SW-C 命名规则是为了保证接口材料和 SWC 模型能被下游工具接受：

- 短名以字母开头，只含字母和数字，长度 1–128。
- SW-C 命名约定不允许下划线；词边界用大写字母。
- 不添加 `If_`、`CM_`、`DC_`、`P_` 等元素种类前缀。
- 名称大小写不敏感唯一。
- 数据类型名可作为 C typedef；不把 factor/offset 或基础类型编码进名称。
- ApplicationDataType 使用信号语义名（如 `EngineSpeed`），不写基础类型或 `ADT_`、`t_` 等
  种类前缀。一个 Data Element 对应一个 Signal，正常矩阵里 Signal 短名唯一，因此类型名也唯一；
  按这一模型约束不追加 R23-11 建模指南要求的结尾序号。
- 只有在异常矩阵真的重复 Signal 短名时，后一个类型才临时加 `X2` 并报告 `RXA-2208`。
- 标准包名 `AUTOSAR_Platform` 保留其标准拼写。

源文件中的名称如果必须改写才能写出，报告为 Info `RXA-3210`，并同时给出原名和实际写出的名字。

## 诊断代码

### 导入与 DBC

| 代码 | 含义 |
|---|---|
| RXA-1000 | 当前对象来自内置示例矩阵，不是解析文件 |
| RXA-1001 | 本次读取了哪些文件、对象数和格式 |
| RXA-1100 | 文件里没有 I-SIGNAL |
| RXA-1101 | 引用指向不存在的对象 |
| RXA-1102 | 帧没有挂在任何簇上 |
| RXA-1103 | 帧里没有有效 PDU |
| RXA-1104 | PDU 组方向不是 IN/OUT |
| RXA-1105 | 信号没有 LENGTH |
| RXA-1106 | 信号的基本类型无法直接使用；是否接受按位宽猜出的类型由 RXA-2211 询问 |
| RXA-1107 | 信号没有映射进任何 PDU |
| RXA-1108 | 同名同编码信号重复定义，已合并 |
| RXA-1109 | COMPU-METHOD 找不到 |
| RXA-1110 | 信号被映射多次 |
| RXA-1111 | 有 PDU 不含信号 |
| RXA-1112 | 有 PDU 找不到发送 ECU |
| RXA-1113 | 文件声明的 AUTOSAR schema 版本未被当前构建测试过；可能缺少对象 |
| RXA-1114 | 多个文件出现同名 ARXML 路径，先出现的胜出 |
| RXA-1115 | 本次把哪几份文件当成一张矩阵读取 |
| RXA-1116 | 重新打开工程时发现磁盘上的矩阵已不是生成模型时的那一份 |
| RXA-1117 | 工程里改过的矩阵恢复了，但源文件读不到 |
| RXA-1118 | 工程里改过的矩阵恢复了，同时磁盘上的矩阵文件在保存后被改过 |
| RXA-1119 | PDU 不在 OUT 组里，发送 ECU 由端口方向推导 |
| RXA-1120 | 有多少信号带文本表；生成仍使用原始整数 |
| RXA-1121 | 读到了多少个信号组 |
| RXA-1122 | 信号组成员指向不存在的信号，该成员被丢弃 |
| RXA-1123 | I-Signal 引用的 SYSTEM-SIGNAL 不在读取的文件中；该信号按独立逻辑信号保留 |
| RXA-1130 | DBC 信号位宽或报文长度超出可写范围，对象不导入 |
| RXA-1131 | DBC 多路复用报文按 Multiplexed-I-PDU 导入；嵌套复用会被展平并提示 |
| RXA-1132 | DBC 的每信号接收者按 PDU 取并集 |
| RXA-1133 | DBC 报文/节点注释没有字段可放 |
| RXA-1134 | 一条 DBC 消息有多个发送节点，取第一个 |
| RXA-1135 | DBC 说明 CAN FD 但没写 data-phase bit rate；>8 字节帧标为 CAN FD，需在 Network 设置速率 |
| RXA-1136 | 同名信号或信号组被改名或取第一个 |
| RXA-1137 | 扩展帧 ID 写回会变成标准帧 |
| RXA-1138 | DBC 属性除 `GenMsgCycleTime`/`CycleTime` 与 `GenSigStartValue` 外不导入；环境变量和信号类型不在通信矩阵模型内 |
| RXA-1139 | 非 UTF-8 的 DBC 按 GBK/ANSI 或 Windows-1252 读取 |
| RXA-1140 | ContainerIPdu 结构无效：引用、Header ID、长度、offset 或非 CAN FD 帧 |
| RXA-1141 | Ethernet 帧没有 PDU 映射（常见于 Generic/User defined/IEEE1722）；帧保留显示，PDU 交换由 SoAd 路由提供 |
| RXA-1142 | Ethernet VLAN ID 超出 0..4095、PHY 未知，或 ECU MAC 不是合法 unicast EUI-48；导入时忽略 |
| RXA-1143 | 同一 Ethernet 帧在多个 VLAN 上触发；当前模型保留第一个 |
| RXA-1144 | 一个 COMPU-METHOD 有多个 linear scale；接口类型只能携带一个，取第一个 |
| RXA-1145 | Frame 的 `PDU-TO-FRAME-MAPPING` 起点不是字节对齐或 PDU 放不进 Frame；按 bit 0 读取 |
| RXA-1146 | Multiplexed-I-PDU 结构无效：选择器、动态/静态子 PDU、选择器值或选择器信号 |
| RXA-1147 | ECU CouplingPort 的 VLAN 成员或默认 VLAN 引用无效；无标签成员当前不建模，导入时忽略 |
| RXA-1148 | SecuredIPdu 结构无效：payload 引用或类型、长度、与 Frame 映射的关系不合法 |
| RXA-1150 | 已读取 SocketAddress/SoAd；`导出矩阵 ARXML` 写回 IPv4 配置、端口、bundle、路由、routing group 与端口引用子集 |
| RXA-1152 | SoAd bundle 路由的 PDU 没有完整的 I-PDU-PORT 方向；按 socket 角色补成 server→client |
| RXA-1153 | SocketAddress 不一致：名称/IP/端口/掩码/网关/地址来源/ECU/VLAN 冲突或无效 |
| RXA-1154 | SoAd bundle 不一致：client/server 缺失或跨网络/VLAN，路由 PDU 缺失或重复 |
| RXA-1155 | 网关路由不一致：网关 ECU 不同时连接源/目标网络，或源/目标 PDU 没有到达对应网络 |
| RXA-1156 | 同一个 ECU 短名在多个包中出现（例如 Vector 在 `VectorAutosarExplorerGeneratedObjects/ECU_INSTANCES` 又建了一个同名 ECU）；按一个 ECU 读取并合并 MAC、物理层、说明和网络关系 |
| RXA-1157 | 通道 `COMM-CONNECTORS` 已明确列出 ECU 时，旧 frame/signal port 指向未列出的 ECU，相关关系和该网络归属被忽略 |
| RXA-1158 | 检测到 Vector AUTOSAR Explorer 保存的对象；同名 ECU 合并为规范 `/ECU` 模型，网络归属以通道 `COMM-CONNECTORS` 为准 |
| RXA-1149 | 信号 DATA-CONSTR/CompuMethod 范围无效：下限高于上限、开区间上下限相等、原始范围超出信号位宽或初始值越界；导入、保存和生成共用同一条检查 |
| RXA-1160 | FlexRay 簇没有写出周期长度 `CYCLE`（也没有 `MACRO-PER-CYCLE` × `MACROTICK-DURATION`），读取时回退到默认 5000 µs |
| RXA-1161 | FlexRay 帧的 triggering 没有 `SLOT-ID`，该帧不会被调度到任何槽位 |
| RXA-1162 | 信号引用了数组/记录/联合类型（`APPLICATION-ARRAY/RECORD-DATA-TYPE`，或 `CATEGORY=ARRAY/STRUCTURE/UNION` 的实现类型）；该类型尚未建模，信号保留在矩阵中，但不生成接口数据元素 |

### 生成报告

| 代码 | 级别 | 含义 |
|---|---|---|
| RXA-2200 | Created | 生成的接口及其数据元素数量、分组依据 |
| RXA-2201 | Info / Skipped | 信号没有生成数据元素：重复定义是 Info；PDU 被排除或不存在是 Warning |
| RXA-2202 | Conflict | 同一接口里两个信号得到同名数据元素，但编码不同 |
| RXA-2203 | Info | 数据元素比信号宽，类型多留了位 |
| RXA-2204 | Needs Review | 分组落点与规则不符 |
| RXA-2205 | Kept | 手工改过的对象被保留 |
| RXA-2206 | Blocked | 规则输入非法，本次没有写入任何对象 |
| RXA-2207 | Removed | 原来有的对象在当前规则下不再产生 |
| RXA-2208 | Needs Review | 异常矩阵重复 Signal 短名，后一个类型临时加 X2，需改名 |
| RXA-2209 | Info | 这条类型复核决定已经做过，只留记录 |
| RXA-2210 | Changed | 改规则后元素的名字、类型或所属接口与上次不同 |
| RXA-2211 | Needs Review | 类型只按位长和符号猜出，等待确认 |
| RXA-2212 | Needs Review | 当前分组方式这份矩阵无法满足，或帧名重复导致合并 |
| RXA-2213 | Created | 每个数据元素生成独立的 ApplicationDataType（按信号语义命名），并配同名实现类型和 DATA-TYPE-MAP |
| RXA-2214 | Info | 同名同编码信号在同一接口里再次出现，只生成一个元素 |
| RXA-2215 | Info | 多路复用 PDU 的所有分支都生成数据元素；报告按 Selector/code 列出分支信号，条件尚未门控 |
| RXA-2216 | Info | SecuredIPdu 的信号来自 payload；认证/新鲜度字段不生成数据元素，分帧形式的 payload 在自己的帧中生成 |
| RXA-2217 | Skipped | 信号的数据类型是数组/记录/联合；结构化类型尚未建模，信号保留在矩阵中但不生成数据元素 |
| RXA-4100 | Data Dictionary | 通信矩阵生成的字典类型与手工/本地修改冲突，保留本地内容并等待处理 |
| RXA-4101 | Data Dictionary | 生成的字典类型不再由接口模型产生，保留为孤立对象供复核 |

### 数据字典与 SWC 写出

| 代码 | 含义 |
|---|---|
| RXA-4200 | 写出字典数据类型（ADT/IDT，含数组/Record/枚举/固定点） |
| RXA-4201 | 没有可写出的字典或软件对象，文件不写 |
| RXA-4202 | 写出字典型 Sender-Receiver / Client-Server 接口 |
| RXA-4203 | 写出 DATA-TYPE-MAPPING-SET 和 DATA-TYPE-MAP |
| RXA-4204 | 写出 CONSTANT-SPECIFICATION |
| RXA-4205 | 写出字典参数（PARAMETER-INTERFACE / PARAMETER-DATA-PROTOTYPE） |
| RXA-4206 | 写出 SWC 类型（Application/SensorActuator/Service） |
| RXA-4207 | 写出 SWC 端口（P/R/PR）及基础 ComSpec |
| RXA-4208 | 数据字典引用/名称校验失败，文件不写 |
| RXA-4209 | 软件模型/行为引用、名称或 ServerCall/ParameterAccess/PIM/IRV/BSW Service Need 校验失败，文件不写 |
| RXA-4210 | 字典类型名称或包路径不是合法 AUTOSAR 标识，文件不写 |
| RXA-4211 | 字典接口名称或包路径不是合法 AUTOSAR 标识，文件不写 |
| RXA-4212 | SWC 组件名称或包路径不是合法 AUTOSAR 标识，文件不写 |
| RXA-4213 | 写出数据字典/SWC ARXML 后存在未解析引用，文件不写 |
| RXA-4214 | SWC 部署引用缺失 ECU、部署冲突或不是组件原型，文件不写 |
| RXA-4215 | 系统映射缺少信号/数据元素/端口/原型/组合、方向冲突或引用不存在的对象，文件不写 |
| RXA-4216 | 写出 COMPOSITION-SW-COMPONENT-TYPE、原型和装配/委派连接器 |
| RXA-4217 | 写出 SWC-TO-ECU-MAPPING 部署或 SENDER-RECEIVER-TO-SIGNAL-MAPPING 系统映射 |
| RXA-4300 | 完整 System Description / ECU Extract 缺少目标 ECU 或没有可写出的 ARXML |
| RXA-4301 | ECU Extract 范围说明：被裁掉的组件、其他 ECU 部署和映射 |
| RXA-4302 | System Description/ECU Extract 合并失败或写出后存在未解析引用，文件不写 |

### 校验与导出

| 代码 | 含义 |
|---|---|
| RXA-2100 | 信号没有对应数据元素 |
| RXA-2101 | 源信号已不存在 |
| RXA-2102 | 数据元素没有类型 |
| RXA-2103 | 接口为空 |
| RXA-2104 | 类型仅由位长推导 |
| RXA-2105 | 同一 SystemSignal 的多个 I-Signal 实例在长度、符号或编码上不一致；扇出应表示同一逻辑信号 |
| RXA-2106 | 两个 FlexRay 帧在同一 slot、同一周期、重叠通道上冲突；进入 `问题` 面板，并阻断矩阵 ARXML 与 FIBEX 写出 |
| RXA-2107 | FlexRay 帧的 slot 越界：0、超过 2047、超出静态槽数与 minislot 数之和，或簇没有动态段却使用了动态 slot |
| RXA-2108 | 带 Message ID（动态段过滤）的 FlexRay 帧占用了静态 slot |
| RXA-2109 | FlexRay 的 cycle repetition 不是 1/2/4/8/16/32/64，或 base cycle 不小于 repetition、超过 cycle counter max |
| RXA-2110 | 两个单位短名仅大小写不同（如 `bar` / `Bar`），违反 AUTOSAR CONSTR_2508；导出时会自动给第二个加数字后缀，建议先改名 |
| RXA-3100 | 同名数据元素冲突，导出被阻断 |
| RXA-3101 | 用到的类型还没确认 |
| RXA-3102 | 数据元素没有类型 |
| RXA-3200 | 写出的数据类型及叠加关系 |
| RXA-3201 | 数据元素没有类型，未写出 |
| RXA-3202 | 接口没有可写元素 |
| RXA-3203 | 引用未解析 |
| RXA-3204 | 被排除的对象及原因 |
| RXA-3205 | 勾选的 ECU 没有可达的可写对象 |
| RXA-3206 | 单位名按 ARXML 规则改写，原文保留在 DISPLAY-NAME |
| RXA-3207 | PDU 没有发送/接收 ECU，目标范围无法收窄 |
| RXA-3208 | 文本表写成 TEXTTABLE；若同时有 factor/offset，则写成 SCALE_LINEAR_AND_TEXTTABLE |
| RXA-3209 | SOME/IP method 和 field accessor 写成 Client-Server interface 的 operation；event group 保留在矩阵，服务发现时序不导出 |
| RXA-3210 | 源文件名称被改写以符合命名规则；SOME/IP operation 和 argument 名也会清洗并在同一接口内去重 |
| RXA-3211 | 保留非标准位宽，写出自定义 SW-BASE-TYPE；确认目标导入器支持 |
| RXA-3212 | 文件不含应用组件；组件在 System Composer 中建立，并让其数据映射引用指向数据映射集 |
| RXA-3213 | SOME/IP operation 的 argument 没有可写的数据元素或类型；Client-Server 接口不完整，文件不写 |
| RXA-3214 | 单位短名仅大小写不同（如 `bar` / `Bar`），违反 AUTOSAR CONSTR_2508；第二个单位自动加数字后缀，建议改名 |

### 矩阵写出

| 代码 | 含义 |
|---|---|
| RXA-3300 | 写出汇总 |
| RXA-3301 | 对象因同包重名或命名规则被改名 |
| RXA-3302 | 矩阵有悬空引用，文件不写 |
| RXA-3303 | 信号原来没声明存储类型，按位宽与符号写成平台类型 |
| RXA-3305 | 单位名改写，原文保留在 DISPLAY-NAME |
| RXA-3306 | 帧没有 PDU，写出空帧 |
| RXA-3307 | 没有可用成员的信号组不写 |
| RXA-3308 | 网络 Cluster 文本不是位率写法，或 Ethernet 速率无法映射为 PHY；只写介质、不写 SPEED |
| RXA-3309 | 文件只写通信矩阵；不携带 SWC/ECUC、UUID、原路径、DATA-CONSTR 传输属性和厂商扩展 |
| RXA-3314 | SecuredIPdu 结构无效：无 payload、payload 类型或 Frame 关系不合法、长度不足或认证信息装不下 |
| RXA-3310 | EthernetFrame 的 PDU 映射是本工具的往返扩展；同一 PDU 的 SoAd 路由按标准对象写出 |
| RXA-3311 | 无法识别的 Ethernet 帧类型标签按基础 ETHERNET-FRAME 写出 |
| RXA-3312 | 以太网 ECU 没有 MAC 地址；写出的 Ethernet controller 不带 MAC |
| RXA-3313 | ECU VLAN 成员/默认 VLAN 非法，或帧的发送/接收 ECU 不是该帧 VLAN 的成员 |
| RXA-3315 | SocketAddress/SoAd 写回 IPv4 配置、端口、连接 bundle、路由、routing group 与端口引用；SOME/IP 服务实例、标识、event group 与 SD 时序不携带 |
| RXA-3316 | SocketAddress/SoAd 没有可归属的 Ethernet network；这些对象不写回 |
| RXA-3317 | SoAd PDU 路由引用的 PDU 不在矩阵中；该路由不写回 |
| RXA-3318 | SoAd routing group 只按短名写成定义；EVENT-GROUP-CONTROL-TYPE 不在模型中 |
| RXA-3319 | 网关路由保留在工程和 CSV 中；R23-11 SystemTemplate 没有可移植的 gateway-route 元素，矩阵 ARXML 不写这些路由 |
| RXA-3320 | SOME/IP 服务实例、ID、版本、event group 和 method 保留在工程、CSV 与 Client-Server interface 导出；R23-11 SystemTemplate 没有可移植的 service instance 元素，矩阵 ARXML 不写这些部署 |
| RXA-3321 | 帧根 PDU 不是 ISignalIPdu 时，其周期保留在工程但 ARXML 不写：AUTOSAR 只在 ISignalIPdu 上定义 I-PDU-TIMING-SPECIFICATIONS |
| RXA-3322 | I-SIGNAL-I-PDU-GROUP 只列 ISignalIPdu；Container、Multiplexed 和 Secured PDU 由帧与连接器承载 |
| RXA-3400 | DBC 导出汇总；没有 CAN 网络或所选网络不是 CAN/CAN FD 时阻断 |
| RXA-3401 | DBC 所选网络没有 Frame，只写节点表 |
| RXA-3402 | 帧携带 ContainerIPdu 或 PDU 不存在，DBC 无法表达并阻断 |
| RXA-3403 | 多个 ECU 发送同一帧，DBC 只能写一个 transmitter |
| RXA-3404 | SecOC 结构未写入 DBC；只写应用信号或认证帧本身 |
| RXA-3405 | 帧在 DBC 中没有应用信号，写成空消息 |
| RXA-3406 | I-Signal 的发送者覆盖无法写入 DBC，使用帧 transmitter |
| RXA-3407 | 无 header 的 ContainerIPdu 按显式 offset 展平进 DBC，容器边界不保留 |
| RXA-3408 | 帧没有 PDU 或信号没有 PDU 映射，写成空消息或跳过 |
| RXA-3410 | FIBEX 写出汇总；没有 FlexRay 网络时阻断，网络没有帧时只写簇 |

## 源码结构

```
src/
  main.rs              入口：原生 canvat 窗口 + --selfcheck/--import/--export 等 CLI
  native/              canvat 原生工作台：应用外壳、表单/编辑器、页面表格、同步会话、页面定义
  snapshot.rs          原生 UI 的只读快照/编辑 DTO
  model/               当前领域模型（通信矩阵/接口材料）、规则、生成、校验、导出计划、属性面板数据
  model/ownership.rs   对象所有权/稳定身份/更新决策契约
  model/dictionary.rs  独立数据字典：类型/接口/单位/CompuMethod/约束/常量/参数/映射集与生成同步
  model/software.rs    SWC 组件/端口、Composition/Prototype/连接器、SWC-to-ECU 部署
  model/mapping.rs     多对多系统映射、校验、反向查询和 SystemSignal 影响分析
  model/system_trace.rs 通信→软件→行为→Simulink 的跨层正向/反向追溯查询
  model/pre_build.rs   统一 Pre-Build Validation、分级/定位/建议动作和 JSON/CSV 报告
  model/diff.rs        跨领域工程语义差异（Added/Changed/Removed、字段变化、CSV）
  model/behavior.rs    Runnable/Event/DataAccess、ServerCallPoint、PIM、IRV、ParameterAccess、BSW Service Need
  model/domains.rs     领域状态容器（随 `.raproj` 持久化）
  native/graph.rs      文字节点—连线式图形追溯渲染
  bridge/sync.rs       MATLAB 模型快照差异、冲突标记与选择性合并 ARXML
  autosave.rs          `.raproj.autosave` 原子自动保存、打开恢复和 CLI 恢复
  domain_export.rs     数据字典、SWC、Composition、部署、系统映射与 SYSTEM 的 ARXML 写出
  arxml/domains.rs     数据字典、SWC、Composition、部署和系统映射的 ARXML 读取
  system_export.rs     合并软件与通信的完整 System Description / 目标 ECU System Extract
  bridge/              MATLAB Bridge：JSON 协议、MATLAB 脚本、进程 runner、模型/设计差异比较
  model/baseline.rs    Interface/矩阵/ECU 端口的基线差异
  model/load.rs        网络周期负载估算
  model/traceability.rs 当前 Signal → Interface 的追踪；SWC/系统映射规划见 docs/PLAN.md
  arxml/               AUTOSAR Classic ARXML 读取
  arxml/interface_diff.rs  外部 Interface ARXML 与当前模型的 drift 对比
  dbc_import.rs        Vector DBC 读取
  dbc_export.rs        Vector DBC 写出
  fibex_export.rs      FlexRay FIBEX 3.1.0 写出
  fibex_import.rs      FlexRay FIBEX XML 读取
  import.rs            ARXML/DBC/FIBEX 分派
  append.rs            追加 ARXML 并合并到当前工程
  project.rs           `.raproj` 工程文件读写（仅当前格式版本）
  matrix/              通信矩阵内存编辑（重命名、删除、创建、字段修改）
  matrix_write/        通信矩阵写成 ARXML
  export/              接口模型写成 System Composer 可读的 ARXML
  mock.rs              内置示例矩阵
```

## 测试

```powershell
cargo test --all-targets
cargo check --all-targets
```

后端测试覆盖 ARXML/DBC 读取、矩阵编辑、生成规则、校验和导出引用检查；
原生 canvat 测试会在示例矩阵上逐页绘制到 `canvat::Buffer`，并构建/渲染/提交全部原生编辑器
表单；历史前端已移除，不再需要 Node 或 Vite 构建。

测试期使用 dev-dependency `autosar-data-specification` 按文件声明的 XSD 版本校验
`samples/*.arxml`、生成的 interface ARXML 和 matrix ARXML：元素/属性是否在对应版本允许、
重数与 choice 冲突、必填属性、枚举/正则/字符数据约束、`SHORT-NAME` 是否存在等。另使用
dev-dependency `autosar-data` 与 `autosar-data-abstraction` 严格加载同一组文件，断言无
加载 warning、无断引用、无版本不兼容，并用类型化 API 对照 CAN/FlexRay 簇与调度、帧/PDU/
信号映射、应用与实现数据类型、CompuMethod/单位、接口/服务及 ECU；`ETHERNET-FRAME` 不在
抽象的 `Frame` 内、样例生成矩阵中 9 个原始 `I-SIGNAL-GROUP` 归一化为 5 个逻辑组这两处差异也
显式断言。它们只覆盖测试期结构/语义，不进入运行时依赖或发布二进制体积，也不替代单位的
`CONSTR_2508` 检查、路径解析和业务语义校验。

结构化接口夹具（数组/record）的 MATLAB 验收：

```powershell
matlab -batch "run('docs/acceptance_structured_types.m')"
```

夹具和预期结果见 [ACCEPTANCE.md](docs/ACCEPTANCE.md) 1.1.1。








