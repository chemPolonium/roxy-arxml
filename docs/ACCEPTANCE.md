# MATLAB / DaVinci / Vector 验收

本文件记录当前工具输出（Interface ARXML、matrix ARXML、通信子集 ECU Extract、DBC、FIBEX）
在 MATLAB System Composer、DaVinci Configurator 和 Vector 工具（CANoe、AUTOSAR Explorer、
FIBEX Explorer）的验收步骤与结果。目标、范围与进度见 [PLAN.md](PLAN.md)。

> **范围说明**：下面的已有记录只覆盖当前通信矩阵/接口材料能力；新定位中的独立数据字典、
> SWC/组合、系统映射、InternalBehavior、完整 System Description/ECU Extract、MATLAB
> Bridge 和 Pre-Build Validation 尚未在这里验收，待实现后按计划补充具体版本、步骤和结果。
> 未执行的项目不能写成已经通过。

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

夹具由工具通过 HTTP API 现场生成并导出为 AUTOSAR 4.3.1（`PAYLOAD-LENGTH-STATIC = 8`，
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
```

当前发布程序已移除旧 Axum HTTP 服务；ECU Extract 和单 ECU DBC 请在原生窗口的 `概览` /
`导出` 面板生成，或复用 `src/server/` 测试期契约夹具和现有导出测试。旧版
`POST /api/matrix/save-ecu` / `POST /api/export-dbc-ecu` 的步骤只作为历史接口约定保留，
不再要求启动 HTTP 服务；示例数据与对象 ID 以测试夹具为准。新增的 CLI/CI 工程入口列入
[PLAN.md](PLAN.md) Phase 5，尚未实现。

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

## 8. 新定位下的待验收项（尚未执行）

以下能力目前只是 [PLAN.md](PLAN.md) 的规划，尚无验收结果；实现后必须用真实工具补记录，
不得用合成 XML 或 XSD 通过代替真实导入/同步验收：

- **Phase 1 数据字典/SWC ARXML**：手工 ADT/IDT、固定数组/record、独立接口、SWC Type/Port
  在 MATLAB/System Composer 和下游 BSW 工具中的导入、重开与往返。
- **Phase 2 MATLAB / Simulink Bridge**：按具体 MATLAB + AUTOSAR Blockset 版本验证
  `arxml.importer`、`createComponentAsModel`、`createCompositionAsModel`、`updateModel`、
  `updateAUTOSARProperties`、`autosar.api.getAUTOSARProperties`、
  `autosar.api.getSimulinkMapping`、`autosar.api.validateModel`；验证模型修订/算法保护/失败
  回滚。
- **Phase 3 完整 System Description / ECU Extract**：包含 SWC/Composition/Deployment/系统
  映射的 ECU Extract 在 DaVinci/下游 BSW 工具中的导入与对象过滤。
- **Phase 4 InternalBehavior/增量同步/影响分析**：真实 Simulink 模型往返和跨领域影响报告。
- **Phase 5 Pre-Build Validation**：统一校验覆盖范围、Error/Warning/Info/Needs Review
  分级和下游工具兼容性；通过校验不等于保证代码生成/编译成功。
