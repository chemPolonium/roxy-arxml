# AUTOSAR 通信模型数据字典

AUTOSAR Classic 通信模型的表、字段、外键和约束，按关系型结构整理。
实现新的导入/导出逻辑、或判断某个 ARXML 元素属于哪一层时对照本文。

> **范围说明**：本文覆盖通信矩阵/接口材料模型；独立数据字典与基础 SWC 模型已按 Phase 1
> 实现并见 README/PLAN。Composition/系统映射、InternalBehavior、MATLAB Bridge 和完整
> System Description/ECU Extract 的规划见 [docs/PLAN.md](docs/PLAN.md)，它们尚未实现。

---


## 分层总览

## 🌐 第一层：拓扑与节点层 (Topology & Nodes)

#### 1. `Cluster` 表 (集群)

代表一个物理网络系统（例如：动力总成集群、车身集群）。

| 字段名 (属性) | 类型 | 说明 / 约束 |
| :--- | :--- | :--- |
| **ID** (PK) | INT | 主键 |
| **Name** (ShortName) | VARCHAR | 必填，全局唯一 |
| **Description** | VARCHAR | 描述信息 (可选) |

#### 2. `Network` 表 (网络/总线通道)

具体的通信通道（如某一条 CAN 总线、LIN 总线或以太网）。

| 字段名 (属性) | 类型 | 说明 / 约束 |
| :--- | :--- | :--- |
| **ID** (PK) | INT | 主键 |
| **Name** (ShortName) | VARCHAR | 必填，全局唯一 |
| **Protocol** | ENUM | 协议类型 (`CAN`, `CANFD`, `LIN`, `FLEXRAY`, `ETH`) |
| **Baudrate** | INT | 波特率 (如 500000) |
| **FK_Cluster** | INT | **外键**，引用 `Cluster.ID` |

#### 3. `ECU` 表 (电子控制单元)

物理节点。

| 字段名 (属性) | 类型 | 说明 / 约束 |
| :--- | :--- | :--- |
| **ID** (PK) | INT | 主键 |
| **Name** (ShortName) | VARCHAR | 必填，全局唯一 |
| **Description** | VARCHAR | 描述信息 (可选) |

#### 4. `ECU_Network_Relation` 表 (节点与网络连接表)

多对多关联表，对应 AUTOSAR 中的 `CommunicationConnector`。

| 字段名 (属性) | 类型 | 说明 / 约束 |
| :--- | :--- | :--- |
| **ID** (PK) | INT | 主键 |
| **FK_ECU** | INT | **外键**，引用 `ECU.ID` |
| **FK_Network** | INT | **外键**，引用 `Network.ID` |
| **ConnectorType** | ENUM | 连接器类型 (`CAN`, `ETH` 等) |

---

## 📦 第二层：报文与数据单元层 (Frames & PDUs)

#### 5. `Frame` 表 (报文帧)

物理链路上的数据帧。

| 字段名 (属性) | 类型 | 说明 / 约束 |
| :--- | :--- | :--- |
| **ID** (PK) | INT | 主键 |
| **Name** (ShortName) | VARCHAR | 必填，全局唯一 |
| **Length** | INT | 帧总长度（字节数） |
| **FrameType** | ENUM | `STANDARD`, `EXTENDED`, `CANFD` |
| **FK_Network** | INT | **外键**，引用 `Network.ID` |

#### 6. `Frame_ECU_Relation` 表 (帧收发关系表)

定义哪个 ECU 发送或接收该 Frame。

| 字段名 (属性) | 类型 | 说明 / 约束 |
| :--- | :--- | :--- |
| **ID** (PK) | INT | 主键 |
| **FK_Frame** | INT | **外键**，引用 `Frame.ID` |
| **FK_ECU** | INT | **外键**，引用 `ECU.ID` |
| **Role** | ENUM | 角色 (`SENDER` 或 `RECEIVER`) |

#### 7. `PDU` 表 (协议数据单元)

交互层的数据容器。

| 字段名 (属性) | 类型 | 说明 / 约束 |
| :--- | :--- | :--- |
| **ID** (PK) | INT | 主键 |
| **Name** (ShortName) | VARCHAR | 必填，全局唯一 |
| **Length** | INT | PDU 长度（字节数） |
| **PduType** | ENUM | 如 `ISignalIPdu`, `ContainerIPdu` |

#### 8. `Frame_PDU_Mapping` 表 (帧与PDU映射表)

*(注：CAN 协议约束 `constr_3036` 要求 1:1；其他协议可 1:N)*。

| 字段名 (属性) | 类型 | 说明 / 约束 |
| :--- | :--- | :--- |
| **ID** (PK) | INT | 主键 |
| **FK_Frame** | INT | **外键**，引用 `Frame.ID` |
| **FK_PDU** | INT | **外键**，引用 `PDU.ID` |
| **StartPosition** | INT | PDU 在 Frame 中的起始字节/位偏移 |
| **ByteOrder** | ENUM | 字节序 (`INTEL`, `MOTOROLA`) |

---

## 📡 第三层：信号层 (Signals & Routing)

#### 9. `ISignal` 表 (网络信号)

总线 PDU 内部的物理信号实例。

| 字段名 (属性) | 类型 | 说明 / 约束 |
| :--- | :--- | :--- |
| **ID** (PK) | INT | 主键 |
| **Name** (ShortName) | VARCHAR | 必填，全局唯一 |
| **Length** | INT | 信号长度（位） |
| **InitValue** | INT/FLOAT | 信号初始值 (Raw Value) |
| **FK_BaseType** | INT | **外键**，引用 `BaseType.ID` |
| **FK_CompuMethod** | INT | **外键**，引用 `CompuMethod.ID` (网络解析规则) |
| **FK_SystemSignal** | INT | **外键**，引用 `SystemSignal.ID` (用于扇出关联) |

#### 10. `ISignal_PDU_Mapping` 表 (信号与PDU映射表)

*(注：`constr_3514` 要求一个 ISignal 只能属于一个 PDU，即 `FK_ISignal` 必须唯一)*。

| 字段名 (属性) | 类型 | 说明 / 约束 |
| :--- | :--- | :--- |
| **ID** (PK) | INT | 主键 |
| **FK_ISignal** | INT | **外键**，引用 `ISignal.ID` (**UNIQUE**) |
| **FK_PDU** | INT | **外键**，引用 `PDU.ID` |
| **StartPosition** | INT | 信号在 PDU 中的起始位偏移 |
| **UpdateBitPos** | INT | 更新位的位置 (可选，CAN FD 常用) |

#### 11. `SystemSignal` 表 (系统逻辑信号)

逻辑层面的信号，代表应用层的数据语义。用于桥接通信与软件。

| 字段名 (属性) | 类型 | 说明 / 约束 |
| :--- | :--- | :--- |
| **ID** (PK) | INT | 主键 |
| **Name** (ShortName) | VARCHAR | 必填，全局唯一 |

---


## 🧮 第四层：基础定义层 (Base Definitions)

#### 12. `CompuMethod` 表 (计算方法字典)

数值转换规则。

| 字段名 (属性) | 类型 | 说明 / 约束 |
| :--- | :--- | :--- |
| **ID** (PK) | INT | 主键 |
| **Name** (ShortName) | VARCHAR | 必填，全局唯一 |
| **Category** | ENUM | `IDENTICAL`, `LINEAR`, `TEXTTABLE` 等 |
| **Factor** | FLOAT | 乘子 (当 Category 为 LINEAR 时使用) |
| **Offset** | FLOAT | 偏移量 (当 Category 为 LINEAR 时使用) |

#### 13. `BaseType` 表 (基础类型字典)

底层物理编码。

| 字段名 (属性) | 类型 | 说明 / 约束 |
| :--- | :--- | :--- |
| **ID** (PK) | INT | 主键 |
| **Name** (ShortName) | VARCHAR | 必填，全局唯一 |
| **Size** | INT | 位宽 (如 8, 16, 32) |
| **Encoding** | VARCHAR | 编码方式 (`2C`, `IEEE754`, `NONE`) |

#### 14. `Unit` 表 (物理单位字典)

物理量纲定义。

| 字段名 (属性) | 类型 | 说明 / 约束 |
| :--- | :--- | :--- |
| **ID** (PK) | INT | 主键 |
| **Name** (ShortName) | VARCHAR | 必填，全局唯一 |
| **DisplayName** | VARCHAR | 显示名称 (如 `km/h`, `℃`) |
| **Factor_SI** | FLOAT | 相对 SI 单位的乘数 |
| **Offset_SI** | FLOAT | 相对 SI 单位的偏移量 |

---


## 💻 第五层：软件与数据类型层 (Software Types)

#### 15. `ApplicationDataType` (ADT) 表 (应用数据类型)

应用层语义定义。

| 字段名 (属性) | 类型 | 说明 / 约束 |
| :--- | :--- | :--- |
| **ID** (PK) | INT | 主键 |
| **Name** (ShortName) | VARCHAR | 必填，全局唯一 |
| **Category** | ENUM | `VALUE`, `BOOLEAN`, `STRING` |
| **Min_Phys** | FLOAT | 物理最小值 (可选) |
| **Max_Phys** | FLOAT | 物理最大值 (可选) |
| **FK_CompuMethod** | INT | **外键**，引用 `CompuMethod.ID` (应用层转换规则) |
| **FK_Unit** | INT | **外键**，引用 `Unit.ID` (物理单位，可选) |

#### 16. `ImplementationDataType` (IDT) 表 (实现数据类型)

代码层实现定义。

| 字段名 (属性) | 类型 | 说明 / 约束 |
| :--- | :--- | :--- |
| **ID** (PK) | INT | 主键 |
| **Name** (ShortName) | VARCHAR | 必填，全局唯一 |
| **Category** | ENUM | `TYPE_REFERENCE`, `VALUE`, `STRUCTURE` |
| **FK_BaseType** | INT | **外键**，引用 `BaseType.ID` (仅当 Category 为 VALUE 时) |


---


## 🔗 第六层：核心桥接层 (Mapping)

#### 17. `DataTypeMap` 表 (系统级数据类型映射表)

**通信与软件绑定的核心枢纽**。将底层物理信号与软件层的数据类型映射起来。

| 字段名 (属性) | 类型 | 说明 / 约束 |
| :--- | :--- | :--- |
| **ID** (PK) | INT | 主键 |
| **FK_SystemSignal** | INT | **外键**，引用 `SystemSignal.ID` |
| **FK_ApplicationDataType** | INT | **外键**，引用 `ApplicationDataType.ID` |
| **FK_ImplDataType** | INT | **外键**，引用 `ImplementationDataType.ID` |

---

### 💡 建模时的关键约束：

1. **扇出机制（Fan-out）的数据库表达**：
   一个 `SystemSignal` 可以被多个 `ISignal` 引用（1:N）。所以在 `ISignal` 表中有一个 `FK_SystemSignal` 外键。**这意味着当你需要将同一个逻辑信号发送到两个不同的 PDU 时，你需要插入两条 `ISignal` 记录，让它们的 `FK_SystemSignal` 指向同一个逻辑信号。**
2. **网络层与应用层的双重转换**：
   `ISignal` 拥有一个 `FK_CompuMethod`（用于网络原始值到逻辑值的转换），而 `ApplicationDataType` 也拥有一个 `FK_CompuMethod`（用于内部值到物理值的转换）。在查询时，两者必须严格区分。
3. **网关路由（Gateway Routing）的表达**：
   通过 `Frame_ECU_Relation` 定义收发关系。如果一个 ECU 只做 PDU 路由，你可以只配置 `ECU_Network_Relation`（网络连接）和对应的 PDU 映射关系，但不为其分配解析该 PDU 内部具体 `ISignal` 的权限（不创建 `ISignalPort` 的概念）。

---

本文件只描述 AUTOSAR 通信模型的数据字典与表结构，作为实现和读 ARXML 时的参考。
工具的目标、范围与进度见 [docs/PLAN.md](docs/PLAN.md)，功能、页面和诊断码见 [README.md](README.md)。

