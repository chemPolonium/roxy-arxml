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
  `ROXY_ADDR=0.0.0.0:3000`。服务没有登录或鉴权，这个地址会把编辑 API 暴露给局域网，
  只应在可信网络使用。前端与 API 同源提供，服务不再开启跨域访问。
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

1. `Import Matrix` 选择 ARXML/DBC（可多选），或 `Load Sample`。已导入的 ARXML 工程可以用
   `Add ARXML` 继续追加一个或多个文件。
2. 在左侧页面按 Communication Matrix → Networks → ECUs → Frames → PDUs → Signal Groups → Signals → Compu Methods → Base Types → Units 的顺序检查矩阵。
   Frames / PDUs / Signal Groups / Signals 页共用一条 Scope 栏，可按 Network、ECU 和
   Sent/Received 过滤；范围在页面间保持，`Clear` 清除，右侧显示 `4 of 10 frames` 这样的计数。
3. 在 `Mapping Rules` 选择分组、命名、类型映射，设置包路径、接口前缀和排除的 PDU。
4. `Generate Interfaces`：生成 Interface、Data Element，并为每个 Data Element 生成独立的
   ApplicationDataType，显示逐条报告。
5. 在 `Interfaces / Data Elements / Data Types` 检查结果；类型是按位宽猜测的会标
   `Needs Review`，可一次性 `Confirm N data types`。
6. `Validate`，在 Problems 面板处理 Error/Warning。
7. `Export Preview` 检查将写出的对象和排除原因，然后 `Export ARXML` 下载文件。
8. `Save Matrix` 把当前内存中的通信矩阵写成新的 ARXML；不会覆盖源文件。

底部 `Import Log` 记录本次读取的文件和对象；`Problems` 只列需要处理的 Error/Warning，
Info 级事实留在对应的日志里。

`Add ARXML` 把新文件追加到当前矩阵，而不是替换工程。当前工程优先：已有对象的字段、手工改名、
手工增删和已有关系都保留；按 ARXML 路径匹配已有对象，路径相同的新定义忽略并报告 `RXA-1114`，
没有匹配的新对象及其相关关联才追加。新文件对已有对象内部的映射或关系的修改不会覆盖当前值。
追加后 `Mapping Rules` 和生成对象的手工编辑保留，Stage 回到 `Imported`，`Validate` /
`Export ARXML` 暂时禁用，需要再次 `Generate Interfaces` 才会把新信号加入接口。源 ARXML 文本
保存在当前会话以支持连续追加；DBC 是自包含矩阵，不能用 `Add ARXML` 混合追加。

`Export Preview` 的导出范围至少保留一个 ECU：取消最后一个勾选会被拒绝并提示原因，
因为“一个都不选”在工程文件里表示“全部 ECU”。范围摘要同时给出需要数据映射的应用数据类型数量。
规则输入（包路径或接口前缀）非法时，预览会列出 `RXA-2206` 并禁用导出按钮；即使从工具栏
发起导出，写出也会被拒绝，不会生成带非法 ARXML 名称的文件。

导出的接口文件只包含绑定 interface 所需的内容：Sender-Receiver Interface 及其数据元素、
每个数据元素各自的 ApplicationDataType、同名 ImplementationDataType、基础类型、单位、
计算方法、数据约束和数据映射集。软件组件、端口和内部行为不在这里生成，它们在 Simulink
System Composer 中建立；导出报告的信息行 `RXA-3212` 会说明这一点，并给出组件需要引用的
数据映射集路径。

### 交给 System Composer

- 生成器为每个 Data Element 建立一个独立的 ApplicationDataType；即使两个元素的基础类型和
  编码相同，也不共享类型，便于逐个元素修改而不影响其他元素。类型名取信号的语义名（如
  `EngineSpeed`）；基础类型和位宽只写在同名实现类型上。每个应用类型都配一条
  `DATA-TYPE-MAP`，枚举、单位和 factor/offset 都写在应用类型上。
- 在 System Composer 中建立组件并把 `DATA-TYPE-MAPPING-REF` 指向
  `<包路径>/DataTypeMappings/RoxyDataTypeMappings`，应用数据类型才能参与代码生成。
- 报告里的 `RXA-3212` 列出本文件没有组件这一事实，并写明映射集的完整路径。

内置示例矩阵刻意覆盖完整功能面：44 个全局唯一命名的 Signal、10 个 Frame/PDU、6 个 ECU、4 个 Network（CAN、CAN FD、Ethernet）、4 个 Signal Group，以及独立的 Unit / CompuMethod 目录。它同时包含 Standard / Extended CAN ID、24 字节 CAN FD 帧、Ethernet 帧、LINEAR 和 TEXTTABLE 编码，生成时保持 0 warnings。

页面表格支持按列排序和文本过滤；右侧 `PROPERTIES` 显示所选对象的详情，引用项和
`Used by` 列表均可点击跳转，能指向另一个对象的名称也显示为链接。表格行和
Communication Matrix 的消息也支持右键菜单：`Edit` / `Rename` / `Copy name`，打开关联的
Frame、PDU、Secured payload、Data Element、Data Type 或 Interface，按 Network/ECU 设置
Scope，显示某个 PDU 的信号，或从 Data Type / Unit / Base Type 反查使用它的对象。菜单在
视口边缘会向内收，方向键移动，Escape、点击空白或窗口变化关闭；删除仍在菜单最后并保留确认。

AUTOSAR 中给人看的说明用 `DESC`（`MULTI-LANGUAGE-OVERVIEW-PARAGRAPH`，语言段落如 `L-2`），
`LONG-NAME` 是人类可读名称，`ANNOTATIONS` 用于结构化/工具特定附加信息。本工具在 Properties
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

`Communication Matrix` 页按 `Frame_ECU_Relation` 把通信摊成 ECU × ECU 网格：行是发送方，
列是接收方，蓝色信封格显示该方向上的 Frame 数量。Frame 的接收方来自它承载的 PDU 的接收方
（当前模型一个 Frame 承载一个 PDU）。选中格子后列出 Frame 及其 PDU、Network、长度、周期和
信号数，点 Frame 名称进入 Frame 检查器。ECU 发给自己的通信不占格子；缺少发送方或接收方的
Frame 不会悄悄消失，而是列在页尾 `Frames outside the matrix`，点击同样跳到 Frame。
矩阵由后端从当前 Frame 的 sender/receiver 推导，页面上的数量与 Frame 页一致。
矩阵对象（ECU、Network、Frame、PDU、Signal、Signal Group）
可以直接 `New` 新建，或从属性面板 `Edit` 修改字段、`Rename` 改名、`Delete` 删除。
Network 的 Cluster 不要求手写字符串：编辑器用 `Medium`（CAN / Ethernet）和 `Nominal bit rate`
生成速率文本；CAN 勾选 `Supports CAN FD` 后，再单独填写 `CAN FD data bit rate`，
表格显示为 `500 kbit/s nominal / 2 Mbit/s data`，不再需要数零。只有选择
“Advanced: raw cluster text”时才直接编辑原文。

`Compu Methods` 的 `Text Table` 和 `Linear + Text Table` 可以增删值表行：值是原始整数，
标签是枚举名。后者把值表写成精确例外，其余原始值仍按 Factor/Offset 线性换算。
非空值表会让使用该方法的生成 Data Type 成为带 `TEXTTABLE` compu method 的枚举类型；
值必须唯一，标签不能为空。值表属于共享的 Compu Method，Data Types 页展示生成结果的
`Values` 行，确认后重新生成即可。

默认导出把信号位宽向上取到 8/16/32/64 bit 的 AUTOSAR 平台类型，以便兼容通用工具。
`Mapping Rules` 的 `Preserve exact signal width in numerictype` 开关会改用精确位宽的自定义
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
Save Matrix 写回 `CONTAINER-I-PDU`（含 `HEADER-TYPE`、`RX-ACCEPT-CONTAINED-I-PDU`）、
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
每个 selector code 对应的信号；`Export Preview` 的 `Multiplexed variants` 面板同样按分支列出
将写出的信号。选择器条件尚未作为接口门控，需要在 System Composer 组件中按选择器值选择分支。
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
Compu Method 的上下限。未声明量程的信号 `min`/`max` 为空，Properties 显示 `not specified`，
编辑框保持空白；不能把 Compu Method 的 offset 当成上下限。编辑时两侧可以同时填写，也可以只
填一侧表示无界；全空表示未声明。未声明量程的信号不写 `LOWER-LIMIT` / `UPPER-LIMIT`，保持
开区间，避免被当成只允许一个原始值。换算得到的数值按 15 位有效数字写出，不带二进制浮点尾巴
（例如 102.3 不会写成 102.30000000000001）。导出接口时，数据元素的信号声明了量程，就把物理
范围、开闭区间和单位写进该应用类型的 `DATA-CONSTR`；没有量程就保持开区间，不把未声明的边界
当成事实。导入时会用 `RXA-1149` 报告下限高于上限、开区间上下限相等、原始范围超出信号位宽或
初始值越界。同一套检查也在 Signal 保存后和每次生成前运行：导入、编辑和生成不会各用一套标准。
保存不会被这类问题阻断，Problems 中不会因阶段不同重复同一信号的范围问题；生成报告另以
`Needs Review` 列出并进入复核队列，但不会在 Problems 中重复计数。初始值按 factor/offset 换算成物理值后与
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

所有改变工程的操作都进入撤销历史，工具栏的 `Undo` / `Redo` 或 `Ctrl+Z` /
`Ctrl+Shift+Z`（`Ctrl+Y`）可以前后移动；在输入框里时保留浏览器原生的文本撤销。

左侧页面栏、右侧属性面板和底部日志栏之间的分隔线可以拖动调整大小，双击分隔线恢复默认布局；
布局保存在浏览器本地。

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

- 导入 `ETHERNET-CLUSTER`、`ETHERNET-FRAME`、`ETHERNET-FRAME-TRIGGERING`；
- 同时识别并写回标准的 `GENERIC-ETHERNET-FRAME`、`USER-DEFINED-ETHERNET-FRAME` 和
  `IEEE-1722-TP-ETHERNET-FRAME`；这些帧没有 PDU，只作为帧列出（`RXA-1141`）；
- 帧只使用 `FRAME-LENGTH`，不使用 CAN ID；AUTOSAR 的 `ETHERNET-FRAME` 没有
  `FRAME-TYPE`，本工具不再写这个标签，`frame_type` 只作为导入后的显示标签；
- 帧仍然映射一个 `I-SIGNAL-I-PDU`，信号、PDU、信号组和生成/导出流程与 CAN 共用；
- 写出 `ETHERNET-CLUSTER`、`ETHERNET-FRAME`、Ethernet ECU controller/connector；
- Ethernet 帧最长 9000 字节，PDU 最长 1500 字节；
- Ethernet Network 可填写多个逗号分隔的 `VLAN ID`（0..4095，空表示 untagged）；每个 VLAN
  写成一个独立的 `ETHERNET-PHYSICAL-CHANNEL/VLAN-CONFIG/VLAN-IDENTIFIER`；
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
仍把这一帧→PDU 链接写进文件，并在 Matrix Log 中用 `RXA-3310` 说明；严格的以太网通信应在 ECU
配置中用 `SocketAddress` / `SoAd` 描述 PDU 交换。

`EthernetCluster` 的 baudrate 对以太网没有意义；链路速率由 CouplingPort 的 physical layer 决定。
本工具把可识别的速率映射为 PHY 并写到每个 Ethernet ECU 的 coupling port；无法映射时不再写
cluster `SPEED`，并在 Matrix Log 中用 `RXA-3308` 说明。
Generic / User-defined / IEEE1722 帧按标准标签写回；IEEE1722 会保留 relative representation time、
stream identifier、sub-type 和 version。无法识别的类型标签才退回基础 `ETHERNET-FRAME`，由 `RXA-3311` 记录。
一个 Ethernet cluster 的多个 VLAN 会全部导入，并分别写成物理通道；同一帧如果在多个 VLAN 上
触发，当前模型只能保留第一个，并由 `RXA-1143` 说明。导入时会读取每个 ECU coupling port 的
VLAN memberships 和 default VLAN；矩阵没有成员信息时按旧行为给每个 ECU 全部 VLAN、第一个为
default。无标签（untagged）membership 当前不建模，导入时由 `RXA-1147` 说明。

当前不包含 SOME/IP、服务发现（SD）、TSN、交换机配置、IP/socket 和完整 CouplingPort 拓扑。
VLAN 属于 physical channel，帧记录其 triggering 使用的 VLAN；MAC 属于 Ethernet controller。

## AUTOSAR 命名

生成器按 AUTOSAR Classic 平台和 SW-C 建模指南处理名称：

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

## HTTP API

| 方法 | 路径 | 作用 |
|---|---|---|
| GET | `/api/state` | 当前工程快照 |
| POST | `/api/undo` | 撤销上一步编辑 |
| POST | `/api/redo` | 重做被撤销的编辑 |
| POST | `/api/sample` | 载入内置示例矩阵 |
| POST | `/api/import` | 上传文件（JSON 中为 Base64 字节） |
| POST | `/api/import/add` | 追加 ARXML 文件并合并进当前矩阵 |

导入请求的 JSON 体允许到 128 MiB（Base64 编码后），避免大型矩阵或多文件追加被 Axum 默认的
2 MiB 请求体限制截断。前端与 API 同源，服务不再返回跨域许可头。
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
| POST | `/api/element/update` | 修改生成的数据元素（名称、接口、类型、备注） |
| POST | `/api/interface/update` | 重命名生成的接口 |
| POST | `/api/data-type/update` | 修改生成的数据类型（名称、基础类型、单位、缩放） |
| POST | `/api/description` | 修改任一对象的 AUTOSAR DESC 说明 |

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
| RXA-1141 | 标准 Ethernet 帧类型（Generic/User defined/IEEE1722）或未映射 PDU 的以太网帧，只保留显示、不产生信号 |
| RXA-1142 | Ethernet VLAN ID 超出 0..4095、PHY 未知，或 ECU MAC 不是合法 unicast EUI-48；导入时忽略 |
| RXA-1143 | 同一 Ethernet 帧在多个 VLAN 上触发；当前模型保留第一个 |
| RXA-1144 | 一个 COMPU-METHOD 有多个 linear scale；接口类型只能携带一个，取第一个 |
| RXA-1145 | Frame 的 `PDU-TO-FRAME-MAPPING` 起点不是字节对齐或 PDU 放不进 Frame；按 bit 0 读取 |
| RXA-1146 | Multiplexed-I-PDU 结构无效：选择器、动态/静态子 PDU、选择器值或选择器信号 |
| RXA-1147 | ECU CouplingPort 的 VLAN 成员或默认 VLAN 引用无效；无标签成员当前不建模，导入时忽略 |
| RXA-1148 | SecuredIPdu 结构无效：payload 引用或类型、长度、与 Frame 映射的关系不合法 |
| RXA-1149 | 信号 DATA-CONSTR/CompuMethod 范围无效：下限高于上限、开区间上下限相等、原始范围超出信号位宽或初始值越界；导入、保存和生成共用同一条检查 |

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

### 校验与导出

| 代码 | 含义 |
|---|---|
| RXA-2100 | 信号没有对应数据元素 |
| RXA-2101 | 源信号已不存在 |
| RXA-2102 | 数据元素没有类型 |
| RXA-2103 | 接口为空 |
| RXA-2104 | 类型仅由位长推导 |
| RXA-2105 | 同一 SystemSignal 的多个 I-Signal 实例在长度、符号或编码上不一致；扇出应表示同一逻辑信号 |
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
| RXA-3210 | 源文件名称被改写以符合命名规则 |
| RXA-3211 | 保留非标准位宽，写出自定义 SW-BASE-TYPE；确认目标导入器支持 |
| RXA-3212 | 文件不含应用组件；组件在 System Composer 中建立，并让其数据映射引用指向数据映射集 |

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
| RXA-3309 | 文件不携带 SWC/ECUC、UUID、原路径、初始值、数据约束、传输属性和厂商扩展 |
| RXA-3314 | SecuredIPdu 结构无效：无 payload、payload 类型或 Frame 关系不合法、长度不足或认证信息装不下 |
| RXA-3310 | EthernetFrame 的 PDU 映射是本工具的往返扩展；AUTOSAR 要求以太网 PDU 走 SocketAddress/SoAd |
| RXA-3311 | 无法识别的 Ethernet 帧类型标签按基础 ETHERNET-FRAME 写出 |
| RXA-3312 | 以太网 ECU 没有 MAC 地址；写出的 Ethernet controller 不带 MAC |
| RXA-3313 | ECU VLAN 成员/默认 VLAN 非法，或帧的发送/接收 ECU 不是该帧 VLAN 的成员 |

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
