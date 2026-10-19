# Roxy ARXML

把通信矩阵（AUTOSAR Classic ARXML 或 Vector DBC）变成可交给 MATLAB System Composer 的
Sender-Receiver 接口模型：浏览矩阵、按规则生成接口、数据元素和数据类型，检查问题，再导出 ARXML。

Rust 后端负责解析、生成、校验和写出；Preact + TypeScript 前端只负责页面、表格和交互。
最终程序在本机暴露一个端口，浏览器直接访问；Vite 只参与开发与构建，不进入运行时。

## 技术栈

| 层 | 技术 | 职责 |
|---|---|---|
| 后端 | Rust + Axum + Tokio | 通信矩阵、规则、生成、校验、ARXML 读写、HTTP API |
| 前端 | Preact + TypeScript | 组件、页面状态、表格和属性面板 |
| 构建 | Vite | 前端开发服务器和生产构建，不参与业务运行时 |
| 样式 | 手写 CSS | 无 UI 组件库，避免依赖膨胀 |

## 构建与运行

前端构建产物会嵌入 Rust 可执行文件，运行时不依赖 `web/dist` 目录：

```powershell
cd web
pnpm install
pnpm build
cd ..
cargo build --release
target\release\roxy-arxml.exe
```

启动后终端会打印实际监听地址，并自动在默认浏览器中打开工作台；如果浏览器没有自动打开，
访问终端里的 `http://127.0.0.1:3000/`。无图形环境或自动化运行时设置 `ROXY_NO_OPEN=1`
可以只打印地址、不启动浏览器。

- 默认只监听本机回环地址；需要让同一局域网访问时，设置
  `ROXY_ADDR=0.0.0.0:3000`。
- 空工程从 `Import Matrix` 开始；`Load Sample` 载入内置示例矩阵。
- `pnpm build` 生成 `web/dist`，`cargo build` 通过 `rust-embed` 把它编入可执行文件。
  改前端后需要重新执行 `pnpm build` 和 `cargo build`。

### 开发模式

后端：

```powershell
cargo run
```

前端热更新：

```powershell
cd web
pnpm dev
```

Vite 在 <http://127.0.0.1:5173> 提供页面，并把 `/api` 代理到
`http://127.0.0.1:3000`。开发时访问 Vite 的端口；生产运行时只访问 Axum 的端口。

### 命令行（CI 与回归）

```text
roxy-arxml.exe --selfcheck
roxy-arxml.exe --import <矩阵.arxml|dbc…>
roxy-arxml.exe --import <矩阵.arxml|dbc…> --generate
roxy-arxml.exe --export-arxml <出.arxml> <矩阵.arxml|dbc…>
roxy-arxml.exe --export-sample <出.arxml>
roxy-arxml.exe --write-matrix <出.arxml> <矩阵.arxml|dbc…>
roxy-arxml.exe --write-sample-matrix <出.arxml>
```

`--import` 在存在 Error 级诊断时以退出码 1 结束，可用作回归检查。多份文件按给出顺序合并成
一张矩阵，对象按 ARXML 路径去重；跨文件引用在全部文件里查找。

## 使用流程

1. `Import Matrix` 选择 ARXML/DBC（可多选），或 `Load Sample`。
2. 在左侧页面按 Networks → ECUs → Frames → PDUs → Signal Groups → Signals → Compu Methods → Units 的顺序检查矩阵。
3. 在 `Mapping Rules` 选择分组、命名、类型映射，设置包路径、接口前缀和排除的 PDU。
4. `Generate Interfaces`：生成 Interface、Data Element、Data Type，并显示逐条报告。
5. 在 `Interfaces / Data Elements / Data Types` 检查结果；类型是按位宽猜测的会标
   `Needs Review`，可一次性 `Confirm N data types`。
6. `Validate`，在 Problems 面板处理 Error/Warning。
7. `Export Preview` 检查将写出的对象和排除原因，然后 `Export ARXML` 下载文件。
8. `Save Matrix` 把当前内存中的通信矩阵写成新的 ARXML；不会覆盖源文件。

内置示例矩阵刻意覆盖完整功能面：44 个全局唯一命名的 Signal、10 个 Frame/PDU、6 个 ECU、4 个 Network（CAN、CAN FD、Ethernet）、4 个 Signal Group，以及独立的 Unit / CompuMethod 目录。它同时包含 Standard / Extended CAN ID、24 字节 CAN FD 帧、Ethernet 帧、LINEAR 和 TEXTTABLE 编码，生成时保持 0 warnings。

页面表格支持按列排序和文本过滤；右侧 `PROPERTIES` 显示所选对象的详情，引用项和
`Used by` 列表均可点击跳转。矩阵对象（ECU、Network、Frame、PDU、Signal、Signal Group）
可以直接 `New` 新建，或从属性面板 `Edit` 修改字段、`Rename` 改名、`Delete` 删除。
Network 的 Cluster 不要求手写字符串：编辑器用 `Medium`（CAN / Ethernet）和 `Nominal bit rate`
生成速率文本；CAN 勾选 `Supports CAN FD` 后，再单独填写 `CAN FD data bit rate`，
表格显示为 `500 kbit/s nominal / 2 Mbit/s data`，不再需要数零。只有选择
“Advanced: raw cluster text”时才直接编辑原文。

Signal 的 `Enumeration / value table` 可以增删值表行：值是原始整数，标签是枚举名。
非空值表会让生成的 Data Type 成为带 `TEXTTABLE` compu method 的枚举类型；值必须唯一，
标签不能为空。值表属于信号（矩阵），Data Types 页展示生成结果的 `Values` 行，确认后
重新生成即可。

默认导出把信号位宽向上取到 8/16/32/64 bit 的 AUTOSAR 平台类型，以便兼容通用工具。
`Mapping Rules` 的 `Preserve exact signal width in numerictype` 开关会改用精确位宽的自定义
`SW-BASE-TYPE`（例如 3 bit 的 `uint3`、12 bit 的 `sint12`），让 Simulink 导入后得到对应的
非标准 `numerictype`。该模式面向 Simulink 工作流，默认关闭；启用后应先在目标 AUTOSAR
导入器中验证。

Frame 编辑器包含名称、网络、CAN ID、Addressing mode（Standard/Extended）、长度、周期、
PDU 映射和 Sender / Receiver 双侧列表；CAN FD 是 CAN network 的属性，由 `Supports CAN FD`
和独立的 data-phase bit rate 表示。

Sender 是分层可多选的：

```text
Frame.senders
  → PDU.senders（只能是所属 Frame senders 的子集）
    → SignalGroup.senders（只能是成员 PDU senders 的并集子集）
      → Signal.senders（仅限不属于 SignalGroup 的 Signal，且是所属 PDU senders 的子集）
```

属于 Signal Group 的 Signal 不单独选择 Sender，而是继承该组的 Sender。
Signal 的物理编码放在 `Computation Method` 的 Linear / Text Table / Units 标签页中，
Scale-Linear 使用同一组 Factor/Offset。PDU 与 Frame 在本模型中是一对一映射。

Units 和 Compu Methods 是与 Signal 同级的独立目录页：

- `Units` 编辑 Short Name、Long Name、Display Name、Factor SI → Unit、Offset SI → Unit；
- `Compu Methods` 编辑名称、Category、Unit 引用、Factor/Offset 和文本表；
- Signal 的 Computation Method 下拉框从目录中选择已有编码，Unit 页从 Unit 目录中选择；
- Signal / Data Type 只保存对 Compu Method 的引用，Unit 又被 Compu Method 引用，避免同一编码和单位被重复定义。

所有改变工程的操作都进入撤销历史，工具栏的 `Undo` / `Redo` 或 `Ctrl+Z` /
`Ctrl+Shift+Z`（`Ctrl+Y`）可以前后移动；在输入框里时保留浏览器原生的文本撤销。

左侧页面栏、右侧属性面板和底部日志栏之间的分隔线可以拖动调整大小，双击分隔线恢复默认布局；
布局保存在浏览器本地。

## 车载以太网

Network 的 `Medium` 可选 `CAN` 或 `Ethernet`。CAN 可以单独勾选 `Supports CAN FD`，
并填写 data-phase bit rate；Ethernet 的 Cluster 同样是结构化编辑，例如：

```text
Ethernet, 100000000 bit/s
```

支持的基本模型：

- 导入 `ETHERNET-CLUSTER`、`ETHERNET-FRAME`、`ETHERNET-FRAME-TRIGGERING`；
- 帧使用 `FRAME-TYPE`（默认 `IEEE802.3`）和 `FRAME-LENGTH`，不使用 CAN ID；
- 帧仍然映射一个 `I-SIGNAL-I-PDU`，信号、PDU、信号组和生成/导出流程与 CAN 共用；
- 写出 `ETHERNET-CLUSTER`、`ETHERNET-FRAME`、Ethernet ECU controller/connector；
- Ethernet 帧最长 9000 字节，PDU 最长 1500 字节。

当前不包含 SOME/IP、服务发现（SD）、TSN、交换机配置，也不把 MAC/VLAN 写进
`ETHERNET-FRAME`：这些属于 Ethernet physical channel/connector 配置，不是信号帧本身。
需要这些能力时应作为独立的服务/网络配置层扩展，而不是塞进帧名称或 PDU 字段。

## AUTOSAR 命名

生成器按 AUTOSAR Classic 平台和 SW-C 建模指南处理名称：

- 短名以字母开头，只含字母和数字，长度 1–128。
- SW-C 命名约定不允许下划线；词边界用大写字母。
- 不添加 `If_`、`CM_`、`DC_`、`P_` 等元素种类前缀。
- 名称大小写不敏感唯一。
- 数据类型名可作为 C typedef；不把 factor/offset 编码进名称。
- 标准包名 `AUTOSAR_Platform` 保留其标准拼写。

源文件中的名称如果必须改写才能写出，报告为 Info `RXA-3210`，并同时给出原名和实际写出的名字。

## HTTP API

| 方法 | 路径 | 作用 |
|---|---|---|
| GET | `/api/state` | 当前工程快照 |
| POST | `/api/undo` | 撤销上一步编辑 |
| POST | `/api/redo` | 重做被撤销的编辑 |
| POST | `/api/sample` | 载入内置示例矩阵 |
| POST | `/api/import` | 上传文件（JSON 中为 Base64 字节） |
| POST | `/api/generate` | 生成接口模型 |
| POST | `/api/validate` | 校验模型 |
| POST | `/api/types/confirm` | 确认猜测的数据类型并重新生成 |
| POST | `/api/types/clear` | 重新标记某个类型待复核 |
| POST | `/api/rules` | 更新映射规则 |
| GET | `/api/rules/options` | 规则选项及其在当前矩阵上的结果 |
| POST | `/api/inspect` | 某个对象的属性分组 |
| GET | `/api/export-plan` | 导出计划、排除项和阻断项 |
| POST | `/api/export` | 生成并返回 ARXML |
| POST | `/api/matrix/save` | 生成并返回新的通信矩阵 ARXML |
| POST | `/api/export-ecus` | 更新导出 ECU 选择 |
| POST | `/api/matrix/rename` | 重命名矩阵对象 |
| POST | `/api/matrix/delete` | 删除矩阵对象 |
| POST | `/api/matrix/create` | 新建矩阵对象 |
| POST | `/api/matrix/update` | 修改矩阵对象字段 |

所有会改变工程的操作返回新的完整快照，前端不需要自行推测变更结果。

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
| RXA-1113 | 文件声明的编码不在支持范围 |
| RXA-1114 | 多个文件出现同名 ARXML 路径，先出现的胜出 |
| RXA-1115 | 本次把哪几份文件当成一张矩阵读取 |
| RXA-1116 | 重新打开工程时发现磁盘上的矩阵已不是生成模型时的那一份 |
| RXA-1117 | 工程里改过的矩阵恢复了，但源文件读不到 |
| RXA-1118 | 工程里改过的矩阵恢复了，同时磁盘上的矩阵文件在保存后被改过 |
| RXA-1119 | PDU 不在 OUT 组里，发送 ECU 由端口方向推导 |
| RXA-1120 | 有多少信号带文本表；生成仍使用原始整数 |
| RXA-1121 | 读到了多少个信号组 |
| RXA-1122 | 信号组成员指向不存在的信号，该成员被丢弃 |
| RXA-1130 | DBC 信号位宽或报文长度超出可写范围，对象不导入 |
| RXA-1131 | DBC 多路复用信号按普通信号导入 |
| RXA-1132 | DBC 的每信号接收者被合并成每 PDU 的并集 |
| RXA-1133 | DBC 报文/节点注释没有字段可放 |
| RXA-1134 | 一条 DBC 消息有多个发送节点，取第一个 |
| RXA-1135 | DBC 说明 CAN FD 但没有 data-phase bit rate，写回只有 nominal CAN cluster |
| RXA-1136 | 同名信号或信号组被改名或取第一个 |
| RXA-1137 | 扩展帧 ID 写回会变成标准帧 |
| RXA-1138 | DBC 属性、初始值、环境变量和信号类型不导入 |
| RXA-1139 | 非 UTF-8 的 DBC 按 GBK/ANSI 或 Windows-1252 读取 |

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
| RXA-2208 | Needs Review | 两个编码得到同名类型，后一个已加序号 |
| RXA-2209 | Info | 这条类型复核决定已经做过，只留记录 |
| RXA-2210 | Changed | 改规则后元素的名字、类型或所属接口与上次不同 |
| RXA-2211 | Needs Review | 类型只按位长和符号猜出，等待确认 |
| RXA-2212 | Needs Review | 当前分组方式这份矩阵无法满足，或帧名重复导致合并 |
| RXA-2213 | Created | 同一基础类型按不同缩放/单位拆成多个类型 |
| RXA-2214 | Info | 同名同编码信号在同一接口里再次出现，只生成一个元素 |

### 校验与导出

| 代码 | 含义 |
|---|---|
| RXA-2100 | 信号没有对应数据元素 |
| RXA-2101 | 源信号已不存在 |
| RXA-2102 | 数据元素没有类型 |
| RXA-2103 | 接口为空 |
| RXA-2104 | 类型仅由位长推导 |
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
| RXA-3208 | 文本表写成了 TEXTTABLE 计算方法 |
| RXA-3209 | 类型同时有文本表和 factor/offset，只写文本表 |
| RXA-3210 | 源文件名称被改写以符合命名规则 |
| RXA-3211 | 保留非标准位宽，写出自定义 SW-BASE-TYPE；确认目标导入器支持 |

### 矩阵写出

| 代码 | 含义 |
|---|---|
| RXA-3300 | 写出汇总 |
| RXA-3301 | 对象因同包重名或命名规则被改名 |
| RXA-3302 | 矩阵有悬空引用，文件不写 |
| RXA-3303 | 信号原来没声明存储类型，按位宽与符号写成平台类型 |
| RXA-3304 | 信号同时有文本表和 factor/offset，只写文本表 |
| RXA-3305 | 单位名改写，原文保留在 DISPLAY-NAME |
| RXA-3306 | 帧没有 PDU，写出空帧 |
| RXA-3307 | 没有可用成员的信号组不写 |
| RXA-3308 | 网络 Cluster 文本不是位率写法，只写介质、不写 SPEED |
| RXA-3309 | 文件不携带 SWC/ECUC、UUID、原路径、初始值、数据约束、传输属性和厂商扩展 |

## 源码结构

```
src/
  main.rs              入口：HTTP 服务 + --selfcheck/--import/--export 等 CLI
  server/              Axum 路由、JSON DTO、静态资源嵌入、HTTP 测试
  model/               领域模型、规则、生成、校验、导出计划、属性面板数据
  arxml/               AUTOSAR Classic ARXML 读取
  dbc_import.rs        Vector DBC 读取
  import.rs            ARXML/DBC 分派
  matrix/              通信矩阵内存编辑（重命名、删除、创建、字段修改）
  matrix_write/        通信矩阵写成 ARXML
  export/              接口模型写成 System Composer 可读的 ARXML
  mock.rs              内置示例矩阵
web/
  src/                 Preact 页面、组件、API 类型
  src/components/      表格、属性面板、规则页、导出预览、报告面板
  src/pages.ts         页面定义与表格行构建
  src/styles.css       手写 CSS
  vite.config.ts       开发代理与生产构建
```

## 测试

```powershell
cargo test --all-targets
cargo check --all-targets
cd web
pnpm run typecheck
pnpm run build
```

后端测试覆盖 ARXML/DBC 读取、矩阵编辑、生成规则、校验、导出引用检查和 HTTP API；
前端由 TypeScript 严格模式检查类型。
