# 理解AUTOSAR

为了确保这份文档可以直接作为**给 AI 生成代码的绝对规范**，我重新审查并整理了完整的 AUTOSAR 数据模型。

本次整理不仅**补全了所有表、字段、外键和约束**，还修复了之前关于“信号扇出（Fan-out）”在数据库层面的关系表达，并增加了工程中必不可少的属性（如初始值、物理范围等）。

以下是严格按照关系型数据库范式整理的完整 Markdown 表格：

---


# 📚 AUTOSAR 系统与通信模型完整数据库字典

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

### 💡 架构设计的关键补充说明（供 AI 参考）：

1. **扇出机制（Fan-out）的数据库表达**：
   一个 `SystemSignal` 可以被多个 `ISignal` 引用（1:N）。所以在 `ISignal` 表中有一个 `FK_SystemSignal` 外键。**这意味着当你需要将同一个逻辑信号发送到两个不同的 PDU 时，你需要插入两条 `ISignal` 记录，让它们的 `FK_SystemSignal` 指向同一个逻辑信号。**
2. **网络层与应用层的双重转换**：
   `ISignal` 拥有一个 `FK_CompuMethod`（用于网络原始值到逻辑值的转换），而 `ApplicationDataType` 也拥有一个 `FK_CompuMethod`（用于内部值到物理值的转换）。在查询时，两者必须严格区分。
3. **网关路由（Gateway Routing）的表达**：
   通过 `Frame_ECU_Relation` 定义收发关系。如果一个 ECU 只做 PDU 路由，你可以只配置 `ECU_Network_Relation`（网络连接）和对应的 PDU 映射关系，但不为其分配解析该 PDU 内部具体 `ISignal` 的权限（不创建 `ISignalPort` 的概念）。

# 🤖 角色与任务

你是一个精通 Rust 和 AUTOSAR 架构的资深系统架构师。请使用 Rust 语言，为一个典型的车辆通信矩阵（包含几十条 Frame，几百条 Signal）构建一个内存数据模型和查询系统。

**核心目标**：必须使用 **ID 扁平化结构（ID-based Flat Structures）**，绝对禁止使用 `Rc<RefCell<T>>` 或互相嵌套的引用，完美规避 Rust 的借用检查地狱，实现构建与查询的分离。

---


# 🏗️ 1. 数据结构规范

请严格按以下要求定义数据结构：

1. **强类型 ID**：必须使用 Newtype 模式定义所有 ID（如 `pub struct FrameId(pub u32);`），绝对禁止直接使用 `u32` 或 `String` 作为 HashMap 的 Key 或外键。
2. **实体结构体**：只存储自身属性和外键 ID。所有的 ARXML 可选元数据（如 `uuid`）保留为 `Option<String>`，不参与业务逻辑。
3. **多对多关联**：必须使用独立的关联结构体（如 `EcuNetworkRelation`），不要在实体内部写 `Vec<Id>`。
4. **反向索引**：在全局模型中必须定义反向索引，用于加速查询（如 `HashMap<NetworkId, Vec<FrameId>>`）。

---


# 📚 2. 数据库/实体表清单（必须包含以下概念）

请基于以下表定义你的 Rust Struct 和内存容器：

- **拓扑与节点**：`Cluster` (集群), `Network` (总线通道, 含 Protocol/Baudrate), `ECU` (节点)。
- **关联表**：`EcuNetworkRelation` (对应 CommunicationConnector, N:M)。
- **通信层**：`Frame` (报文帧, 含 Length/FrameType), `PDU` (协议数据单元, 含 Length), `ISignal` (网络信号, 含 Length/InitValue/uuid)。
- **映射表**：`FramePduMapping` (含 StartPosition/ByteOrder), `IsignalPduMapping` (含 StartPosition/UpdateBitPos), `FrameEcuRelation` (含 Role: Sender/Receiver)。
- **逻辑与数据类型**：`SystemSignal` (系统逻辑信号), `CompuMethod` (含 Category/Factor/Offset), `BaseType` (含 Size/Encoding), `Unit` (含 DisplayName/Factor_SI/Offset_SI)。
- **软件类型**：`ApplicationDataType` (ADT, 含 Category/Min_Phys/Max_Phys), `ImplementationDataType` (IDT, 含 Category)。
- **核心桥接**：`DataTypeMap` (绑定 SystemSignal, ADT, IDT)。

---


# ⚠️ 3. AUTOSAR 领域规则与约束（必须严格遵守）

1. **CAN 协议特例**：对于 CAN/LIN 协议，`Frame` 与 `PDU` 必须是严格的 `1:1` 映射（插入数据时必须做此校验）。
2. **信号归属唯一性**：一个 `ISignal` 只能映射到一个 `PDU` 中（`IsignalPduMapping` 中的 `ISignalId` 必须唯一）。
3. **扇出机制 (Fan-out)**：一个 `SystemSignal` 可以被多个 `ISignal` 引用（通过 `ISignal` 中的 `SystemSignalId` 外键）。这代表同一个逻辑信号被放入不同的 PDU 发送给不同接收者。
4. **双重 CompuMethod**：`ISignal` 拥有自己的 `CompuMethod`（负责总线原始值到逻辑值的解析）；`ApplicationDataType` 拥有自己的 `CompuMethod` 和 `Unit`（负责内部值到物理量纲的转换）。两者必须分离，不可混用。

---


# 💻 4. Rust 代码实现要求

请按以下三个模块输出代码：

**模块一：models.rs (数据结构与 ID)**

- 定义所有的 Newtype ID。
- 定义实体 Struct、关联表 Struct、以及枚举（如 ProtocolEnum, RoleEnum）。

**模块二：store.rs (内存容器与构建)**

- 定义 `AutosarModel` 结构体，使用 `HashMap<Id, Entity>` 存储所有表。
- 实现 `new()` 方法以及 `build_indices()` 方法。在数据加载完毕后，通过遍历关联表，一次性构建出所有的反向索引（如：构建出 `idx_ecu_to_frames`, `idx_pdu_to_isignals` 等）。

**模块三：query.rs (查询引擎)**

- 实现查询逻辑，**必须优先使用反向索引**，禁止每次查询都全表遍历。
- 使用 `Iterator` 的 `.filter_map()` 优雅处理多表级联查询（模拟 SQL 的 JOIN）。
- 必须包含以下两个复杂查询：
  1. `get_signals_by_ecu(ecu_id: EcuId) -> Vec<&ISignal>`：查询某个 ECU 接收/发送的所有网络信号。
  2. `get_physical_signals_by_network(net_id: NetworkId) -> Vec<SignalPhysicalInfo>`：给定一个网络，查出其下所有信号，并 JOIN 到 `ApplicationDataType` 和 `Unit`，返回一个包含信号名、ADT名、单位显示名（DisplayName）的结构体。

---


# 🚫 5. 给 AI 的绝对禁令 (Anti-Patterns)

1. **不要**在 Struct 内使用生命周期参数互相引用（如 `struct Frame<'a> { network: &'a Network }`）。
2. **不要**使用 `Rc`, `RefCell`, `Arc`, `Mutex` 来构建此静态模型。
3. **不要**把所有逻辑塞进一个函数，保持 Rust 模块化。
4. **不要**遗漏 `serde` 的 derive 宏（`#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]`），以便后续序列化为 JSON/ARXML。

请直接输出高质量、可编译的 Rust 代码，并在关键逻辑处添加中文注释。

