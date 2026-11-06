# 目标、范围与进度

本文件是项目唯一的“目标与状态”来源。此前分散的定位、路线图、能力边界、进度和验收文档
已合并到本文件与 [ACCEPTANCE.md](ACCEPTANCE.md)。功能、页面操作、API 和诊断码见
[README](../README.md)。

工作项统一用 **G1–G8** 编号，不再使用能力分层和阶段两套编号。状态只用五种：
**已完成 / 部分完成 / 进行中 / 未开始 / 待确认**。

## 1. 定位

Roxy ARXML 是 **AUTOSAR Classic 的整车通信矩阵主数据工作台**：在工具内维护 CAN、CAN FD
和车载以太网通信，导入供应商 ARXML/DBC，按规则生成 MATLAB System Composer 端口绑定所需的
Interface，并按网络输出 DBC、按范围输出 matrix ARXML。

- **本工具负责**：通信矩阵、SoAd/SOME/IP、PDU 级网关、供应商合并、DBC、matrix ARXML、
  ECU Extract、Interface ARXML。
- **System Composer 负责**：SWC、组件、端口、端口绑定、软件架构和内部行为。
- **DaVinci Configurator 负责**：BSW/RTE/ECUC 配置、ECU 代码生成、编译与烧写。

工作原则：

- **主数据优先**：供应商 ARXML/DBC 是输入和对照，不直接覆盖已确认的矩阵主数据。
- **不臆造数据**：模型没有的字段不自动补值；不能携带的内容写进报告，而不是静默丢失。
- **源文件只读**：导入不修改 OEM/供应商文件；Save/Export 都生成新文件。

## 2. 交付链

```text
本工具（通信矩阵 + Interface ARXML + DBC / ECU Extract）
  → System Composer（SWC、组件、端口、绑定）
  → Simulink ARXML + C 代码
  → DaVinci Configurator（BSW / RTE / ECUC / ECU 代码）
```

本工具的输出边界止于 **Interface ARXML、matrix ARXML/DBC 和 ECU Extract**。SWC、端口与
绑定在 System Composer 完成；RTE/BSW/ECUC、代码生成和 ECU 集成由 DaVinci 及后续工具链完成。

## 3. 范围

### 范围内

- **通信矩阵**：CAN/CAN FD/Ethernet、Network/ECU、Frame/PDU/Signal、Signal Group、
  ContainerIPdu、Multiplexed I-PDU、Secured I-PDU、VLAN/PHY/MAC、SoAd/SocketAddress/
  IPv4/Connection Bundle/PDU 路由、SOME/IP 服务实例、PDU 级网关路由。
- **供应商输入与变更**：ARXML/DBC 导入与追加、按对象名/路径合并、对象级对比、选择性合并、
  供应商来源与指纹、基线差异。
- **接口材料**：Sender-Receiver Interface、Client-Server Interface（SOME/IP method 和
  field getter/setter）、Data Element、ADT/IDT、DATA-TYPE-MAP、基础类型、单位、
  CompuMethod、数据约束、命名和映射规则。
- **交付物**：按网络/ECU 导出 DBC、matrix ARXML、ECU Extract、Interface ARXML、
  ECU port map、traceability 和差异 CSV。
- **诊断**：导入、生成、校验、矩阵写出和 DBC 写出都有报告；未携带的字段必须出现在报告中。

### 范围外

- SWC、组件、端口、内部行为和端口绑定：全部由 System Composer 定义。
- ECUC、BSW、OS、RTE 配置和 ECU 代码：全部由 DaVinci 根据 Simulink ARXML + C 代码生成。
- 编译、烧写、HIL。
- 需求管理、E/E 架构、线束、几何布置和硬件设计。
- TSN/gPTP、交换机拓扑、VLAN QoS：除非确认 DaVinci/ECU 代码生成需要，否则暂缓。
- 超出 System Composer 能力的结构化/序列化接口类型：在确认可消费之前不导出。
- 修改源文件：导入文件只读，Save/Export 都生成新文件。

### 完成标准

一份整车通信矩阵应能在不手工编辑输出文件的情况下闭环：

1. 在工具内建立矩阵，或导入既有矩阵继续编辑；
2. 导入供应商 DBC/ARXML，合并片段并保留来源；
3. 检查/修改通信关系和编码；
4. 生成接口、类型和 ECU 端口映射；
5. 校验并解释所有缺口；
6. 按网络输出 DBC，输出 matrix ARXML 和 Interface ARXML；
7. 在 System Composer 导入 Interface，定义 SWC、端口和绑定；
8. System Composer 导出 Simulink ARXML + C 代码，与矩阵一起交给 DaVinci；
9. 保存工程、重开、追加文件并对比基线，结果可重复。

## 4. 目标清单

| 编号 | 目标 | 状态 | 内容与边界 | 下一步 / 验收 |
|---|---|---|---|---|
| **G1** | 通信矩阵主数据 | **已完成** | CAN/CAN FD/Ethernet、Frame/PDU/Signal、Container/Multiplexed/SecOC、SoAd、SOME/IP 服务实例、PDU 级网关、供应商导入/对比/合并、DBC 导出、matrix ARXML、ECU Extract/ECU DBC。SOME/IP 部署和网关路由不写 matrix ARXML（`RXA-3319`/`RXA-3320`），留在工程、CSV 和 interface 导出。 | 用真实供应商语料回归；E2E/NM、信号级网关放到 G5。 |
| **G2** | System Composer 接口材料 | **已完成** | Sender-Receiver 与 Client-Server Interface、ADT/IDT/DATA-TYPE-MAP、Unit/线性 CompuMethod/Range、命名规则、手工修改保留、ECU port map、traceability、interface drift、SWC 端口对比、baseline。 | MATLAB R2025b 已导入 14 个 DataInterface 和 2 个 ServiceInterface；C/S 参数当前只支持 primitive 标量。 |
| **G3** | 结构化类型与枚举保真 | **进行中** | 固定长度数组、record/Bus、枚举/值表、C/S 参数数组/record/多参数、async operation、field notifier。 | 目前只完成 R2025b XSD 核对，导出仍是 primitive 标量。下一步：提取 XSD 结构、写 V1–V4 夹具、跑 MATLAB 批处理，决定开放范围。 |
| **G4** | DaVinci 交付验收 | **部分完成** | matrix ARXML 的 XSD/DaVinci 导入、ECU Extract、ECU DBC、导出 schema 版本选项。 | 本机无 DaVinci；MATLAB XSD 已通过。按 [ACCEPTANCE.md](ACCEPTANCE.md) 在目标环境执行并回填结果；schema 选项未开始。 |
| **G5** | 矩阵完整性补齐 | **未开始** | E2E Profile/NM-PNC 声明、信号级网关（转发改名/缩放）、gateway/PduR、SOME/IP SD 部署写回、SecOC/E2E/NM 的标准表达、AUTOSAR schema/版本校验。 | 按 DaVinci/ECU 代码生成的实际需要排序；先确认哪些是 DaVinci 必需项。 |
| **G6** | 供应商与变更 | **部分完成** | 供应商版本/指纹、对象级对比、选择性合并、冲突预检已完成；字段级合并、三方合并、大矩阵性能、按网络/供应商导出与来源/基线待补。 | 用真实 Vector/CANoe 语料回归；字段级/三方合并和大矩阵放到 G6/G7。 |
| **G7** | 工程化与质量 | **部分完成** | 工程文件保存/打开/自动保存、CLI/CI、真实语料、大矩阵性能/确定性/恢复、UI 回归、文档同步。 | **工程文件尚未暴露**：`project.rs` 有保存/加载，但 Web/CLI 无入口；当前 309 测试通过、`tsc` 通过；UI 双视口/明暗回归待做。优先补工程持久化。 |
| **G8** | 条件能力 | **待确认** | LIN/FlexRay（LDF、调度表、PID/checksum）、以太网高级（一帧多 PDU、多播/SD、VLAN PCP/QoS、TSN/gPTP、交换机拓扑）、SOME/IP 完整传输部署。 | 只在明确项目需求且与 DaVinci/ECU 代码生成相关时启动；启动前先确认范围。 |

## 5. 当前状态

- **版本**：`v0.2.0`，tag 指向当前 HEAD（2026-11-03，ae19b39）；自 2026-10-18 起共 56 个提交。
  Cargo 和 web 版本均为 `0.2.0`。
- **验证**：本次复跑 `cargo test --all-targets` **309 passed / 0 failed**；`npx tsc --noEmit`
  通过；文档记录 `vite build` 通过。
- **工作区**：`v0.2.0` 之后还有未提交工作，包括 G3/G4/G7 的在途改动、3 个新 API
  （`/api/swc/compare`、`/api/matrix/save-ecu`、`/api/export-dbc-ecu`）、SWC 对比前端面板
  和本次文档整合。提交前需一并纳入未跟踪的新文件。
- **已完成**：G1、G2。
- **部分完成**：G4（本机部分）、G6（对象级对比/合并）、G7。
- **进行中**：G3 数组/record 实验；G4 DaVinci 外部验收；G7 工程持久化和 UI 回归。
- **未开始**：G5。
- **待确认**：G8。

## 6. 验收状态

- **MATLAB R2025b**（AUTOSAR Blockset 25.2、System Composer 25.2）：Interface ARXML 导入得到
  14 个 DataInterface 和 2 个 ServiceInterface；`CameraService/GetCameraStatus` 的 IN 参数
  `ObjectCount`、`CameraService` 的 field getter/setter、`VehicleSpeedService` 的 OUT 参数
  `EngineSpeed` 均保留；ECU port map 同步列出 Server/Client 端口。
- **matrix ARXML**：`arxml.importer` + `updateArchitecturalData` 导入含 CAN/CAN FD、Ethernet
  VLAN、Container/Multiplexed/Secured PDU、SoAd、SecOC props 和网关帧的文件，无 XSD 错误，
  无自动/手动工作区更改。
- **DaVinci Configurator**：尚未验收；夹具和步骤见 [ACCEPTANCE.md](ACCEPTANCE.md)。
- **R23-11 限制**：SystemTemplate 没有可移植的 SOME/IP service instance 部署和 gateway-route
  元素；二者保留在工程、CSV、interface 导出和报告中（`RXA-3319`、`RXA-3320`）。
- **预期诊断**：matrix ARXML 可能出现 `RXA-3319/3320/3321/3322`；DBC 可能出现 `RXA-3402/3404`。

## 7. 排序原则与下一步

排序只看两条：

1. **System Composer 能直接消费的接口材料先做**：Interface、Data Element、ValueType、Unit、
   Range、Data Type Map 优先。
2. **System Composer 做不了、但 DaVinci 生成 ECU 代码强相关的矩阵信息保留**：不生成伪接口，
   留在矩阵/DBC/matrix ARXML。

两条都不强相关的配置先搁置。

下一步顺序：

1. **提交当前工作**：v0.2.0 之后的未提交改动、未跟踪的 `swc_diff.rs`/`glossary.ts`/新文档和
   `web/dist` 新资源一起提交；清理 `slprj/` 并加入 `.gitignore`。
2. **补工程持久化**（G7）：把 `.roxyproj` 的保存/打开（最好加自动保存）接到 UI/CLI，或者
   修改文档，明确当前是会话态。这是文档与实现差距最大的一项。
3. **执行 DaVinci 验收**（G4）：按 [ACCEPTANCE.md](ACCEPTANCE.md) 在装有 DaVinci 的环境
   导入 ECU Extract/ECU DBC，回填结果。
4. **完成数组/record 实验**（G3）：确定 MATLAB 能稳定消费的映射后，再决定是否开放导出。
5. **启动 G5**：按 DaVinci 需要选择 E2E/NM、信号级网关、SOME/IP SD 写回、schema 版本选项。
6. **质量收口**（G6/G7）：真实语料、大矩阵性能、UI 双视口/明暗回归、字段级/三方合并。

## 8. 风险与文档-实现差异

- **工程文件没有入口**：`src/project.rs` 已到 `FORMAT_VERSION = 6`，能保存规则、接口模型、
  基线、供应商记录和布局，但 `src/main.rs:9` 明确写着 project-file operations 尚未暴露，
  HTTP 路由（`src/server/mod.rs:90`）也没有 project 端点。结果是服务进程重启后，矩阵编辑、
  规则、接口模型、基线和供应商记录都会丢失；README 中“随工程文件保存”的说法和本文件
  完成标准第 9 条目前只在测试路径成立。
- **E2E/NM 尚未实现**：此前的边界文档把 E2E/NM 视为应保留在矩阵中的声明，但代码中
  E2E/NM/PNC 的匹配数为 0；这是 G5 的内容，不是当前能力。
- **数组/record 未定**：G3 未完成前，结构化类型仍是 primitive 标量；C/S 参数也只支持
  primitive。
- **DaVinci 是外部依赖**：本机没有 DaVinci，G4 无法在仓库内闭环。
- **未提交工作风险**：`src/arxml/swc_diff.rs`、`web/src/glossary.ts`、`web/dist` 新资源和
  新文档如果漏提交，干净检出会编译/构建失败。
- **UI 与大矩阵**：双视口/明暗回归未做；大矩阵性能尚未建立基准。

## 9. 非目标

- 不生成 SWC、组件、端口或端口绑定：全部由 System Composer 定义。
- 不生成 ECUC、BSW、OS、RTE 配置或 ECU 代码：由 DaVinci 根据 Simulink ARXML + C 代码生成。
- 不编译、不烧写、不做 HIL。
- 不做需求管理、E/E 架构、线束、几何布置。
- 不为“功能齐全”提前实现 TSN、交换机或完整 SOME/IP SD。

## 10. 相关文档

- [README](../README.md)：功能、页面操作、构建运行、HTTP API、诊断码。
- [ACCEPTANCE.md](ACCEPTANCE.md)：MATLAB R2025b 验证记录、DaVinci 夹具与验收步骤。
- [AUTOSAR.md](../AUTOSAR.md)：AUTOSAR 通信模型的数据字典参考。
