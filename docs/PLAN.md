# 目标、范围与进度

本文件是项目唯一的“目标与状态”来源。此前分散的定位、路线图、能力边界、进度和验收文档
已合并到本文件与 [ACCEPTANCE.md](ACCEPTANCE.md)。功能、页面操作、API 和诊断码见
[README](../README.md)。

工作项统一用 **G1–G8** 编号，不再使用能力分层和阶段两套编号。状态只用五种：
**已完成 / 部分完成 / 进行中 / 未开始 / 待确认**。

## 1. 定位

Roxy ARXML 是 **AUTOSAR Classic 的整车通信矩阵主数据工作台**：在工具内维护 CAN、CAN FD、
FlexRay 和车载以太网通信，导入供应商 ARXML/DBC，按规则生成 MATLAB System Composer 端口
绑定所需的 Interface，并按网络输出 DBC、按范围输出 matrix ARXML。

在新工具链中，本工具取代 DaVinci Developer 的位置，排在 System Composer 之前：

```text
旧流程：DaVinci Developer → Simulink → DaVinci Configurator
新流程：roxy-arxml → System Composer → Simulink → DaVinci Configurator
```

职责按以下顺序判定，冲突时以靠前的规则为准：

1. **System Composer 能做的，本工具不做。** SWC、组件、端口、端口绑定、软件架构和内部行为
   全部留给 System Composer；本工具不生成 SWC，只读取它导出的 SWC ARXML 做端口对比。
2. **进入 DaVinci Configurator 之前，System Composer 和 Simulink 做不到的，本工具都要做。**
   通信矩阵、供应商导入/对比/合并、Interface 与数据类型材料、ECU Extract、DBC、matrix ARXML、
   PDU 级网关路由，以及 DaVinci 需要但上游不产生的通信描述，都属于本工具的交付范围。
3. **AUTOSAR 有规定、实际用得很少，且 System Composer/Simulink 都不支持的特性，先搁置。**
   不为其扩展模型、页面或导出；只在报告中说明未携带，等目标项目确认需要时再评估。

职责划分：

| 能力 | 归属 | 本工具 |
|---|---|---|
| SWC、组件、端口、端口绑定、软件架构、内部行为 | System Composer | 不生成；只读 SWC ARXML 做端口对比 |
| Simulink 模型、C 代码生成 | Simulink | 不做 |
| ECUC/BSW/RTE/OS 配置、ECU 代码、编译与烧写 | DaVinci | 不做 |
| 通信矩阵、供应商合并、Interface/类型材料、ECU Extract、DBC、matrix ARXML | 本工具 | 做 |
| PDU 级网关路由、SecOC 结构、E2E/NM/PNC 声明、SOME/IP SD 部署 | 本工具（上游缺口） | 待补 |
| TSN/gPTP、交换机拓扑、VLAN QoS、可变长数组等少见特性 | 搁置 | 不做 |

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

与旧流程的差别：SWC 不再由 DaVinci Developer 建立，而由 System Composer 根据本工具给出的
接口、数据类型和 ECU 端口映射建立。因此本工具不提供 SWC 编辑器，也不生成组件和端口绑定；
它提供组件可以直接引用的接口材料，以及 DaVinci 需要、但上游两个工具都不产生的通信描述。

## 3. 范围

### 范围内

- **通信矩阵**：CAN/CAN FD/FlexRay/Ethernet、Network/ECU、Frame/PDU/Signal、Signal Group、
  ContainerIPdu、Multiplexed I-PDU、Secured I-PDU、VLAN/PHY/MAC、SoAd/SocketAddress/
  IPv4/Connection Bundle/PDU 路由、SOME/IP 服务实例、PDU 级网关路由。
- **供应商输入与变更**：ARXML/DBC 导入与追加、按对象名/路径合并、对象级/字段级对比、选择性合并、
  供应商来源与指纹、基线差异。
- **接口材料**：Sender-Receiver Interface、Client-Server Interface（SOME/IP method 和
  field getter/setter）、Data Element、ADT/IDT、DATA-TYPE-MAP、基础类型、单位、
  CompuMethod、数据约束、命名和映射规则；固定长度数组、record 和枚举按供应商原样透传，
  不在本工具另建类型编辑器。
- **DaVinci 前置通信描述（上游缺口）**：E2E Profile/E2E 保护、NM-PNC 声明、PDU 路由、
  SecOC 结构属性、SOME/IP 服务实例与 SD 部署，以及 System Composer 能导入但自身不产生的
  类型材料。这些是 System Composer 和 Simulink 做不到、进入 DaVinci 之前缺一不可的部分，
  落地顺序按 DaVinci 验收结果排。
- **交付物**：按网络/ECU 导出 DBC、matrix ARXML、ECU Extract、Interface ARXML、
  ECU port map、traceability 和差异 CSV。
- **诊断**：导入、生成、校验、矩阵写出和 DBC 写出都有报告；未携带的字段必须出现在报告中。

### 范围外

- SWC、组件、端口、内部行为和端口绑定：全部由 System Composer 定义；旧流程中这一步在
  DaVinci Developer 完成，新流程由 System Composer 承担。
- System Composer 已覆盖的建模能力：组件与端口编辑、端口绑定、软件架构、内部行为和数据
  类型字典编辑器；本工具只提供它们消费的接口材料和类型透传。
- ECUC、BSW、OS、RTE 配置和 ECU 代码：全部由 DaVinci 根据 Simulink ARXML + C 代码生成。
- 编译、烧写、HIL。
- 需求管理、E/E 架构、线束、几何布置和硬件设计。
- 少见且 System Composer/Simulink 都不支持的 AUTOSAR 特性：TSN/gPTP、交换机拓扑、
  VLAN QoS、可变长数组、序列化/联合类型等。先搁置，不为其扩展模型、页面或导出。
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
| **G1** | 通信矩阵主数据 | **已完成** | CAN/CAN FD/Ethernet/FlexRay、Frame/PDU/Signal、Container/Multiplexed/SecOC、SoAd、SOME/IP 服务实例、PDU 级网关、供应商导入/对比/合并、DBC 导出、matrix ARXML、ECU Extract/ECU DBC。SOME/IP 部署和网关路由不写 matrix ARXML（`RXA-3319`/`RXA-3320`），留在工程、CSV 和 interface 导出。 | 真实供应商语料回归见 7.3；E2E/NM 见 7.2。 |
| **G2** | System Composer 接口材料 | **已完成** | Sender-Receiver 与 Client-Server Interface、ADT/IDT/DATA-TYPE-MAP、Unit/线性 CompuMethod/Range、命名规则、手工修改保留、ECU port map、traceability、interface drift、SWC 端口对比、baseline。 | MATLAB R2025b 已导入 14 个 DataInterface 和 2 个 ServiceInterface；C/S 参数当前只支持 primitive 标量。 |
| **G3** | 结构化类型与枚举保真 | **部分完成** | 固定长度数组、record/Bus、枚举/值表、C/S 参数数组/record/多参数、async operation、field notifier。固定数组/record 在 R2025b 上已被接受为 `ValueType`/`StructType`；导入已用 `RXA-1162` 报告结构化类型，生成用 `RXA-2217` 跳过，不再伪造成标量；R2026b 已用 `samples/structured-interface.arxml` 和验收脚本确认数组→`ValueType [4 1]`、record→`Bus`。 | 上限是供应商 ARXML 中已有的定义：下一步按已验证的形状实现透传与导出，让本工具写出的接口能被 R2026b 导入成同样的 ValueType/StructType，再做端口绑定；可变长数组按规则 3 搁置。 |
| **G4** | DaVinci 交付验收 | **部分完成** | matrix ARXML 的 XSD/DaVinci 导入、ECU Extract、ECU DBC；导出 schema 选项已完成（R21-11 / R23-11 / AUTOSAR 4.3.1，写到 matrix 和 interface ARXML）。4.3.1 FlexRay ARXML 通过 AUTOSAR 4.3.1 XSD，CANoe 12 `Databases.Add` 成功，AUTOSAR Explorer 可读 frame/schedule/PDU/signal。 | 本机无 DaVinci；MATLAB XSD 已通过，AUTOSAR 4.3.1/CANoe 已回填。按 [ACCEPTANCE.md](ACCEPTANCE.md) 在 DaVinci 目标环境继续。 |
| **G5** | DaVinci 前置补齐 | **部分完成** | 信号级网关（转发改名/缩放）已完成；E2E Profile/NM-PNC 声明、gateway/PduR、SOME/IP SD 部署写回、SecOC/E2E/NM 的标准表达、AUTOSAR schema/版本校验待做。按新定位，这些是 System Composer 和 Simulink 不产生、DaVinci 又需要的通信描述，属于必须补齐项，不再是可选项。 | 按 DaVinci 验收结果确定元素和顺序；先补 DaVinci 能直接消费的最小集。 |
| **G6** | 供应商与变更 | **部分完成** | 供应商版本/指纹、对象级对比、选择性合并、冲突预检、**字段级合并**（Changed 对象可只取部分字段）、矩阵 ARXML 往返保留计算方法名称已完成；三方合并、大矩阵性能、按网络/供应商导出与来源/基线待补。 | Vector 样例已用于 FlexRay 往返验证；三方合并与大矩阵性能见 7.3。 |
| **G7** | 工程化与质量 | **部分完成** | 工程文件保存/打开已完成（`.roxyproj` 下载/上传，打开后清空撤销历史）；自动保存、CLI/CI、真实语料、大矩阵性能/确定性/恢复、UI 回归、文档同步待补。 | 打开工程可恢复矩阵、规则、接口模型、基线和供应商记录；UI 双视口/明暗回归待做，自动保存/崩溃恢复仍未实现。 |
| **G8** | 条件能力 | **部分完成** | FlexRay 手工建模、多 PDU/帧、ARXML 4.3.1 写出与**读回**、FIBEX 3.1.0（静态段 + 动态段 frame triggering + ECU/controller/connector/frame port）已落地。ARXML 通过 AUTOSAR 4.3.1 XSD；CANoe 12 `Databases.Add` 成功；AUTOSAR Explorer 读出 frame、schedule、PDU、signal。FlexRay 导入支持簇参数（含 macrotick→µs 换算）、slot/base cycle/cycle repetition、A/B 通道合并和 COMM-CONNECTORS 归属，Save→Import 往返有测试覆盖；调度冲突校验会阻断有歧义的矩阵/FIBEX 写出；CANoe 12 GUI 在 FlexRay Simulated Bus 上读出 A/B 通道、cycle multiplexing 和信号值。FIBEX 通过 Vector FIBEX Explorer 检查器（0 errors / 0 warnings）；CANoe GUI 可导入 FIBEX 并启动模拟测量，但 COM `Databases.Add` 仍 `E_FAIL`。LIN/LDF 待确认，以太网高级能力按规则 3 搁置，SOME/IP SD 部署见 G5。 | 剩余项见 7.1；LIN/以太网高级能力见 7.4。 |

## 5. 当前状态

- **版本**：`v0.4.0`（2026-12-11）。
- **最新提交**：`v0.4.0` 发布：单位短名大小写冲突检查（`RXA-2110`/`RXA-3214`）、单位合并、
  公开合成矩阵夹具与测试；此前 `v0.3.0` 发布：结构化类型诊断、R2026b 数组/record 夹具、
  新工具链定位与应用图标；再此前 `25b6e1c` 矩阵 ARXML 输出变化文档、`b014ab2` 计算方法量程后缀缩短、
  `b58f64d` SYSTEM-SIGNAL 往返保持缺失、`e3fb404` 保留 COMPU-METHOD 名称、
  `5935008` 供应商字段级合并、`cb4e415` FlexRay 调度校验、`2c5adff` 工具栏菜单与中文化、
  `7fa8543` 文档合并、`7f64e34` FlexRay 导入支持、`db6775c` 全局搜索、
  `5d3b2eb`/`c40564b` 可视化与 UI 精修、`8de7103` FlexRay `CHANNEL-NAME` 修复、
  `2b49bb9` AUTOSAR 4.3.1 输出模式。
- **定位**：工具链改为 roxy-arxml → System Composer → Simulink → DaVinci Configurator，
  三条职责规则见第 1 节；G3/G5 的取舍按新规则重排。
- **验证**：`cargo test --all-targets` **368 passed / 0 failed**；旧 Preact/Vite 前端与 `--web`
  Axum 服务已移除，不再需要 `npx tsc` 或 `vite build`。
- **已完成**：G1、G2；G6 的字段级合并；G7 的工程保存/打开；7.0 的工具栏菜单与中文化、
  应用图标（exe + favicon）、单位短名冲突检查与合并；7.1 的 FlexRay 调度校验、CANoe GUI
  读信号和 FIBEX GUI 导入；
  G3 的结构化类型识别与 R2026b 夹具验收（1.1.1）。
- **部分完成**：G3（结构化类型已识别并报告，透传与导出未做）、G4（本机部分）、
  G5（信号级网关完成）、G6（三方合并待做）、G7、G8。
- **外部依赖**：G4 DaVinci 验收、G5 剩余项和 G3 端口绑定验证依赖仓库外条件。

## 6. 验收状态

外部工具的验收记录集中在 [ACCEPTANCE.md](ACCEPTANCE.md)，本节只给结论：

| 目标工具 | 状态 | 结论 |
|---|---|---|
| MATLAB（System Composer） | 已通过（R2025b + R2026b 夹具） | Interface ARXML 导入 14 个 DataInterface + 2 个 ServiceInterface；matrix ARXML 无 XSD 错误、无工作区更改；R2026b 把数组/record 夹具导入为 `ValueType`/`Bus`，见 1.1.1 |
| Vector CANoe 12（ARXML） | 已通过 | AUTOSAR 4.3.1 matrix ARXML `Databases.Add` 成功；AUTOSAR Explorer 能展开 frame/schedule/PDU/signal |
| Vector CANoe 12（FIBEX 3.1） | 已通过（GUI） | `Database → Add` 无报错，FIBEX Explorer 读出 5 帧/调度，Simulated Bus 可启动测量；COM `Databases.Add` 仍 `E_FAIL`；Vector FIBEX Explorer 检查器 0 errors / 0 warnings |
| CANoe GUI 读信号 | 已通过 | FlexRay Simulated Bus 上读出 slot 10 的 cycle multiplexing（cycle 27/28 交替）、slot 12 的 A/B 通道分帧和动态段 slot 110；5 个信号在 Graphics 中递增 |
| DaVinci Configurator | 未验收 | 本机无 DaVinci，夹具和步骤见 [ACCEPTANCE.md](ACCEPTANCE.md) |

## 7. 路线图与待办

按当前优先级排列；状态只用 **已完成 / 进行中 / 未开始 / 待确认**。

### 7.0 最近完成

| 项 | 状态 | 说明 |
|---|---|---|
| 工具栏菜单与中文化 | 已完成 | 顶栏改为 `工程 / 导入 / 导出` 菜单，撤销/重做改为图标按钮；页面、表格和属性面板统一中文标签；属性面板与报告面板可折叠，窄窗口自动收起属性面板，Error 自动展开报告；文档截图同步重拍 |
| 结构化类型识别（G3 第一步） | 已完成 | 导入遇到 `APPLICATION-ARRAY/RECORD-DATA-TYPE` 或 `CATEGORY=ARRAY/STRUCTURE/UNION` 的实现类型时，用 `RXA-1162` 报告类型名和路径；生成用 `RXA-2217` 跳过该信号，不再按位宽伪造成标量；`structured_type` 随编辑后的工程保存和恢复；R2026b 夹具已确认数组/record 的目标形状（1.1.1） |
| 应用图标 | 已完成 | 根目录 `roxy-arxml.ico` 由 `build.rs` + `embed-resource` 写入 Windows 可执行文件，也作为 canvat 原生窗口图标使用；浏览器 favicon 随旧前端移除 |
| 单位短名冲突与合并 | 已完成 | 导出按 CONSTR_2508 忽略大小写保证单位短名唯一（`RXA-3214`）；`校验` 面板提前报告 `RXA-2110`；单位编辑器提供“合并到另一个单位”，转移 Compu Method、Signal 和数据类型引用后删除源单位，SI 换算不同时拒绝合并 |
| AUTOSAR schema 测试期校验 | 已完成 | 测试引入 `autosar-data-specification` dev-dependency，按文件声明的 XSD 版本校验 `samples/*.arxml` 与生成的 interface/matrix ARXML 的元素、属性、重数、枚举/模式和 `SHORT-NAME`；据此修正了合成矩阵中 `AR-PACKAGE` 与 `CAN-FRAME-TRIGGERING` 的层次 |
| AUTOSAR 语义测试期校验 | 已完成 | 测试引入 `autosar-data` / `autosar-data-abstraction` dev-dependency，严格加载样本与生成的 interface/matrix ARXML，检查加载 warning、断引用和版本兼容性，并用类型化 API 对照集群/帧/PDU/信号/数据类型/单位/接口/服务/ECU；显式断言 Ethernet Frame 不在抽象 `Frame` 内、样例生成矩阵中 9 个原始 `I-SIGNAL-GROUP` 归一化为 5 个逻辑组，同时修正了 CAN/Ethernet cluster 的 SYSTEM 引用路径与 FlexRay 的 `CYCLE-REPETITION` 枚举名 |
| canvat 原生窗口迁移 | 已完成 | 引入 GitHub `canvat` 固定提交 `df60b52`（v0.14.0，`window` 特性，与 `roxy-can` 一致），原生窗口成为唯一 GUI：集成无边框窗口 chrome（最小化/最大化/关闭、原生拖动/贴靠/阴影、窗口拖动区）、菜单/命令面板/全局对象搜索/动态右键菜单、`LayerStack` 浮层与嵌套下拉/多选、弹窗窗口自身不透明覆盖且窗口外界面保持原色、三态表头排序、表格整行交替底色与列分隔规则、`Theme` / `ThemePalette` Roxy / Orange / Dark 主题切换（默认 Roxy，视图菜单 / 命令面板 / Ctrl+T）、精准触控板滚轮与横向滚轮、统一 3 行/列滚轮步进、页面列表原生鼠标控制、表格 resize 指针辅助、自动列宽、双击表头分隔线自适应左列与裁剪感知单元格文本渲染、虚拟表格与连续横向滚动、矢量滚动条与 `BarStyle` 进度条、`SplitState` 可拖拽分栏、零格矢量分隔线与右上角缩放握柄(低优先级内容认领)及折叠、`MarkdownDocument` 报告/校验/导出内容、`TooltipState` 单元格提示、`ConfirmDialog` 删除/退出确认、供应商差异列表 `TableState`、窗口位置尺寸持久化与背景色同步、过滤排序与范围筛选(输入框原生鼠标选区)、属性 Inspector 超链接与 `ScrollAreaState` 滚动、报告标签、文件对话框/拖放、关闭确认、后台唤醒；全部 22 个页面、矩阵/目录/生成模型/SoAd/SOME/IP/网关编辑器、规则编辑、供应商对比合并、接口/SWC 对比、基线/可追溯性/范围与 ECU 导出均已实现；`--web`、Axum 服务、`web/`、`rust-embed` 已移除，`src/server/` 仅作测试期接口契约夹具。未使用 0.7–0.10 的 BigText、像素文字、离屏 PNG、代码编辑器、文件夹选择、TreeState 等无关能力。详见 [MIGRATION.md](MIGRATION.md) |

下一步的起点仍是 7.1 的 **FlexRay controller 参数展开**；7.1 完成后按新定位转向 7.2 的
**数组/record 透传（G3）** 和 **E2E/NM/PNC、SOME/IP SD 补齐（G5）**，再到 7.3 的工程化项。

### 7.1 FlexRay 收尾（G8）

| 项 | 状态 | 说明 |
|---|---|---|
| FlexRay 手工建模与多 PDU/帧 | 已完成 | 簇参数、slot/base cycle/repetition、A/B 通道 |
| ARXML 4.3.1 写出 | 已完成 | `AUTOSAR_00044.xsd` XSD 0 errors，CANoe `Databases.Add` 成功 |
| ARXML 4.3.1 读回 | 已完成 | 簇参数（macrotick→µs）、slot/base cycle/repetition、A/B 合并、COMM-CONNECTORS 归属；`导出矩阵 ARXML` → `导入矩阵` 往返有测试 |
| FIBEX 3.1.0 导出 | 已完成 | Vector FIBEX Explorer 检查器 0 errors / 0 warnings |
| 信号 / 槽位可视化 | 已完成 | 位布局 + PDU 色带 + 高亮；FlexRay slot × cycle 调度表 |
| 静态段调度冲突校验 | 已完成 | 同 slot 周期/通道重叠、slot 越界或无动态段、带 Message ID 的帧占用静态 slot、base cycle 与 repetition 不匹配；`RXA-2106`–`RXA-2109` 进 `问题` 面板，并阻断矩阵 ARXML/FIBEX 写出，模型与 HTTP 测试覆盖 |
| CANoe GUI 读信号验收 | 已完成 | FlexRay Simulated Bus 上确认 slot 10 的 cycle multiplexing、slot 12 的 A/B 通道和动态段 slot 110；信号在 Graphics 中递增；记录见 [ACCEPTANCE.md](ACCEPTANCE.md) |
| FIBEX 3.1 的 CANoe 兼容性 | 已完成 | GUI `Database → Add` 无报错，FIBEX Explorer 读出 5 帧，Simulated Bus 上启动测量；COM 仍 `E_FAIL`，不需要 FIBEX 2.0 模式；记录见 [ACCEPTANCE.md](ACCEPTANCE.md) |
| FlexRay controller 参数展开 | 未开始 | ARXML/FIBEX 的 controller 时序仍是簇级默认值 |

### 7.2 依赖外部环境的项

| 项 | 状态 | 说明 |
|---|---|---|
| DaVinci 验收（G4） | 未开始 | 按 [ACCEPTANCE.md](ACCEPTANCE.md) 在装有 DaVinci 的环境导入 ECU Extract/DBC |
| 数组/record 透传与导出（G3） | 进行中 | 导入已识别并告警（`RXA-1162`）、生成已跳过（`RXA-2217`）；R2026b 夹具已确认目标形状（数组 `ValueType [4 1]`、record `Bus`），下一步按此实现透传导出，可变长数组仍搁置 |
| E2E/NM/PNC、SOME/IP SD 写回（G5） | 未开始 | 按规则 2 必做：System Composer 和 Simulink 不产生这些描述，DaVinci 又需要；元素与顺序按 DaVinci 验收确认 |

### 7.3 工程化与质量（G6/G7）

| 项 | 状态 | 说明 |
|---|---|---|
| 工程保存/打开（`.roxyproj`） | 已完成 | 含矩阵、规则、接口模型、基线、供应商记录和布局 |
| 自动保存 / 崩溃恢复 | 未开始 | 目前只能手工下载工程文件 |
| CLI/CI 工程入口 | 未开始 | 现有容器只支持导入、生成和导出 |
| 字段级/三方合并 | 部分完成 | 字段级已完成：Changed 对象可展开勾选字段，按字段应用并保持主数据其余字段；三方合并需要保存矩阵基线，仍未开始 |
| 大矩阵性能基准 | 未开始 | 还没有基准语料和耗时门槛 |
| UI 双视口/明暗回归 | 未开始 | 现有截图只在 1440×900 生成 |

### 7.4 待确认与搁置

| 项 | 状态 | 说明 |
|---|---|---|
| LIN / LDF | 待确认 | System Composer/Simulink 不支持 LIN；目标项目若有 LIN 段，按规则 2 由本工具补 |
| 以太网高级能力（TSN、gPTP、交换机拓扑） | 待确认 | 按规则 3 搁置：System Composer/Simulink 均不支持，ECU 生成也很少需要，不扩展模型和导出 |
| 可变长数组、序列化/联合类型 | 待确认 | 按规则 3 搁置：R2025b 拒绝可变数组，AUTOSAR 有定义但实际很少用 |

### 7.5 排序原则

1. **System Composer 能消费的接口材料先做**：Interface、Data Element、ValueType、Unit、
   Range、Data Type Map，以及固定数组/record/枚举的透传。
2. **System Composer 和 Simulink 都不产生、DaVinci 又需要的通信描述必须补**：E2E/NM/PNC、
   PDU 路由、SecOC 结构、SOME/IP SD 部署、ECU Extract 和 DBC 方言；不为它们另造伪接口。
3. **少见且上游两个工具都不支持的 AUTOSAR 特性搁置**：TSN/gPTP、交换机拓扑、VLAN QoS、
   可变长数组；只在报告中说明未携带。
4. **不重复实现 System Composer 已覆盖的能力**：SWC、组件、端口、绑定和内部行为一律不做。

## 8. 风险与文档-实现差异

- **FIBEX 只出不能进**：本工具仍不支持导入 FIBEX（导入侧只有 ARXML/DBC）；CANoe GUI 已能
  导入我们导出的 FIBEX 并启动模拟测量，但 CANoe COM `Databases.Add` 仍 `E_FAIL`，自动化
  脚本需走 GUI。
- **自动保存未实现**：工程保存/打开已可用（原生 `工程` 菜单 / `Ctrl+S` / `Ctrl+O`），
  打开后可恢复矩阵、规则、接口模型、基线、供应商记录和布局；但编辑过程没有自动保存或
  崩溃恢复，仍需手工下载 `.roxyproj`。源文件不在时依赖工程内嵌矩阵。
- **E2E/NM 和 SOME/IP SD 尚未实现**：代码中 E2E/NM/PNC 的匹配数为 0，SD 部署仍只存在于
  工程/CSV/interface。按新定位这些是 System Composer 和 Simulink 不产生、DaVinci 又需要的
  通信描述，属于 G5 必须补齐项，不是可选项；具体元素待 DaVinci 验收确认。
- **数组/record 导出未开放**：R2025b 实验已能把固定数组导入为 `ValueType`、把 record 导入为
  `StructType`；R2026b 用 `samples/structured-interface.arxml` 复验通过（数组 `[4 1]`、
  record `Bus`）。按新定位这属于本工具要透传的接口材料；当前模型和导出仍是 primitive 标量，
  C/S 参数也只支持 primitive。导入已用 `RXA-1162` 报告结构化类型，生成用 `RXA-2217` 跳过，
  不再静默伪造成标量。可变长数组被 R2025b 拒绝，按规则 3 搁置。
- **SWC 只读**：本工具不生成 SWC、组件或端口绑定，只读取 System Composer 导出的 SWC ARXML
  做端口对比（原生 `Ctrl+K` 命令面板 / 导出预览右键菜单）；界面不提供组件编辑入口。
- **职责边界依赖 DaVinci 需求**：哪些通信描述必须在进入 DaVinci 之前写进 ECU Extract/matrix
  ARXML，取决于 DaVinci Configurator 的实际导入行为；本机没有 DaVinci，边界只能按验收结果收敛。
- **DaVinci 是外部依赖**：本机没有 DaVinci，G4 无法在仓库内闭环；G5 剩余项也依赖其需求。
- **FlexRay 调度已校验**：同一 slot 上周期和通道重叠的帧、slot 越界、动态帧占用静态 slot、
  cycle repetition 与 base cycle 不匹配都会进入 `问题` 面板，并阻断矩阵 ARXML 和 FIBEX 写出。
- **UI 与大矩阵**：双视口/明暗回归未做；大矩阵性能尚未建立基准。

## 9. 非目标

- 不生成 SWC、组件、端口或端口绑定：全部由 System Composer 定义。
- 不重复实现 System Composer 的建模能力：组件与端口编辑、端口绑定、软件架构、内部行为、
  数据类型编辑器。
- 不生成 ECUC、BSW、OS、RTE 配置或 ECU 代码：由 DaVinci 根据 Simulink ARXML + C 代码生成。
- 不编译、不烧写、不做 HIL。
- 不做需求管理、E/E 架构、线束、几何布置。
- 不为少见特性提前扩展：TSN/gPTP、交换机拓扑、VLAN QoS、可变长数组。

## 10. 相关文档

- [README](../README.md)：功能、页面操作、构建运行、HTTP API、诊断码。
- [ACCEPTANCE.md](ACCEPTANCE.md)：MATLAB、DaVinci 和 Vector 工具的验收记录与步骤。
- [AUTOSAR.md](../AUTOSAR.md)：AUTOSAR 通信模型的数据字典参考。
- [MATRIX-OUTPUT-CHANGES.md](MATRIX-OUTPUT-CHANGES.md)：矩阵 ARXML 输出变化、测试样本与 roxy-can 验收清单。

