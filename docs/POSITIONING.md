# 软件定位与流程边界

Roxy ARXML 是 **AUTOSAR Classic 整车通信矩阵的主数据工作台**。整车通信矩阵在本工具中编制和维护，供应商提供的 DBC/ARXML 作为输入、对照和增量来源；工具再把主数据交付成 DBC、matrix ARXML 和 System Composer 可导入的 Interface 模型。它不负责算法、SWC 架构、BSW 配置、代码生成或 ECU 刷写。

## 一句话定位

**以本工具为主编制整车通信矩阵；供应商文件是输入，不是唯一来源。**

- 在工具内建立和维护整车 CAN、CAN FD、车载以太网通信关系；
- 导入供应商 DBC/ARXML，按路径/名称合并到主数据，并保留来源；
- 给传统 CAN 工具链：按网络生成 DBC；
- 给 AUTOSAR 通信矩阵：生成新的 matrix ARXML；
- 给 MATLAB System Composer：生成 Sender-Receiver Interface、Data Type 和 Data Type Map。

本工具不是 DBC↔ARXML 转换器，也不是供应商文件的只读查看器。软件组件、端口、软件架构和内部行为由 System Composer 定义；RTE/BSW/ECUC、代码生成、编译和烧写由后续 AUTOSAR 工具链完成。

## 在开发流程中的位置

```text
系统 / 整车需求
        │
        │   供应商 DBC / ARXML（子系统、ECU、网络片段）
        │            │
        │            ▼
        │     导入 / 追加 / 按路径合并
        │            │
        ▼            ▼
整车通信矩阵主数据（本工具）
  ├─ CAN / CAN FD / Ethernet 拓扑、帧、PDU、信号
  ├─ SoAd / SocketAddress / IPv4 / PDU 路由
  ├─ 编码、量程、单位、信号组
  ├─ 供应商来源、追加记录、基线与变更对比
  └─ 接口生成、映射、校验
        │
        ├── DBC（按网络）──────► 传统 CAN 工具链 / Simulink CAN 模块 / 供应商
        ├── Matrix ARXML ─────► AUTOSAR 通信矩阵交付
        └── Interface ARXML ──► System Composer：SWC、端口、软件架构
                                      │
                                      ▼
                              AUTOSAR ECU 配置 / BSW / RTE
                                      │
                                      ▼
                              代码生成、编译、烧写、HIL
```

本工具是整车通信矩阵的主数据编辑环境；供应商文件进入后成为可合并、可对照的输入。输出边界止于 **Interface ARXML**，不生成 SWC、组件端口、RTE 配置或 ECU 可执行程序。

## 目标用户与核心任务

目标用户是负责整车通信矩阵、接口定义和 ECU 间映射的工程师，典型任务包括：

- 在工具内从零建立整车 CAN、CAN FD、Ethernet 通信矩阵，或从既有矩阵继续维护；
- 导入供应商提供的 DBC/ARXML，把子系统、ECU 或网络片段追加到整车主数据；
- 维护报文、PDU、信号、编码、量程、发送/接收关系和 VLAN/SoAd 配置；
- 按项目规则生成 System Composer 可导入的接口和数据类型；
- 检查矩阵到接口、接口到 ECU 端口的映射缺口；
- 按网络输出 DBC、输出 matrix ARXML，并把 Interface ARXML 交给系统架构设计；
- 对比基线、供应商输入和外部 interface ARXML，确认变更影响。

## 范围内（In scope）

### 通信矩阵主数据

- 在工具内创建、修改和删除整车通信对象，覆盖 CAN/CAN FD、Ethernet、SoAd、ContainerIPdu、Multiplexed I-PDU、Secured I-PDU 和 PDU 级网关路由。
- 导入供应商 DBC/ARXML；多文件按 ARXML 路径/名称合并，新对象追加，已存在对象保持当前工程的值。
- 对供应商文件做对象级对比，按对象选择性合并 Changed/Added，保留供应商来源、指纹和文件涉及的 Network。
- 按供应商记录导出其 CAN/CAN FD 网络 DBC，并按 Network 范围导出 matrix ARXML。
- CAN、CAN FD：Cluster、Frame、PDU、Signal、Signal Group、CAN ID、周期、信号布局、CAN FD 帧标志。
- 车载以太网：Ethernet Cluster、Physical Channel、VLAN、PHY/链路速率、MAC、Coupling Port、VLAN 成员和默认 VLAN。
- Ethernet 帧与 PDU；ContainerIPdu、Multiplexed I-PDU、Secured I-PDU。
- SoAd：SocketAddress、NetworkEndpoint/IPv4 配置、UDP/TCP 端口、Connection Bundle、client/server、PDU 路由、header ID、routing group。
- SOME/IP 服务实例：service ID、instance ID、major/minor version、provider ECU、event group、event、field、method、消费者、SD 多播/时序子集；method 和 field getter/setter 生成 Client-Server interface。
- PDU/信号方向：PDU group、Frame port、`I-PDU-PORT-REFS`，以及 SoAd server/client 角色的显式回退。
- 网关路由：网关 ECU、源/目标网络、源/目标 PDU，校验网络归属、PDU 可达性和目标帧周期；路由表可导出 CSV。

### 接口设计边界

- 每个 Data Element 的 ApplicationDataType / ImplementationDataType / DataTypeMap。
- Sender-Receiver Interface 和数据元素。
- 基础类型、单位、CompuMethod、线性缩放、文本表、DATA-CONSTR 范围。
- 只生成接口绑定所需的材料；不生成组件和端口。
- 优先级服从 System Composer / Simulink 的能力边界：有直接对应物的接口、数据元素、ValueType、Unit、Range、Data Type Map 先做；Client-Server 服务接口、数组/记录等按需；Frame/PDU/SoAd/SD/SecOC/E2E/NM/TSN 等通信部署元素不强行生成架构接口。完整映射见 [System Composer / Simulink 能力边界](SYSTEM-COMPOSER-BOUNDARY.md)。

### 映射与交付

- 生成规则、接口分组、命名和类型映射。
- ECU port map（Sender-Receiver 与 Client-Server 服务端口）、逐 Signal 的 traceability、interface drift、baseline 差异。
- ARXML 多文件导入/追加、DBC 导入、DBC 导出、Matrix ARXML 写回。
- 诊断报告：明确哪些对象被写出、哪些信息没有携带。

## 范围外（Out of scope）

以下内容明确不由本工具承担：

- **SWC 架构、组件、端口、内部行为和调度**：在 MATLAB System Composer 中定义。
- **AUTOSAR ECU 配置**：ECUC、BSW、RTE、OS，以及 ComM/Nm/E2E Profile 的具体配置由后续 AUTOSAR 配置工具完成。
- **代码生成、编译、烧写和 HIL**。
- **E/E 架构、线束、几何布置、需求管理和硬件设计**：本工具不是整车 E/E 大平台。
- **超出 System Composer 能力的结构化/序列化接口类型**：只导出可被 System Composer 消费的 primitive Sender-Receiver 类型。
- **SOME/IP 完整传输部署**：SD 多播拓扑、事件组订阅的运行时部署、field notifier 行为、传输层参数和完整 SD 策略不由本工具配置；通信矩阵保留服务实例、event group、field、method、消费者、SD 多播/时序子集和 SocketAddress 传输关系。
- **TSN、gPTP、交换机拓扑和 VLAN QoS 配置**：不作为通信矩阵的必需项，出现项目需求时再评估。
- **修改源文件**：导入文件只读；Save Matrix / Export 都是生成新文件。

## 产品原则

1. **主数据优先**：整车通信矩阵以工具内工程为准；供应商 ARXML/DBC 是输入和对照，不直接覆盖已确认的主数据。
2. **矩阵是事实来源**：界面和导出都从同一个内存模型推导，避免页面、接口和写回结果互相矛盾。
3. **来源可追溯**：导入文件、追加记录和基线与矩阵对象关联，能回答“这个对象来自哪里、什么时候变的”。
4. **不臆造数据**：模型没有的字段不自动补值；不能携带的内容写入诊断报告，而不是静默丢失。
5. **源文件只读**：任何导入都不会修改 OEM/供应商文件；输出是新文件。
6. **边界清晰**：接口材料交给 System Composer，SWC 和 BSW 不越过边界。
7. **可回归**：导入、生成、写回都有测试夹具；真实 Vector ARXML/DBC 样例用于回归。
8. **报告优先**：改名、阻断、未携带的字段和假设都必须在 Matrix Log / Problems 中可见。

## 成功标准

一份整车通信矩阵应能在不手工编辑输出文件的情况下完成以下闭环：

1. 在工具内从零建立整车矩阵，或导入既有矩阵继续编辑；
2. 导入供应商 DBC/ARXML，把片段合并到主数据并保留来源；
3. 在工具内检查/修改通信关系和编码；
4. 生成接口、类型和 ECU 端口映射；
5. 通过校验并解释所有缺口；
6. 按网络输出 DBC、输出 matrix ARXML 和 Interface ARXML；
7. 在 System Composer 中导入接口并建立 SWC 架构；
8. 保存工程、重开、追加文件并对比基线，结果可重复。

页面操作、导入导出和诊断说明见 [README](../README.md)；后续能力见 [ROADMAP.md](ROADMAP.md)；接口与通信元素到 System Composer/Simulink 的对应关系见 [SYSTEM-COMPOSER-BOUNDARY.md](SYSTEM-COMPOSER-BOUNDARY.md)。
