# MATLAB / DaVinci / Vector 验收

本文件记录当前工具输出（Interface ARXML、matrix ARXML、通信子集/完整 System ECU Extract、
SWC/数据字典/System Description ARXML、DBC、FIBEX）在 MATLAB System Composer、DaVinci
Configurator 和 Vector 工具（CANoe、AUTOSAR Explorer、FIBEX Explorer）的验收步骤与结果。
目标、范围与进度见 [PLAN.md](PLAN.md)。

> **范围说明**：下面的记录覆盖通信矩阵/接口材料、基础数据字典/SWC ARXML、最小
> InternalBehavior 和 Phase 2 MATLAB Bridge 最小闭环在真实 MATLAB 上的验收；合成 SWC
> 样例已通过 MATLAB R2026b `arxml.importer`/`createComponentAsModel` 导入、模型读取、
> 预览/增量更新和算法保留检查（见 1.1.2）。Phase 3 的组合/系统映射/完整 System
> Description/ECU Extract 已通过仓库内 R21-11/R23-11/R4.3.1 XSD、严格语义/引用和导出→
> 导入往返测试（见 1.1.3），且已在真实 MATLAB R2026b 验收（见 1.1.7）；DaVinci/下游 BSW
> 工具未验收（DaVinci 由用户后续自测）；Phase 4
> 扩展 InternalBehavior（ServerCallPoint/PIM/IRV/ParameterAccess/BSW Service Need）和
> 跨层追溯/影响分析已通过仓库级 Schema/语义/往返与查询测试（见 1.1.4），Phase 5 统一
> Pre-Build Validation、CLI 报告/退出码与 autosave 恢复已通过仓库级夹具测试（见 1.1.5）；
> Phase 6 交互式编辑器、差异/图形视图已通过仓库级测试，选择性 MATLAB 同步合并 ARXML 已在
> 真实 MATLAB R2026b 复验（见 1.1.6）；完整 System Description / ECU Extract 导入、
> `createCompositionAsModel`、系统级预览/更新、扩展 InternalBehavior 和
> `updateAUTOSARProperties` 已于 2027-01-01 在 MATLAB R2026b 通过（见 1.1.7）。DaVinci
> 由用户后续自行验收，Vector/下游 BSW 兼容矩阵仍未执行；未执行的项目不能写成已经通过。

> **环境更新（2026-11）**：本机 MATLAB 已升级到 **R2026b**（R2025b 仍保留）。下面记录的
> MATLAB 实验结果除非另行注明，都是在 R2025b 上做的；R2026b 的数组/record 接口复验见 1.1.1。

## 1. MATLAB R2025b 已完成的验证

环境：MATLAB R2025b，AUTOSAR Blockset 25.2，System Composer 25.2。

- **Interface ARXML**：导入得到 14 个 DataInterface 和 2 个 ServiceInterface。
  `CameraService/GetCameraStatus` 的 IN 参数 `ObjectCount`、`CameraService/GetObjectCount`/
  `SetObjectCount` 的 field getter/setter，以及 `VehicleSpeedService/GetVehicleSpeed`/
  `GetEngineSpeed` 的 OUT 参数 `EngineSpeed` 均保留在导入结果中。ECU port map 同步列出
  这些服务的 Server/Client 端口。
- **matrix ARXML**：`arxml.importer` + `updateArchitecturalData` 导入含 CAN/CAN FD、
  Ethernet VLAN、Container/Multiplexed/Secured PDU、SoAd、SecOC props 和网关帧的文件，
  无 XSD 错误；更新报告没有自动或手动工作区更改。
- **R23-11 限制**：SystemTemplate 没有可移植的 SOME/IP service instance 部署和
  gateway-route 元素；二者不写入 matrix ARXML，保留在工程、CSV、interface 导出和诊断
  报告中（`RXA-3319`、`RXA-3320`）。

### 1.1 G3 数组 / record 实验记录（MATLAB R2025b）

手工夹具均带 `IMPLEMENTATION-DATA-TYPE` 和 `DATA-TYPE-MAP`（缺映射时 MATLAB 拒绝导入）：

| 夹具 | 结构 | 结果 |
|---|---|---|
| V1 固定数组 | `APPLICATION-ARRAY-DATA-TYPE`，元素 `uint8`，`MAX-NUMBER-OF-ELEMENTS=4` | 导入为 `Simulink.dictionary.archdata.ValueType`，DataType `uint8`，Dimensions `4` |
| V2 可变数组 | 带 `DYNAMIC-ARRAY-SIZE-PROFILE`、`ARRAY-SIZE-SEMANTICS=VARIABLE-SIZE` | 拒绝：`Variable-size arrays are not supported` |
| V3 record | `APPLICATION-RECORD-DATA-TYPE`，两个 primitive 元素 | 导入为 `Simulink.dictionary.archdata.StructType`，含 Speed/Counter 两个 StructElement |

结论：固定数组和 record 已被 System Composer R2025b 接受，按新定位属于本工具要透传的接口
材料；当前工具还没有数组/record 的建模和 UI，导出仍是 primitive 标量，因此 G3 仍为部分完成。
下一步先在导入侧把结构化类型识别并报告出来（已完成：`RXA-1162`/`RXA-2217`），再做透传并在
R2026b 上复验导入与端口绑定；可变长数组被 R2025b 拒绝，按规则 3 搁置。

### 1.1.1 R2026b 复验：数组与 record 的接口形状（2026-11-14，已通过）

环境：MATLAB R2026b（26.2.0.3433840）Update 1，AUTOSAR Blockset 26.2。

夹具：[samples/structured-interface.arxml](../samples/structured-interface.arxml)，含两个
Sender-Receiver 接口：`ArrayInterface` 的数据元素是 `ByteArray4`（4 × `uint8`），
`RecordInterface` 的数据元素是 `SpeedRecord`（`Speed` `uint16` + `Counter` `uint8`）。
夹具同时提供 ADT、IDT、`DATA-TYPE-MAP`，以及夹具内定义的 `AUTOSAR_Platform/BaseTypes/uint8`
和 `uint16`。

脚本：[acceptance_structured_types.m](acceptance_structured_types.m)。它把夹具导入一个临时
数据字典（先加 `AUTOSARClassic` 平台映射），用 `arxml.importer` +
`updateArchitecturalData(..., 'UseValueTypes', true)` 导入，然后检查类型：

```powershell
matlab -batch "run('docs/acceptance_structured_types.m')"
```

结果：

```text
OK: array = ByteIdt [4 1], record = Bus: SpeedRecordIdt 1
```

- `ByteArray4` 导入为 `Simulink.dictionary.archdata.ValueType`，DataType `ByteIdt`，
  Dimensions `[4 1]`；
- `SpeedRecord` 导入为 `ValueType`，DataType `Bus: SpeedRecordIdt`（StructType），
  Dimensions `1`。

实现要点（第二步导出时按此写）：

- `UseValueTypes=true` 才能得到 `ValueType`，否则是普通数值类型；
- 数据字典必须先 `addPlatformMapping('AUTOSARClassic')`；
- 该 schema（`AUTOSAR_00050`）下 `APPLICATION-RECORD-DATA-TYPE` 用 **`<ELEMENTS>`**，
  不是 `<SUB-ELEMENTS>`；`IMPLEMENTATION-DATA-TYPE` 的 record 仍用 `<SUB-ELEMENTS>`；
- `BASE-TYPE-REF` 指向的 `SW-BASE-TYPE` 必须在本文件内定义，MATLAB 不会从平台包补；
- `SENDER-RECEIVER-INTERFACE` 需要 `<IS-SERVICE>false</IS-SERVICE>`。

### 1.1.2 R2026b 最小 MATLAB/Simulink 集成闭环（Phase 2，2026-12-31，已通过）

环境：MATLAB R2026b Update 3（`26.2.0.3476561 (R2026b)`），Simulink 26.2，AUTOSAR Blockset
26.2，平台 `win64`，`license('test','AUTOSAR_Blockset')` 与 `license('test','Simulink')`
均返回可用。验收使用本机 `matlab -batch`，不直接编辑 `.slx`。

夹具：仓库内合成样例 [samples/dictionary-swc.arxml](../samples/dictionary-swc.arxml)，
由 `target\debug\roxy-arxml.exe --write-sample-domains` 生成。它包含 Application SWC
`/SoftwareComponents/Controller`、5 个端口（含 P/R/PR 和 Client-Server 服务端口）、
`SpeedRunnable`（Init/Timing/DataReceived 事件 + Receive/Send DataAccess）和
`ServiceRunnable`（OperationInvoked 事件 + Read DataAccess）、数据类型映射集
`SpeedMappings` 和 `*_types.sldd` 数据字典支持。

执行命令（临时目录已脱敏为 `<work>`）：

```powershell
roxy-arxml.exe --matlab-probe
roxy-arxml.exe --matlab-import samples\dictionary-swc.arxml <work>\Controller.slx --component /SoftwareComponents/Controller
roxy-arxml.exe --matlab-read <work>\Controller.slx
roxy-arxml.exe --matlab-preview <work>\updated.arxml <work>\Controller.slx
roxy-arxml.exe --matlab-apply <work>\updated.arxml <work>\Controller.slx --token <preview_token> --backup <work>\Controller.before-update.slx
```

结果：

- `--matlab-probe` 返回 `status: ok`，环境为 MATLAB R2026b / Simulink / AUTOSAR Blockset，
  capabilities 列出 `arxml.importer`、`createComponentAsModel`、`updateModel`、
  `updateAUTOSARProperties`、`autosar.api.getAUTOSARProperties`、
  `autosar.api.getSimulinkMapping`、`autosar.api.validateModel`；
- `--matlab-import` 成功创建 `Controller.slx` 和 `Controller_types.sldd`；模型包含 5 个端口、
  2 个设计 Runnable（MATLAB 另生成 `Controller_Init` 初始化包装）、4 个 Event、3 个 DataAccess，
  Simulink 映射正确读出 `SpeedIn`/`SpeedOut` 数据端口和 `SpeedRunnable`/`ServiceRunnable`
  函数映射，`autosar.api.validateModel` 无问题；
- 在 Simulink 模型中手工添加算法块 `Controller/SpeedRunnable_sys/ManualAlgo`（Constant，
  值 `7`）并保存，模拟用户算法实现；
- 将设计 ARXML 中 `CyclicEvent` 的周期从 0.01 s 改为 0.02 s 后，`--matlab-preview` 返回
  `changes: [changed event CyclicEvent: period 0.01 s → 0.02 s]`、`requires_review: false`
  和 `preview_token`，不写模型；
- `--matlab-apply` 校验令牌、先写显式备份 `Controller.before-update.slx`，调用
  `updateModel` 后 `status: ok`：before 状态周期为 0.01 s，after 状态为 0.02 s；更新后再次
  加载模型确认 `ManualAlgo` 块及其值 `7` 仍保留，模型编译与 `autosar.api.validateModel`
  均通过；
- 失败诊断实测：过期/错误令牌返回 `RXB-1032` 且不写备份/不改模型；备份目录不存在返回
  `RXB-1033` 且中止更新；`ROXY_MATLAB` 指向不存在的可执行文件返回 `RXB-0001`，核心 CLI
  仍可离线运行。

结论：Phase 2 的最小“设计 → SWC ARXML → 真实 Simulink 模型 → 手工算法修改 → 读取/预览 →
备份/增量更新且保留算法”闭环在 MATLAB R2026b 上通过。真实依赖已记录为 MATLAB R2026b
Update 3 + Simulink 26.2 + AUTOSAR Blockset 26.2；其他 MATLAB 版本尚未验收。

### 1.1.3 Phase 3 System Description / ECU Extract 仓库级验证（2026-12-31，通过；外部待验收）

此节是仓库内 Schema/严格语义/往返验证，不代替真实 MATLAB、DaVinci 或下游 BSW 工具验收。

夹具：`--write-sample-system` 从 `sample_system_project` 生成（合成矩阵 + 数据字典/SWC/
InternalBehavior + Composition `VehicleComposition`：`ControllerInstance`/`DisplayInstance`
两个原型、5 条 Assembly 连接器、1 条 Delegation；`ControllerInstance` 部署到
`EngineControl`，`DisplayInstance` 部署到 `ClusterDisplay`；同一 `EngineSpeed`
SystemSignal 通过两条 SenderReceiver-Signal 映射扇出到 Controller 发出端口与 Display 接收
端口）。

结果：

- 完整 System Description 和 `EngineControl`/`ClusterDisplay` 目标 ECU Extract 在
  R21-11、R23-11、AUTOSAR 4.3.1 三个 Schema 上通过仓库 XSD 校验；
- `autosar-data-abstraction` strict load 验证通过：无未解析引用、无版本不兼容；
- `EngineControl` Extract 只保留 `DeployController`、`ControllerInstance`、
  `Controller/SpeedOut` 映射及依赖闭包，不包含 `DisplayInstance`/`DeployDisplay`/
  `Display/SpeedIn`/`Display` 组件；`ClusterDisplay` Extract 反之；
- 完整 System Description 和 Extract 经 `--import`/`import::parse_entries` 往返后，恢复
  Composition 原型/连接器、端口、部署、系统映射和 SystemSignal；
- `--signal-impact EngineSpeed` 输出受影响映射 2 条、接口/数据类型、组件 2 个、端口 2 个、
  Composition 1 个和 ECU 2 个。

真实 MATLAB R2026b 已完成完整 System Description/ECU Extract 导入与 `createCompositionAsModel`
验收（见 1.1.7）；Vector/DaVinci/下游 BSW 工具由用户后续按需验收。

### 1.1.4 Phase 4 InternalBehavior / 跨层追溯仓库级验证（2026-12-31，通过；外部待验收）

仓库级验证（不代替真实 MATLAB 同步/下游工具验收）：

- 合成 System Description 在 `Controller` 的 `SpeedRunnable` 上包含同步
  `SYNCHRONOUS-SERVER-CALL-POINT`（`ServiceClient.GetSpeed`，timeout 100 ms）、
  `PARAMETER-ACCESSS`（`SpeedParamIn.Speed` Read，指向 ParameterInterface）；
  组件含 `PER-INSTANCE-MEMORY` `SpeedPim`、`EXPLICIT-INTER-RUNNABLE-VARIABLES` `SpeedIrv`
  （`SpeedRunnable` 写、`ServiceRunnable` 读）、`SWC-SERVICE-DEPENDENCY`
  `SpeedServiceNeed`（service `Diagnostics`）；
- 生成 ARXML 通过 R21-11/R23-11/AUTOSAR 4.3.1 XSD、`autosar-data-abstraction` strict load
  和导出→导入往返，往返后上述对象、类型、timeout/init 值保留；
- 跨层追溯 `cross_layer_trace` 将 `EngineSpeed → EngineStatus/CanPt → SpeedInterface.Speed →
  Controller.SpeedOut → ControllerInstance/SpeedRunnable/WriteSpeed → Controller/SpeedOut_Speed
  → EngineControl` 连成一行，并报告未映射 SystemSignal；
- `SignalImpact` 包含受影响映射、接口/类型、组件/端口/组合、Runnable/DataAccess、
  Simulink 元素和 ECU；`--system-trace`/`--signal-impact` CLI 与原生「SWC 内部行为」「跨层
  追溯」只读页面使用同一模型查询。

真实 MATLAB R2026b 已验收这些扩展行为的导入、模型快照读取和 validateModel（见 1.1.7）；
下游工具对扩展 InternalBehavior 的消费与人工修改冲突合并仍待验收。

### 1.1.5 Phase 5 Pre-Build Validation / CLI / autosave 仓库级验证（2026-12-31，通过）

- 干净合成 System Project 的 `pre_build_validation` 通过（0 Error），退出码 0；
- 故意错误夹具同时破坏数据类型引用、组合连接、部署冲突、ServerCall/ParameterAccess、
  SystemMapping 后，Pre-Build 报告在字典/软件/部署/行为/映射域分别给出 Error 级别、
  对象定位、消息和建议动作，退出码 1，CSV 报告头与行可解析；
- CLI `--prebuild <system.arxml>` 文本模式通过（exit 0），`--prebuild --json --out`
  输出机器可读 JSON；`--benchmark` 输出 import/prebuild/system_export/trace 毫秒耗时 JSON；
- `.raproj.autosave` 原子写入/恢复测试通过：恢复后保留未保存修改、`dirty=true`，
  `--autosave-recover` 可写回原 `.raproj` 并清除草稿；保存工程清除草稿；
- 原生「Pre-Build 校验」页面、JSON 导出动作和 33 页面 draw 回归通过（Phase 6 后为 35 页）。

说明：Pre-Build Validation 通过只表示当前仓库配置下没有阻断 Error，不等于保证下游工具
版本兼容、代码生成、编译或链接成功；真实 MATLAB/System Composer/Vector/DaVinci 兼容矩阵
仍需在目标环境执行并记录。

### 1.1.6 Phase 6 交互式编辑 / 差异 / 图形追溯 / 选择性 MATLAB 同步验证（2026-12-31，仓库级与真实 MATLAB 选择性同步通过）

- 原生表单覆盖 Composition、Prototype、Assembly/Delegation Connector、Deployment、SystemMapping、
  Runnable、Event、DataAccess、ServerCallPoint、ParameterAccess、PerInstanceMemory、
  InterRunnableVariable 和 BSW Service Need：合成 System Project 上全部可构建/渲染并往返，
  修改映射与 Runnable 后可撤销；
- `model::diff::diff_projects` 对合成工程变更报告字典类型移除、组件改动、Runnable 移除和
  映射新增，CSV 头稳定；相同工程无差异；CLI `--diff` 支持文本/JSON/CSV（手工验证）；
- `native::graph` 将选中追溯行投影为 Communication → SystemSignal → 接口/端口 →
  Composition/Prototype → Runnable/DataAccess → Simulink/ECU 节点连线，并标注未映射
  SystemSignal；原生 35 页面（含「图形追溯」「差异视图」）绘制回归通过；
- MATLAB 选择性同步：预览变更生成稳定 ID/冲突标记；`selective_arxml` 在未选变更处保留模型
  快照值（事件周期 20 ms、保留模型独有端口）、移除模型缺失的设计事件；选中全部变更后恢复
  设计值（事件周期 10 ms、移除冲突端口、恢复设计事件）并通过重新解析；原生 Integration 页
  提供「预览更新…」与「选择性应用…」，CLI/Runner/脚本支持 `effective_arxml_path` 与
  `--select`/`--keep-model`。

真实 MATLAB 选择性同步复验（2026-12-31，通过）：

- 环境：MATLAB R2026b Update 3（`26.2.0.3476561 (R2026b)`）+ Simulink 26.2 + AUTOSAR Blockset
  26.2，`license_ok=true`；使用合成 `Controller` SWC，不直接编辑 `.slx`。
- 先把合成设计中的 `CyclicEvent` 周期改为 0.02 s 并增加模型端口 `ExtraOut`，用
  `--matlab-import` 创建 `Controller.slx`。随后用原始设计（周期 0.01 s、无 `ExtraOut`）
  执行 `--matlab-preview`，得到两条变更：`changed event .../CyclicEvent`（非冲突）与
  `removed port .../ExtraOut`（`conflict=true`）。
- 执行 `--matlab-apply ... --select <changed-event-id> --backup <备份.slx>`：响应 `ok`；
  再次预览原始设计只剩 `removed port ExtraOut` 冲突，说明 0.02→0.01 s 周期已应用而冲突
  端口被保留，模型未被全量覆盖；备份文件存在。
- 再执行 `--matlab-apply ... --select <removed-port-id> --backup <备份.slx>`：响应 `ok`；
  再次预览为 0 变更、0 冲突。期间一次由生成顺序/类型引用缺陷导致的更新失败返回 `RXB-1035`
  并按备份恢复模型，修复 domain 解析/写出后上述选择性路径通过。
- 此次验证还修复了 `arxml/domains.rs` 重新读取时字典类型 ID 冲突和 `domain_export.rs`
  Runnable DataAccess 顺序问题，并加入 `domain_arxml_roundtrip_preserves_record_field_types_and_access_order`
  回归测试。

待验收：外部下游工具兼容矩阵（DaVinci 由用户后续自行验收）；这些未执行项不得写成已通过。

### 1.1.7 Phase 7 MATLAB 系统级集成 / 扩展行为 / 属性更新真实验证（2027-01-01，通过）

环境：MATLAB R2026b Update 3（`26.2.0.3476561 (R2026b)`）、Simulink 26.2、AUTOSAR Blockset
26.2、System Composer 26.2；使用 MATLAB MCP 与 `roxy-arxml` Bridge 共同验证，全程不直接编辑
`.slx`。

- **完整 System Description / ECU Extract 导入**：修复 System Mapping/部署 IREF 顺序后，
  `arxml.importer` 接受完整合成系统 ARXML；`EngineControl` ECU Extract 只暴露
  `/SoftwareComponents/Controller` 一个组件，不含 Display/SpeedSensor。
- **扩展 InternalBehavior 真实验证**：
  - 新增 `ParameterInterface`（`SpeedParameterInterface`，`PARAMETER-DATA-PROTOTYPE`）与
    Controller 的 R-Port `SpeedParamIn`；ParameterAccess 指向该 Parameter 接口；
  - 显式 IRV `SpeedIrv` 带有 Read/Write Runnable 访问点（`READ-LOCAL-VARIABLES` /
    `WRITTEN-LOCAL-VARIABLES`），跨 `SpeedRunnable` 写、`ServiceRunnable` 读；
  - `createComponentAsModel` 导入完整 `Controller`（含 ParameterAccess、PIM `SpeedPim`、
    ServiceDependency `SpeedServiceNeed`、显式 IRV 及两个访问点）成功，
    `autosar.api.validateModel` 无错误；`--matlab-read` 返回 ParameterAccess=1、PIM=1、
    ServiceDependency=1、IrvAccess=2、DataAccess=3，数据访问未混入 Parameter/IRV 访问。
  - 发现并修复：ParameterAccess 曾错误指向 Sender/Receiver 的 VariableData；IRV 无
    Read/Write 访问导致仿真验证失败；重新解析字典时类型 ID 冲突；接口元素 ID 跨接口冲突；
    DataAccess 输出顺序不满足 XSD 顺序。均加入仓库回归测试。
- **`createCompositionAsModel` 系统级导入**：
  - 仓库内合成 System Description（2 个原型、6 个连接器、2 个部署和 SystemMapping）在空目录
    通过 `--matlab-import-composition` 创建 `VehicleComposition.slx` 及
    `Controller.slx`/`Display.slx`，共享 `VehicleComposition_types.sldd`；
  - `--matlab-read` 读取组合快照：2 个 ComponentPrototype、6 个 Connector（Assembly/Delegation）、
    2 个 SwcToEcuMapping（EngineControl / ClusterDisplay）和 SystemMapping/Root；
  - 复用目录中已存在的组件模型（先 `--matlab-import` Controller，再导入组合）也能完成；
  - 组合预览对连接器重命名给出 added connector（新名）+ removed connector（旧名，conflict）；
    注意部署/SystemMapping 不再误报 removed；用预览令牌执行 `--matlab-apply` 后响应 `ok`，
    组合模型连接器改为 `SpeedToDisplayRenamed`，再次预览为 0 变更、0 冲突；显式备份文件存在。
  - `EngineControl` ECU Extract 在真实 MATLAB 上成功 `createComponentAsModel` 且验证无错误，
    并以已有 Controller 模型成功 `createCompositionAsModel` 创建单原型组合模型。
- **`updateAUTOSARProperties` 属性更新**：
  - 构造 `SpeedInterface` 的 `IS-SERVICE` 从 false 改为 true 的 ARXML，对 Controller 模型执行
    `--matlab-update-properties ... --root /DataDictionary/Interfaces/SpeedInterface
    --category SenderReceiverInterface` 返回 `ok`、生成备份；回到 MATLAB 用
    `autosar.api.getAUTOSARProperties` 读取 `IsService` 由 0 变为 1。
  - 注：当更新范围同时包含只读 Parameter 数据时 MATLAB 可能抛出只读对象错误；CLI 通过
    `--root`/`--category` 精确指定范围，失败时按备份回滚并返回 `RXB-1035`。
- **范围确认**：用户明确只需 CAN/CAN FD/FlexRay/Ethernet，算法在 Simulink；不新增 LIN 等
  非目标协议，不做 Simulink 不支持的特殊 CompuMethod 或不实现的图形化编辑器；DaVinci 由用户
  后续自测，性能优化延后。

### 1.2 Vector 工具验收

环境：Vector CANoe 12.0 SP2（64 位）、Vector AUTOSAR Explorer 2.1、
Vector FIBEX Explorer 3.3。

| 夹具 | 工具与入口 | 结果 |
|---|---|---|
| `samples/flexray-demo.arxml`（AUTOSAR 4.3.1） | CANoe COM `Databases.Add` | **通过**：数据库名 `FlexBus`，`dbs=1` |
| 同上 | AUTOSAR Explorer | **通过**：System 树、Communication Matrix、Schedule Table（slot 10）、PDUs、Signals 均可展开 |
| 同上 | AUTOSAR 4.3.1 XSD | **通过**：0 errors |
| `samples/flexray-demo.xml`（FIBEX 3.1.0） | Vector FIBEX Explorer `FbxConsistencyChecker` | **通过**：0 errors / 0 warnings |
| 同上 | CANoe COM `Databases.Add` | **失败**：`E_FAIL`；GUI 导入已通过，见 1.4 |

> 说明：早期用于 Vector 工具验收的两个样例（`autosar-explorer-template.arxml` 和
> `ref-flexray-431.arxml`）是 Vector 工具生成的文件，已从仓库移除；仓库中的样例均为本工具
> 生成或手写合成。

结论：

- **ARXML 4.3.1 已可用于 CANoe**，`CHANNEL-NAME` 必须写 `CHANNEL-A`/`CHANNEL-B`，写成 `A`/`B`
  时 AUTOSAR Explorer 会抛 `Index was out of range`；
- **FIBEX 3.1 可通过 CANoe GUI 导入**（`Database → Add`），不需要 FIBEX 2.0 输出模式；
  COM `Databases.Add` 仍返回 `E_FAIL`，GUI 路径见 1.4；
- CANoe GUI 实际读信号已通过，见 1.3。

### 1.3 CANoe GUI 读信号（2026-11-10，已通过）

环境：CANoe 12.0.101（64 位），FlexRay **Simulated Bus**（无 VN 硬件），Windows 11。

夹具由测试期导出逻辑生成并导出为 AUTOSAR 4.3.1（`PAYLOAD-LENGTH-STATIC = 8`，
即 16 字节静态载荷）：

| 帧 | slot | 通道 | base cycle / repetition | 信号 |
|---|---|---|---|---|
| `EvenFrame` | 10 | A | 0 / 2 | `EvenCounter` |
| `OddFrame` | 10 | A | 1 / 2 | `OddCounter` |
| `AOnlyFrame` | 12 | A | 0 / 1 | `OnlyOnA` |
| `BOnlyFrame` | 12 | B | 0 / 1 | `OnlyOnB` |
| `DynFrame` | 110 | A | 0 / 1（Message ID 7） | `DynCounter` |

静态帧长必须与通道簇的 `PAYLOAD-LENGTH-STATIC` 一致：模拟通道沿用 CANoe 示例簇的 16 字节，
用 32 字节帧时 CANoe 报 `Frame uses wrong payload length` 并拒绝注册。

方法：复制 CANoe 自带 `FlexRay/InCycleMuxDemo` 配置，加入上述 ARXML；新建 `FlexSender`
网络节点并写入 CAPL（`frFrame` 声明、`frSetSendFrame` 注册静态/动态帧、`frUpdateStatFrame`
在 `on frStartCycle` 提交静态帧、`frOutputDynFrame` 发送动态帧），启动测量后在 Trace 与
Graphics 读取。

结果：

- `EvenFrame_Ch_A` 出现在 cycle 28，`OddFrame_Ch_A` 出现在 cycle 27：同一 slot 10、同一 A
  通道，按 base cycle/repetition 交替，**cycle multiplexing 正确**；
- `AOnlyFrame_Ch_A` 与 `BOnlyFrame_Ch_B` 同处 slot 12，分别出现在 **FR A / FR B**；
- `DynFrame_Ch_A` 出现在 slot 110（动态段）；
- Graphics 中 EvenCounter / OddCounter / OnlyOnA / OnlyOnB / DynCounter 均为递增锯齿波，
  信号值可被 CANoe 正确解码。

![CANoe Trace 与 Graphics](images/canoe-flexray-trace.png)

结论：ARXML 4.3.1 的 FlexRay 调度、A/B 通道和信号编码已能在 CANoe GUI 中实际读出；
读信号验收通过。FIBEX 的 GUI 导入见 1.4。

### 1.4 FIBEX 3.1 GUI 导入（2026-11-10，已通过）

环境：CANoe 12.0.101（64 位），FlexRay **Simulated Bus**。

夹具：同一矩阵经 `导出 → FIBEX` 生成的 FIBEX 3.1.0（`PAYLOAD-LENGTH-STATIC = 8`，
5 个帧）：`EvenFrame`/`OddFrame`（slot 10，A，base 0/1，rep 2）、`AOnlyFrame`（slot 12，A）、
`BOnlyFrame`（slot 12，B）、`DynFrame`（slot 110，A，动态段）。

方法：CANoe `File → New` 新建空配置，`Database → Add...` 选择该 `.xml`；双击数据库节点打开
FIBEX Explorer；随后启动测量。

结果：

- 添加数据库时**没有报错或警告**；FIBEX Explorer 的 `Cluster's Frames (5)` 列出全部 5 帧，
  slot、base cycle、repetition、A/B 通道、Transmitter/Receiver 与 16 字节长度均正确：
  ![FIBEX Explorer 的 5 个帧](images/fibex-explorer-frames.png)
- 静态调度网格里 `EvenFrame` 落在 cycle 0/2/4…、`OddFrame` 落在 cycle 1/3/5…，同一个 slot 10
  的 cycle multiplexing 与 ARXML 一致：
  ![FIBEX 调度中的 cycle multiplexing](images/fibex-explorer-schedule.png)
- 空配置启动测量成功，Write 窗口只有 `01-0003 FlexRay 1 simulated bus with 10 MBPS` 和
  周期事件，没有数据库加载错误：
  ![CANoe 启动 FIBEX 数据库的模拟测量](images/canoe-fibex-measurement.png)
- 配置里没有发送节点，所以总线上没有业务帧(Trace 只有 Cycle Start)，这是预期结果——本项
  只验收导入与加载，不重复 1.3 的读信号。
- 同一文件的 COM `Databases.Add` 仍返回 `E_FAIL`；GUI 导入成功，因此**不需要**增加
  FIBEX 2.0 输出模式。

## 2. DaVinci 验收夹具

本机没有 DaVinci Configurator。夹具由内置示例矩阵生成（6 ECU、4 网络、13 帧、20 PDU、
55 信号，含 Container、Multiplexed、SecOC、SoAd、SOME/IP 服务实例、两个 Ethernet VLAN
和一条跨总线网关路由），默认生成在仓库外的 `roxy-arxml-davinci-acceptance` 目录，不进入
版本库。

| 文件 | 覆盖内容 | 导入后的检查点 |
|---|---|---|
| `VehiclePlatformClusterDisplayExtract_Matrix.arxml` | 跨 CanBd/CanPt/EthBackbone 三总线的 ECU Extract | ECU、3 个网络、帧/PDU/信号、以太网 VLAN/SoAd/SocketAddress、以它为网关的路由表 |
| `VehiclePlatformEngineControlExtract_Matrix.arxml` | CanPt/CAN FD 成员的 ECU Extract | CAN 与 CAN FD 帧、信号组、量程/单位 |
| `VehiclePlatformTransmissionControlExtract_Matrix.arxml` | CanPt/CanFd 成员的 ECU Extract | SecOC payload 帧的应用信号、CAN FD 帧标志 |
| `VehiclePlatform_ClusterDisplay_CanPt.dbc` | 单 ECU 单网络 DBC | Com/CanIf 报文、信号、周期、`GenMsgCycleTime` |
| `VehiclePlatform_ClusterDisplay_CanBd.dbc` | 单 ECU 单网络 DBC（含 Multiplexed 报文） | 多路复用报文按普通报文导入时的表现 |
| `VehiclePlatform_TransmissionControl_CanFd.dbc` | 单 ECU CAN FD DBC（SecOC payload） | 仅应用信号，无认证/新鲜度字段（预期，`RXA-3404`） |
| `VehiclePlatform_CanPt.dbc` / `VehiclePlatform_CanBd.dbc` | 整网 DBC | 全部报文与节点表 |
| `VehiclePlatform_Sample_Matrix.arxml` | 完整矩阵 ARXML（参考） | 一般不由 DaVinci 直接消费；用于对照 Extract 是否只裁掉了无关内容 |

## 3. 生成命令

在仓库根目录执行当前 CLI：

```powershell
target\release\roxy-arxml.exe --write-sample-matrix <夹具目录>\VehiclePlatform_Sample_Matrix.arxml
target\release\roxy-arxml.exe --export-dbc <夹具目录>\VehiclePlatform_CanPt.dbc --network CanPt <夹具目录>\VehiclePlatform_Sample_Matrix.arxml
target\release\roxy-arxml.exe --write-sample-system <夹具目录>\System.arxml
target\release\roxy-arxml.exe --export-ecu-system <夹具目录>\Engine_SystemExtract.arxml --ecu EngineControl <夹具目录>\System.arxml
```

当前发布程序提供原生窗口和 CLI；通信子集 ECU Extract、单 ECU DBC 可在原生窗口或现有导出
测试生成；完整软件+通信 System Description/ECU Extract 使用 `--export-system`/
`--export-ecu-system` 或命令面板「导出完整 System Description ARXML」。示例数据与对象 ID
以测试夹具为准。完整 CLI/CI 工程入口已按 [PLAN.md](PLAN.md) Phase 5 实现（`--prebuild` 等），
Phase 6 又补充 `--diff` 与选择性 MATLAB 同步；真实外部工具验收仍以本文件记录为准。

已知会被阻断的组合，不要当缺陷记录：任一帧携带 Short/Long header 的 ContainerIPdu 时，
整网 DBC 不写出（`RXA-3402`；示例的 CanFd 含 SensorContainer，因此整网 CanFd DBC 被阻断，
单 ECU CanFd DBC 选用 TransmissionControl 规避）；SecOC 结构不进 DBC（`RXA-3404`）。

## 4. 验收步骤

1. 记录环境：DaVinci Configurator 版本、支持的 AUTOSAR 模式版本、导入入口
   （工程向导 / DBC 导入 / ECU Extract 导入）。
2. 导入 ECU Extract ARXML。检查：ECU 名称、网络与 VLAN、帧与 PDU 数量、信号布局
   （起始位/字节序/factor/offset/单位/量程）、信号组、SoAd SocketAddress 与连接
   bundle、SOME/IP 服务实例是否出现。记录导入器报错与警告。
3. 导入单 ECU DBC。检查：报文、信号、周期、值表、扩展帧；确认 DaVinci 接受的
   DBC 方言（`VFrameFormat`、`SIG_VALTYPE_` 等）。
4. 对照完整 matrix ARXML，确认 Extract 只裁掉了与目标 ECU 无关的内容。
5. 把结果填入下表，并据此更新 [PLAN.md](PLAN.md) 的 G4 状态和结论。

## 5. 预期诊断与已知限制

- matrix ARXML 文件头默认声明 `AUTOSAR_00050.xsd`（AUTOSAR R21-11）；Export Preview 的
  `Schema` 还可切换 `AUTOSAR_00052.xsd`（R23-11）和 `AUTOSAR_00044.xsd`（AUTOSAR 4.3.1）。
  三者都通过 XSD 校验；4.3.1 的 FlexRay 矩阵已通过 CANoe 导入（见 1.2）。DaVinci 若要求
  其他模式版本，再扩展 G4 的 schema 选项。
- SOME/IP 服务实例部署与网关路由不写入 matrix ARXML（`RXA-3320`/`RXA-3319`），
  导入 DaVinci 时这两类按预期缺失。
- 非信号根 PDU 的周期不写入 ARXML（`RXA-3321`）；`I-SIGNAL-I-PDU-GROUP` 只列
  ISignalIPdu（`RXA-3322`）。
- SecOC 的密钥、CryptoServiceMapping 与认证算法不在矩阵模型内，由 BSW/SecOC 配置提供。

## 6. 结果记录

| 日期 | DaVinci 版本 | 夹具 | 结果 | 缺口与后续 |
|---|---|---|---|---|
|  |  |  |  |  |

## 7. 结论回写

- 全部夹具导入通过：G4 标为“已完成”，并在 [PLAN.md](PLAN.md) 记录 DaVinci 版本和
  AUTOSAR 模式版本。
- 只有部分通过：把失败项按“矩阵表达 / 导出 schema / DaVinci 方言”分类，回到 G5 或
  G4 的 schema 选项。
- 需要 R23-11：在 Export Preview 的 `Schema` 选择 R23-11；目标工具要求其他模式时再扩展选项。

## 8. 新定位下的待验收项（尚未执行/部分执行）

以下能力尚无完整验收结果；实现后必须用真实工具补记录，不得用合成 XML 或 XSD 通过代替
真实导入/同步验收：

- **Phase 1 数据字典/SWC ARXML**：合成样例已在 MATLAB R2026b 通过
  `arxml.importer`/`createComponentAsModel`（见 1.1.2）；手工 ADT/IDT、固定数组/record、
  独立接口、SWC Type/Port 在 System Composer 和下游 BSW 工具中的导入、重开与往返仍未全部
  验收，Vector/DaVinci 对 domain writer 也未验收。
- **Phase 2 MATLAB / Simulink Bridge**：MATLAB R2026b Update 3 的最小闭环、选择性同步与
  系统级 `createCompositionAsModel`/`updateAUTOSARProperties` 已通过（见 1.1.2、1.1.6、1.1.7）；
  跨 MATLAB 版本/许可证差异未执行（当前以 R2026b Update 3 + Blockset/System Composer 26.2
  为验收环境）。
- **Phase 3 完整 System Description / ECU Extract**：合成组合/部署/映射系统及目标 ECU
  Extract 已通过仓库级 3 Schema XSD、严格语义和往返测试（见 1.1.3）；完整 System
  Description/ECU Extract 与 `createCompositionAsModel` 已在 MATLAB R2026b 验收（见 1.1.7）；
  Vector 与 DaVinci/下游 BSW 工具对完整 System Extract 的导入、对象过滤和依赖完整性仍未
  验收（DaVinci 由用户后续自测）。
- **Phase 4 InternalBehavior/增量同步/影响分析**：扩展 InternalBehavior（ServerCallPoint/
  PIM/IRV/ParameterAccess/BSW Service Need）、跨层追溯和 SignalImpact 已通过仓库级
  Schema/语义/往返/查询测试（见 1.1.4）；交互式行为编辑器、差异/图形追溯、选择性同步以及
  扩展 InternalBehavior 的真实 MATLAB 导入/验证/快照读取已通过（见 1.1.6、1.1.7）。
- **Phase 5 Pre-Build Validation**：统一校验、分级、对象定位/建议动作、文本/JSON/CSV 和
  稳定退出码已通过仓库级夹具测试（见 1.1.5）；真实下游工具兼容矩阵、双视口/明暗回归和
  更大规模性能基准仍待验收；通过校验不等于保证代码生成/编译成功。
- **Phase 6/7 交互式编辑/差异/图形追溯/选择性同步/系统级 MATLAB 集成**：仓库级验证与真实
  MATLAB R2026b 选择性同步、`createCompositionAsModel` 系统级同步、扩展 InternalBehavior
  和 `updateAUTOSARProperties` 已通过（见 1.1.6、1.1.7）；跨 MATLAB 版本与外部下游工具
  兼容矩阵未执行，DaVinci 由用户后续自测；不做复杂图形化架构编辑器或 LIN 等其他协议。
