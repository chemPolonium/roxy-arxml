# System Composer / Simulink 能力边界

本工具的输出止于“接口绑定材料”。是否能写、先写什么，取决于对应元素在 System Composer / Simulink（含 AUTOSAR Blockset）里有没有明确、可消费的对应物。**有直接对应物的先做；没有对应物的留在通信矩阵/DBC/ARXML，不强行塞进 Interface 模型。**

本文按能力类别判断，不绑定某一个 MATLAB 版本。项目实际使用的 System Composer / AUTOSAR Blockset 版本和 license 仍需在验收时确认。

## 能力分层

| 层级 | 含义 | 处理原则 |
|---|---|---|
| P0 · 直接对应 | System Composer / Simulink 有明确元素，导入后可直接建端口/连线或用 AUTOSAR Blockset 映射 | 生成并导出 |
| P1 · 可表达，按需 | System Composer 能表达，但需要额外模型和验证成本 | 有项目需求时再启动 |
| P2 · 无架构对应物 | 属于通信/部署/BSW 配置，System Composer 架构层没有直接元素 | 留在矩阵/DBC/ARXML，不进 Interface 导出 |
| P3 · 下游工具职责 | SWC、RTE、BSW/ECUC、代码生成 | 不由本工具承担 |

## AUTOSAR 元素映射

| AUTOSAR 元素 | System Composer / Simulink 对应 | 层级 | 处理方式 |
|---|---|---|---|
| `SENDER-RECEIVER-INTERFACE` | 数据接口（Data Interface） | P0 | 生成并导出 |
| `VARIABLE-DATA-PROTOTYPE`（数据元素） | 数据接口中的数据元素 | P0 | 生成并导出 |
| 原始数值 `APPLICATION-DATA-TYPE` | `ValueType` / 数据元素类型，带 Type、Dimensions、Units、Minimum、Maximum、Complexity | P0 | 每个数据元素生成独立的 primitive 类型 |
| `IMPLEMENTATION-DATA-TYPE` + `SW-BASE-TYPE` | Simulink 存储类型 / 数据类型定义 | P0 | 生成实现类型和 `DATA-TYPE-MAP` |
| `DATA-TYPE-MAP` | AUTOSAR 数据类型映射（AUTOSAR Blockset 数据字典） | P0 | 生成映射集 |
| Unit + linear `COMPU-METHOD` | 数据元素的 Unit、Scale（物理量到原始值） | P0 | 生成单位和线性缩放 |
| `COMPU-METHOD` 文本表 | 枚举/文本值；System Composer 侧按枚举或值表消费 | P0/P1 | 生成 TEXTTABLE 类型，枚举映射按目标版本确认 |
| `DATA-CONSTR` 物理范围 | 数据元素 Minimum / Maximum | P0 | 生成物理范围 |
| ECU Tx/Rx 与 Server/Client 端口集合 | System Composer 组件端口清单的输入 | P0 | 输出 ECU port map / CSV，含 Sender-Receiver 与服务端口；不在本工具建端口 |
| 外部 interface ARXML | System Composer 当前数据字典的 Interface/ValueType | P0 | 做 drift 对比，不回写外部文件 |
| `CLIENT-SERVER-INTERFACE` / operation / argument | System Composer 服务接口（Service Interface）及 client/server 端口函数 | P0/P1 | SOME/IP method 和 field getter/setter 导出为 operation，参数类型引用信号生成的 ApplicationDataType |
| 数组/矩阵数据元素 | 数据元素的 Dimensions，或 Simulink 数组/总线 | P1 | System Composer 可表达；本工具保持 primitive 标量 |
| `RECORD` / 结构化应用类型 | 复合数据接口、Simulink Bus | P1 | 超出当前接口绑定范围，按需评估 |
| `SYSTEM-SIGNAL` / `I-SIGNAL` | 无直接架构元素；是生成数据元素的来源 | P2 | 留在通信矩阵 |
| `FRAME` / `PDU` / `PDU-TO-FRAME-MAPPING` | 无直接架构元素；属于通信/部署 | P2 | 留在矩阵和 DBC/ARXML |
| CAN ID、周期、VLAN、PHY、MAC | 无直接架构元素 | P2 | 留在矩阵/DBC/ARXML |
| `CONTAINER-I-PDU` / `MULTIPLEXED-I-PDU` / `SECURED-I-PDU` 的线格式 | 无直接接口元素；只把其中信号转成数据元素 | P2 | 容器/多路复用/SecOC 结构不写进 Interface 模型 |
| 网关路由（网关 ECU、源/目标网络和 PDU） | 转发行为由组件/SWC 实现，架构层没有网关路由元素 | P2 | 留在矩阵、Gateways CSV 和导出预览 |
| SoAd `SOCKET-ADDRESS` / `NETWORK-ENDPOINT` / IPv4 / 端口 | 无直接架构元素；属于通信部署 | P2 | 留在 Ethernet 页和 matrix ARXML |
| SoAd `CONNECTION-BUNDLE` / PDU 路由 / header ID / routing group | 无直接架构元素；只用于推导 PDU/信号方向 | P2 | 留在 matrix ARXML 和 Communication Matrix |
| SOME/IP service instance / service ID / event group / SD | method/field 对应服务接口 operation；SD、实例部署、event group 和消费者不是 System Composer 架构元素 | P1/P2 | method 和 field getter/setter 导出为 Client-Server operation；SD、实例、消费者和 event group 留在矩阵 |
| SecOC、E2E Profile、NM/PNC、TSN/gPTP、交换机拓扑 | BSW/网络配置，不是接口模型 | P2 | 不写入 Interface 导出，必要时仅声明 |
| SWC、composition、runnable、RTE event | System Composer / AUTOSAR Blockset 的组件与行为模型 | P3 | 不由本工具生成 |
| ECUC、BSW、OS、RTE 配置 | AUTOSAR 配置工具/BSW | P3 | 不由本工具生成 |
| 代码生成、编译、烧写、HIL | Embedded Coder / AUTOSAR 工具链 | P3 | 不由本工具生成 |

## 取舍规则

1. **P0 先行**：新的接口/导出能力必须先落在一个 System Composer 能直接消费的元素上，例如 Sender-Receiver Interface、Data Element、ValueType、Unit、Range、Data Type Map。
2. **P1 按需**：Client-Server 服务接口、数组/记录、枚举保真等，System Composer 能表达，但需要模型和验证成本；只有明确项目需要时再做。
3. **P2 不硬塞**：Frame/PDU/SoAd/IP/SD/SecOC/E2E/NM/TSN 和网关路由不为了“看起来完整”而生成伪接口；它们留在通信矩阵、DBC 或 matrix ARXML 中。
4. **P3 不越界**：SWC、端口、RTE、BSW 和代码生成仍由 System Composer / AUTOSAR 工具链完成。
5. **版本校验**：涉及服务接口、AUTOSAR 导出、枚举/数组映射的功能，必须在目标 MATLAB 版本上做一次真实导入/导出验收，不能仅凭文档判断“支持”。

## 验证记录

MATLAB R2025b（AUTOSAR Blockset 25.2、System Composer 25.2）导入本工具生成的 Interface ARXML，得到 14 个 DataInterface 和 2 个 ServiceInterface；`CameraService/GetCameraStatus` 的 IN 参数 `ObjectCount`、`CameraService/GetObjectCount`/`SetObjectCount` 的 field getter/setter，以及 `VehicleSpeedService/GetVehicleSpeed`/`GetEngineSpeed` 的 OUT 参数 `EngineSpeed` 均保留在导入结果中。ECU port map 同时列出这些服务的 Server/Client 端口；interface drift 和 baseline 已覆盖 Client-Server interface 及其 operation 签名。
