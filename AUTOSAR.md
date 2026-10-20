# 理解AUTOSAR

仅作为参考，不代表程序编写时的数据结构要严格按照本文档

## 树状图理解AUTOSAR

AUTOSAR 模型
│
├── 📡 【通信/网络层】(Communication Layer)
│   └── Frame (报文帧)
│       └── PDU (协议数据单元)
│           └── ISignal (网络信号)
│               ├── [属性] SwDataDefProps
│               │   ├── -> 引用: BaseType (基础类型，如 uint8)
│               │   └── -> 引用: CompuMethod (网络层的转换规则)
│               └── (通过映射关联到系统层)
│
├── 🔗 【系统/映射层】(System Mapping Layer)
│   ├── SystemSignal (系统信号) ──-> 引用: ISignal
│   ├── SystemSignalGroup (系统信号组) ──-> 包含: SystemSignal (多个)
│   └── DataTypeMappingSet (数据类型映射集)
│       └── DataTypeMap (映射关系)
│           ├── -> 引用: ApplicationDataType
│           ├── -> 引用: ImplementationDataType
│           └── -> 引用: SystemSignal
│
├── 💻 【软件/应用层】(Software Application Layer)
│   ├── PortPrototype (端口) 
│   │   └── DataElement (数据元素) ──-> 引用: ApplicationDataType
│   │
│   ├── ApplicationDataType (应用数据类型 - ADT)
│   │   ├── [属性] category (如 VALUE, BOOLEAN)
│   │   ├── -> 引用: Unit (单位，如 km/h)
│   │   └── -> 引用: CompuMethod (应用层的物理转换规则)
│   │
│   └── ImplementationDataType (实现数据类型 - IDT)
│       ├── [属性] category (如 TYPE_REFERENCE, VALUE)
│       └── -> 引用: BaseType (C语言层面的具体类型)
│
└── 🧮 【基础定义层】(Base Definitions)
├── CompuMethod (计算方法)
│   ├── [属性] category (如 LINEAR, TEXTTABLE)
│   └── CompuScale (具体的转换段)
│       └── [属性] factor (因子), offset (偏移量)
│
└── BaseType (基础类型)
├── [属性] baseTypeSize (位宽)
└── [属性] encoding (如 2C, IEEE754)

## 数据库理解AUTOSAR

以下是基于 AUTOSAR 元模型构建的关系数据库（ER）表格，使用 Markdown 格式输出。

为了把完整的通信链路到软件应用层串联起来，我们将数据库模型扩展为**五个层级**。这不仅包含了您新要求的 `Network`、`ECU`、`Frame`、`PDU`，还将它们与之前定义的信号（`ISignal`）和软件数据类型（`ADT`/`IDT`）通过映射表连接起来。

以下是完整的 Markdown 格式关系数据库表达：

---


### 🌐 第一层：网络与节点层 (Network & Nodes)

#### 1. `Network` 表 (网络/总线)

定义物理总线（如 CAN、LIN、Ethernet）。

| 字段名 (属性) | 类型 | 说明 / 约束 |
| :--- | :--- | :--- |
| **ID** (PK) | INT | 主键 |
| **Name** (ShortName) | VARCHAR | 必填，全局唯一（如 `CAN_Bus_A`） |
| **Protocol** | ENUM | 协议类型（如 `CAN`, `FLEXRAY`, `ETH`） |


#### 2. `ECU` 表 (电子控制单元)

定义网络上的节点。

| 字段名 (属性) | 类型 | 说明 / 约束 |
| :--- | :--- | :--- |
| **ID** (PK) | INT | 主键 |
| **Name** (ShortName) | VARCHAR | 必填，全局唯一（如 `New_ECU`） |


---


### 📦 第二层：报文与数据单元层 (Frames & PDUs)

#### 3. `Frame` 表 (报文帧)

总线上传输的物理数据帧。

| 字段名 (属性) | 类型 | 说明 / 约束 |
| :--- | :--- | :--- |
| **ID** (PK) | INT | 主键 |
| **Name** (ShortName) | VARCHAR | 必填，全局唯一（如 `New_Frame`） |
| **Length** | INT | 帧总长度（字节数） |
| **FK_Network** | INT | **外键**，引用 `Network.ID`（该帧所属的总线） |


#### 4. `Frame_ECU_Relation` 表 (帧与节点关系表)

记录哪个 ECU 发送或接收该 Frame（对应您截图中的配置）。

| 字段名 (属性) | 类型 | 说明 / 约束 |
| :--- | :--- | :--- |
| **ID** (PK) | INT | 主键 |
| **FK_Frame** | INT | **外键**，引用 `Frame.ID` |
| **FK_ECU** | INT | **外键**，引用 `ECU.ID` |
| **Role** | ENUM | 角色（`SENDER` 或 `RECEIVER`） |


#### 5. `PDU` 表 (协议数据单元)

承载信号的软件层面数据包。

| 字段名 (属性) | 类型 | 说明 / 约束 |
| :--- | :--- | :--- |
| **ID** (PK) | INT | 主键 |
| **Name** (ShortName) | VARCHAR | 必填，全局唯一（如 `New_Frame_NewPDU`） |
| **Length** | INT | PDU 长度（字节数） |


#### 6. `Frame_PDU_Mapping` 表 (帧与PDU映射表)

一个 Frame 可以包含多个 PDU，一个 PDU 也可被多个 Frame 包含（如网关转发）。

| 字段名 (属性) | 类型 | 说明 / 约束 |
| :--- | :--- | :--- |
| **ID** (PK) | INT | 主键 |
| **FK_Frame** | INT | **外键**，引用 `Frame.ID` |
| **FK_PDU** | INT | **外键**，引用 `PDU.ID` |
| **StartPosition** | INT | 该 PDU 在 Frame 中的起始字节/位 |
| **ByteOrder** | ENUM | 字节序（如 `Intel`, `Motorola`） |


---


### 📡 第三层：信号层 (Signals)

#### 7. `ISignal` 表 (网络信号)

总线 PDU 内部的最基本数据单元。

| 字段名 (属性) | 类型 | 说明 / 约束 |
| :--- | :--- | :--- |
| **ID** (PK) | INT | 主键 |
| **Name** (ShortName) | VARCHAR | 必填，全局唯一 |
| **Length** | INT | 信号长度（位） |
| **FK_BaseType** | INT | **外键**，引用 `BaseType.ID` (网络传输的原始编码) |
| **FK_CompuMethod** | INT | **外键**，引用 `CompuMethod.ID` (通信层转换规则) |


#### 8. `ISignal_PDU_Mapping` 表 (信号与PDU映射表)

定义信号在 PDU 中的布局位置（AUTOSAR 中称为 `ISignalToIPduMapping`）。

| 字段名 (属性) | 类型 | 说明 / 约束 |
| :--- | :--- | :--- |
| **ID** (PK) | INT | 主键 |
| **FK_ISignal** | INT | **外键**，引用 `ISignal.ID` |
| **FK_PDU** | INT | **外键**，引用 `PDU.ID` |
| **StartPosition** | INT | 该信号在 PDU 中的起始位偏移量 |


#### 9. `SystemSignal` 表 (系统信号)

在系统描述层面的逻辑信号，用于连接通信和软件。它**包裹**了 `ISignal` 或 `ISignalGroup`。

| 字段名 (属性) | 类型 | 说明 / 约束 |
| :--- | :--- | :--- |
| **ID** (PK) | INT | 主键 |
| **Name** (ShortName) | VARCHAR | 必填，全局唯一 |
| **FK_ISignal** | INT | **外键**，引用 `ISignal.ID` |


---


### 💻 第四层：软件与数据类型层 (Software & Data Types)

#### 10. `CompuMethod` 表 (计算方法字典)

转换规则的核心定义（线性、枚举等）。

| 字段名 (属性) | 类型 | 说明 / 约束 |
| :--- | :--- | :--- |
| **ID** (PK) | INT | 主键 |
| **Name** (ShortName) | VARCHAR | 必填，全局唯一 |
| **Category** | ENUM | 如 `LINEAR`, `TEXTTABLE` |


#### 11. `BaseType` 表 (基础类型字典)

最底层的物理编码。

| 字段名 (属性) | 类型 | 说明 / 约束 |
| :--- | :--- | :--- |
| **ID** (PK) | INT | 主键 |
| **Name** (ShortName) | VARCHAR | 必填，全局唯一 |
| **Size** | INT | 位宽 |


#### 12. `ApplicationDataType` (ADT) 表 (应用数据类型)

应用层语义（物理值）。

| 字段名 (属性) | 类型 | 说明 / 约束 |
| :--- | :--- | :--- |
| **ID** (PK) | INT | 主键 |
| **Name** (ShortName) | VARCHAR | 必填，全局唯一 |
| **Category** | ENUM | 如 `VALUE`, `BOOLEAN` |
| **FK_CompuMethod** | INT | **外键**，引用 `CompuMethod.ID` (应用层转换规则) |


#### 13. `ImplementationDataType` (IDT) 表 (实现数据类型)

代码层的 C `typedef` 结构。

| 字段名 (属性) | 类型 | 说明 / 约束 |
| :--- | :--- | :--- |
| **ID** (PK) | INT | 主键 |
| **Name** (ShortName) | VARCHAR | 必填，全局唯一 |
| **FK_BaseType** | INT | **外键**，引用 `BaseType.ID` |


---


### 🔗 第五层：桥接与映射层 (Bridging & Mapping)

#### 14. `DataTypeMap` 表 (数据类型映射表)

**通信与软件的终极桥梁**。

| 字段名 (属性) | 类型 | 说明 / 约束 |
| :--- | :--- | :--- |
| **ID** (PK) | INT | 主键 |
| **FK_ApplicationDataType** | INT | **外键**，引用 `ApplicationDataType.ID` |
| **FK_ImplDataType** | INT | **外键**，引用 `ImplementationDataType.ID` |
| **FK_SystemSignal** | INT | **外键**，引用 `SystemSignal.ID` (向上追溯至 ISignal 和 PDU) |


---


### 💡 数据库关系链路解析 (查询示例)

如果我们要在数据库中完整地查询出一条物理总线信号到软件应用值的所有元素，SQL 的 `JOIN` 链路是这样的：

```sql
SELECT 
    Network.Name AS 总线,
    ECU.Name AS 发送节点,
    Frame.Name AS 报文,
    PDU.Name AS 数据单元,
    ISignal.Name AS 信号名,
    ISignal_CM.Category AS 网络层转换类别,
    ADT.Name AS 应用数据类型,
    ADT_CM.Category AS 应用层转换类别
FROM 
    Network
JOIN Frame ON Network.ID = Frame.FK_Network
JOIN Frame_ECU_Relation ON Frame.ID = Frame_ECU_Relation.FK_Frame AND Frame_ECU_Relation.Role = 'SENDER'
JOIN ECU ON Frame_ECU_Relation.FK_ECU = ECU.ID
JOIN Frame_PDU_Mapping ON Frame.ID = Frame_PDU_Mapping.FK_Frame
JOIN PDU ON Frame_PDU_Mapping.FK_PDU = PDU.ID
JOIN ISignal_PDU_Mapping ON PDU.ID = ISignal_PDU_Mapping.FK_PDU
JOIN ISignal ON ISignal_PDU_Mapping.FK_ISignal = ISignal.ID
JOIN CompuMethod ISignal_CM ON ISignal.FK_CompuMethod = ISignal_CM.ID
JOIN SystemSignal ON ISignal.ID = SystemSignal.FK_ISignal
JOIN DataTypeMap ON SystemSignal.ID = DataTypeMap.FK_SystemSignal
JOIN ApplicationDataType ADT ON DataTypeMap.FK_ApplicationDataType = ADT.ID
JOIN CompuMethod ADT_CM ON ADT.FK_CompuMethod = ADT_CM.ID;
```

**通过这个图景，你可以清晰地看到：** 无论是之前提到的“PDU 没有 Sender”，还是“ISignal 和 ADT 各自绑定 CompuMethod”，在这个数据库模型中，都只是记录的有无（如 `Frame_ECU_Relation` 表缺少记录）或外键的不同指向而已。

