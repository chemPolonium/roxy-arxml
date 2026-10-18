# Roxy ARXML — 产品需求与 UI 实现说明

> **给 AI 编程助手的项目说明。** 请先阅读本文件，再检查当前仓库中的代码和依赖，然后按本文档分阶段实现。
>
> 项目名称：`roxy-arxml`
>
> 当前状态：已通过 `cargo new roxy-arxml` 创建 Rust 项目。
>
> 当前目标：Windows 桌面应用。
>
> GUI 首选：GPUI + gpui-kit。开始编码前，必须检查仓库现状、所用 crate 的真实版本、API 和许可证；不要凭印象臆造 API。
>
> 首要原则：**先做一个外观精致、层级清晰、交互可信的 UI 原型，再逐步接入 ARXML 业务逻辑。**

---

## 1. 产品定位

Roxy ARXML 是一个面向汽车软件工程师的 ARXML 通信模型浏览、软件接口生成与导出工具。

用户已经拥有一个通信矩阵 ARXML，但该文件可能没有 SWC，因此无法直接按预期导入 System Composer。Roxy ARXML 负责读取通信模型、展示完整通信结构、按映射规则生成软件接口相关对象，并允许工程师编辑、确认后导出新的 ARXML，供 MATLAB System Composer 使用。

### 1.1 Roxy ARXML 负责什么

- 导入通信矩阵 ARXML。
- 浏览 ECU、Network/Cluster、Frame、PDU、Signal、Signal Group 等通信对象。
- 查看通信对象属性及其关系。
- 根据规则生成 Sender-Receiver Interface、Data Element、Data Type 等软件接口模型对象。
- 编辑、批量调整、验证生成对象。
- 追踪生成对象来自哪个源 Signal。
- 根据指定 ECU 和依赖关系导出 ARXML。
- 对导入、生成、验证、导出过程显示清晰的诊断信息。

### 1.2 Roxy ARXML 不负责什么

软件架构设计继续由 System Composer 完成。本工具第一阶段不负责：

- Composition / Composition SWC 的设计。
- SWC 的完整定义和行为建模。
- 最终 SWC Port 的创建、连接与配置。
- 软件架构中的 SW Address 等配置。
- 替代 System Composer 或 DaVinci Developer。

**核心边界：Roxy ARXML 生成和管理软件接口及其数据类型；System Composer 用这些接口继续完成软件架构。**

### 1.3 核心工作流程

1. 打开 Roxy ARXML。
2. 创建或打开一个项目。
3. 导入通信矩阵 ARXML。
4. 浏览通信对象树与表格。
5. 配置生成规则。
6. 自动生成 Interface Model。
7. 检查、编辑、验证生成结果。
8. 选择目标 ECU 和导出规则。
9. 预览导出对象与诊断。
10. 确认后导出 ARXML。
11. 在 System Composer 中继续进行软件架构设计。

---

## 2. 开发方式与技术约束

### 2.1 先检查现有项目

项目已经通过 `cargo new roxy-arxml` 创建。开始前：

1. 检查 `Cargo.toml`、`src/main.rs` 和现有文件。
2. 保留已有有效代码，不要无理由重建整个项目。
3. 核实当前可用的 GPUI / gpui-kit 版本、API、依赖要求和许可证。
4. 不要使用虚构 API 或直接照搬其他版本的示例。
5. 先给出简短实现计划，再逐步修改代码。

### 2.2 技术栈

- 语言：Rust。
- GUI：优先 GPUI + gpui-kit。
- 业务逻辑应与 UI 分离。
- 第一阶段可以用模拟数据构建 UI，不要求立即实现完整 ARXML 解析。
- 优先使用轻量依赖。
- 不要在首版引入不必要的数据库、Web 前端运行时或复杂插件系统。
- 先以 Windows 桌面应用为目标，暂不安排 Linux 支持工作。

### 2.3 开发节奏

每一阶段都必须：

- 交付可以编译、运行的代码。
- 说明修改了哪些文件。
- 执行 `cargo check` 或等价编译验证。
- 如果环境允许，实际运行并检查 UI。
- 明确列出已完成项、未完成项和已知限制。

不要一次生成大量未经编译的代码。不要为了快速堆出页面而把所有业务逻辑写在 UI 回调中。

---

## 3. UI 总体设计方向

### 3.1 视觉目标

界面应该像一款专业的汽车软件工程桌面工具，视觉参考方向：

- VS Code / JetBrains IDE 的信息组织方式。
- 工程数据工具的高信息密度表格。
- 现代桌面软件清楚的排版、留白、图标和状态提示。

**不要**做成普通网站、管理后台或一堆卡片组成的 Dashboard。用户的主要任务是持续浏览和编辑大量工程对象，而不是查看统计数字。

设计关键词：

- 专业、克制、清晰。
- 信息密度高，但不拥挤。
- 中性灰色作为基础色。
- 单一蓝色作为选中、主要操作和交互焦点色。
- 错误用红色，警告用琥珀色，成功状态用绿色。
- 避免大面积渐变、夸张阴影、过多圆角、无意义的装饰插画。
- 图标风格统一，不混用大量不同风格的图标。
- 文本层级明确，避免所有文字都一样大或一样醒目。

首版优先实现浅色主题，保证对比度、中文显示与可读性。深色主题可以后续增加，但布局结构必须支持。

### 3.2 窗口尺寸和布局

应用是桌面工程工具。设计时以 **1440 × 900** 的窗口作为主要参考尺寸，同时要在约 1280 × 800 的窗口内保持可用。

主窗口建议包含：

1. 标题栏。
2. 菜单栏。
3. 主工具栏。
4. 工作区导航。
5. 左侧项目树。
6. 中央主工作区。
7. 右侧属性检查器。
8. 底部验证与日志面板。
9. 最底部状态栏。

主要区域应可调整大小。左侧、右侧和底部面板应可隐藏或恢复。若 GPUI 当前版本不方便实现可靠 Dock，首版可以使用可调整大小的固定分栏，但必须保证布局精致且交互稳定；不能为了追求 Dock 而牺牲基本使用体验。

### 3.3 建议的默认布局比例

在 1440 × 900 左右的窗口下：

- 左侧 Project Explorer：约 250–290 px。
- 中央工作区：占剩余宽度的主要部分。
- 右侧 Properties：约 280–320 px。
- 底部 Validation / Log：约 150–190 px 高，可折叠。
- 顶部菜单和工具栏保持紧凑，避免占据过多垂直空间。

这些是初始值，不是固定限制。用户应能拖动分隔线调整宽度/高度。

---

## 4. UI 详细布局说明

### 4.1 标题栏

左侧显示产品图标和名称：

`Roxy ARXML`

可在标题栏中显示当前项目名称，例如：

`Roxy ARXML — VehiclePlatform`

右侧提供常见窗口控制按钮。标题栏不要塞入大量功能按钮。

### 4.2 菜单栏

使用常规桌面软件菜单结构：

- **File**
  - New Project
  - Open Project
  - Save Project
  - Save Project As
  - Import ARXML
  - Export ARXML
  - Exit
- **Edit**
  - Undo（未实现时应禁用）
  - Redo（未实现时应禁用）
  - Find
  - Preferences
- **View**
  - Project Explorer
  - Properties
  - Validation / Log
  - Reset Layout
- **Communication**
  - Refresh / Reparse（按实现能力启用）
  - Browse Signals
  - Browse PDUs / Frames
- **Interface Model**
  - Generate Interfaces
  - Validate Model
  - Review Changes
- **Rules**
  - Open Mapping Rules
- **Help**
  - About Roxy ARXML

菜单项可以先存在于 UI 原型中，但未实现的操作必须禁用或明确提示“尚未实现”，不能点击后无反应，也不能假装成功。

### 4.3 主工具栏

菜单栏下方放一条紧凑的主工具栏。按钮顺序：

1. `Import ARXML` — 主要入口。
2. `Generate Interfaces` — 生成软件接口。
3. `Validate` — 验证当前模型。
4. `Export ARXML` — 导出结果。

要求：

- Import 应清晰可见，但不要做成巨大的 Banner。
- Generate / Validate / Export 应根据当前项目状态启用或禁用。
- 按钮应有图标和短标签。
- 常用操作之间留有合理间距。
- 可以在工具栏右侧放全局搜索框和项目状态，但不要挤压主操作。

### 4.4 左侧 Project Explorer

这是项目导航区域，不是主编辑器。

顶部：
- 标题 `PROJECT`
- 刷新/折叠按钮（仅在有对应行为时启用）
- 搜索/过滤输入框

树形结构：

```text
ROXY PROJECT
├─ Communication
│  ├─ ECUs
│  ├─ Networks
│  ├─ Frames
│  ├─ PDUs
│  ├─ Signals
│  └─ Signal Groups
├─ Interface Model
│  ├─ Interfaces
│  ├─ Data Elements
│  └─ Data Types
├─ Mapping Rules
└─ Export Profiles
```

具体规则：

- 分组节点和对象节点使用不同图标。
- 节点支持展开和折叠。
- 选中节点时显示清晰但克制的选中背景。
- 鼠标悬停时有轻微背景反馈。
- 树节点显示对象名称，不在每个节点后堆叠大量属性。
- 对有错误/警告的节点显示小型状态标记。
- 对象很多时应支持搜索和按需加载/虚拟化，避免创建成千上万个重型 UI 元素。
- 双击对象可以在中央工作区打开相应表格或对象详情。
- 点击分组节点可打开对应列表。
- 右键菜单可以后续增加，首版至少预留结构。

### 4.5 中央主工作区

这是应用最重要的区域，应占据窗口的最大面积。

顶部为标签栏，可同时打开多个页面，例如：

- `Overview`
- `Signals`
- `PDUs`
- `Interfaces`
- `Data Elements`
- `Data Types`
- `Mapping Rules`
- `Export Preview`

要求：

- 标签可切换、关闭。
- 活动标签使用清晰的选中状态。
- 不要每切换一个对象就创建一个永久标签；列表页面和对象详情页应有合理区分。
- 工作区应有统一的页面标题、简短说明和必要的操作按钮。
- 表格页面优先使用表格，不要用卡片代替表格。
- 当没有导入数据时，显示简洁的 Empty State，说明下一步如何导入 ARXML；不要展示虚构的成功数据。
- UI 原型阶段可以使用明显标注的 Mock Data，但真实导入后必须替换为实际模型数据。

#### 4.5.1 Overview 页面

显示项目的整体状态，不要做成营销式 Dashboard。

建议内容：
- 当前输入文件名称。
- ARXML 解析状态。
- 通信对象数量摘要：ECUs、Frames、PDUs、Signals。
- Interface Model 状态：Interfaces、Data Elements、Data Types 数量。
- 当前未解决错误和警告数量。
- 最近一次生成/导出状态。
- 清楚的下一步操作入口。

只使用简洁的小型摘要区和状态列表。不要放大面积图表，因为本工具核心是工程数据编辑。

#### 4.5.2 Signals 页面

这是最重要的表格之一。

表格建议列：

- Name
- ECU / Direction（仅当能从输入模型确定时显示）
- PDU
- Frame
- Length
- Signed
- Byte Order
- Factor
- Offset
- Unit
- Mapping Status
- Generated Data Element

要求：
- 表头与数据对齐。
- 表头固定，内容区域滚动。
- 支持排序、搜索和列筛选。
- 支持选择单行和多行。
- 选中行使用浅蓝背景或清晰的选中标记。
- 单元格内容过长时合理截断，悬停可查看完整值。
- 数字列尽量右对齐；文本列左对齐。
- 对 Mapping Status 使用简洁状态文字或小标记，例如 `Mapped`、`Unmapped`、`Conflict`。
- 双击 Signal 可以打开详情或在 Inspector 中查看完整属性。
- 点击某行时，右侧 Inspector 更新为该 Signal 的属性。
- 若有对应生成对象，应显示到 Data Element 的可点击引用。

#### 4.5.3 Interfaces 页面

列建议：

- Name
- Package
- Data Element Count
- Generation Status
- Source / Rule
- Validation Status

功能：
- 搜索和排序。
- 选择 Interface 后，Inspector 显示属性。
- 可以查看其 Data Elements。
- 能定位其来源 Signal 或生成规则。
- 对冲突、缺失依赖和无效引用提供状态标记。

#### 4.5.4 Data Elements 页面

列建议：

- Name
- Interface
- Data Type
- Source Signal
- Generation Status
- Validation Status

功能：
- 支持编辑适用的字段。
- 名称修改后保留源 Signal 追溯关系。
- 可从 Data Element 跳转到其 Interface、Source Signal 和 Data Type。
- 对人工修改过的对象显示 `Modified` 状态。
- 冲突对象显示 `Conflict` 状态，并可查看冲突详情。

#### 4.5.5 Data Types 页面

列建议：

- Name
- Category
- Base / Implementation Type
- Application Type（如适用）
- Unit（如适用）
- Source / Rule
- Validation Status

不要在没有数据依据时伪造类型信息。若类型只能推导出候选值，应显示 `Needs Review` 或警告。

#### 4.5.6 Mapping Rules 页面

采用左右或上下分区：

左侧：规则列表。
- Interface grouping
- Data Element naming
- Data Type mapping
- ECU export filtering

右侧：当前规则的编辑区域。

规则编辑应优先使用简单、清晰的表单控件和下拉选项。首版不要要求用户编写脚本。

页面底部可显示规则说明和预览示例，例如：

`Signal: VehicleSpeed → Data Element: VehicleSpeed`

规则改变后，应提供 `Preview Changes`，而不是立即无提示地覆盖模型。

#### 4.5.7 Export Preview 页面

包含：
- 目标 ECU 选择。
- 导出策略选择。
- 将导出的 Interfaces / Data Elements / Data Types 列表。
- 被排除对象及原因。
- 缺失依赖、冲突和未解决问题。
- 导出路径。
- 最终 `Export ARXML` 操作。

导出前必须提供预览与验证结果。存在严重错误时应阻止导出或要求用户明确确认，不能静默生成不完整文件。

### 4.6 右侧 Properties / Inspector

顶部：
- 标题 `PROPERTIES`
- 当前对象类型小标签，例如 `SIGNAL`、`INTERFACE`、`DATA ELEMENT`
- 对象名称

主体采用分组属性编辑器，而不是一张没有层级的长表。

对 Signal，分组建议：
- General
- Location / Mapping
- Physical / Encoding
- Generated Mapping

对 Interface，分组建议：
- General
- Package
- Data Elements
- Generation
- Validation

对 Data Element，分组建议：
- General
- Interface
- Data Type
- Source Traceability
- Generation Status
- Validation

交互要求：
- 根据选中对象动态改变内容。
- 只读属性与可编辑属性视觉上要有区别。
- 可编辑项使用合适的输入框、下拉框或复选框。
- 修改后显示未保存状态或 `Modified` 标记。
- 输入无效时，在字段附近显示错误原因。
- 来源对象、父对象和关联类型应可点击跳转。
- 当没有选中对象时，显示简洁提示 `Select an object to inspect its properties.`

### 4.7 底部 Validation / Log

底部区域默认打开但高度适中，允许折叠。

标签：
- `Problems`
- `Import Log`
- `Generation Log`
- `Export Log`

Problems 列表列：
- Severity
- Code
- Object
- Message

视觉规则：
- Error：红色图标/标记。
- Warning：琥珀色图标/标记。
- Info：中性蓝灰色图标/标记。
- 不要用大面积彩色背景填满整行。
- 双击问题项跳转到对应对象或表格行。
- 提供按 Error / Warning / Info 过滤的能力。
- 日志支持复制文本。

### 4.8 最底部状态栏

左侧显示：
- 当前项目状态，例如 `Ready`、`Parsing...`、`Generating...`。
- 当前输入文件或项目名称（空间允许时）。

右侧显示：
- 对象数量或当前选择数量。
- 错误/警告计数。
- 后台任务状态。

状态栏应紧凑，不要显示无意义的版本信息或装饰文字。

---

## 5. UI 交互细节

### 5.1 加载和空状态

未导入文件时：
- 显示简洁说明：“Import a communication ARXML to begin.”
- 提供 `Import ARXML` 主按钮。
- 不要伪装成已有真实项目。

导入过程中：
- 显示进度或阶段状态。
- 界面不应因较大文件解析而完全冻结。
- 可以取消的任务应提供取消入口；若首版暂不支持取消，应至少显示任务状态。

导入成功后：
- 显示摘要。
- 自动打开 Communication Overview 或 Signals 页面。
- 把解析诊断放入 Problems / Import Log。

### 5.2 选中与跳转

- 树选中对象后，中央工作区显示其对应内容。
- 表格选中行后，Inspector 更新。
- 双击诊断项跳转到对象。
- 从 Data Element 点击 Source Signal，应跳转到 Signals 并选中对应行。
- 从 Interface 点击 Data Element，应打开 Data Elements 并定位对象。
- 所有跳转都应尽量复用已有标签，避免产生大量重复标签。

### 5.3 未保存修改

- 项目有未保存修改时，项目标题旁显示小型未保存标记。
- 关闭项目或退出前提示保存。
- 对于批量修改或重新生成等有较大影响的操作，先显示变更预览或确认对话框。

### 5.4 错误反馈

错误消息必须可行动。例如：
- 不好：`Import failed`
- 好：`Could not resolve reference '/SomePackage/SomeSignal'. Check whether the referenced ARXML file is included.`

不要在操作失败时仅在控制台输出错误。必须在 UI 中显示可理解的结果。

---

## 6. 领域模型与核心业务边界

UI 应依赖统一领域模型，而不是直接处理 XML 节点。

### 6.1 Communication Model

源通信模型由 ARXML 导入生成，默认只读。根据输入内容解析：

- Package hierarchy
- ECU / ECU Instance
- Network / Cluster / Channel
- Frame
- PDU 及映射关系
- Signal
- Signal Group
- Signal-to-PDU mapping
- PDU-to-Frame mapping
- 发送方、接收方、通信方向
- 位长、起始位置、字节序、符号、Factor、Offset、Unit 等实际存在的属性
- 原始 ARXML 路径和来源文件

必须根据真实 ARXML 结构和支持的 AUTOSAR 版本解析，不得凭对象名称猜测字段语义。

### 6.2 Interface Model

可编辑的目标模型至少考虑：

- Sender-Receiver Interface
- Data Element / Variable Data Prototype
- Application Data Type
- Implementation Data Type
- 必要的类型映射、单位、数据约束及引用对象
- Package 路径
- 来源 Signal 的追溯关系
- 生成规则与生成状态

必须区分：
- Interface
- Data Element
- Data Type
- SWC
- Port

本工具不负责在首版生成完整 SWC 和 Port。

### 6.3 Signal → Data Element

默认规则：
- 每个符合条件的 Signal 生成一个 Data Element。
- 每个 Data Element 关联有效的数据类型。
- Data Element 属于某个 Sender-Receiver Interface。
- Interface 分组策略可配置。
- 不默认每个 Signal 创建独立 Interface。
- 数据类型信息不足时标记为待确认，不得静默猜测。
- 所有生成对象必须能追溯至源 Signal。

### 6.4 增量生成

状态至少包括：
- `Generated`
- `Modified`
- `Conflict`
- `Orphaned`

重新生成时：
- 显示新增、修改、删除候选。
- 不静默覆盖人工修改。
- 不静默删除用户创建的对象。
- 支持预览和确认。
- 对相同输入和相同规则尽可能生成确定、稳定的结果。

---

## 7. ARXML 导入与导出要求

### 7.1 导入

- 支持通过文件对话框选择 ARXML。
- 输入通信矩阵可以不含 SWC。
- 处理 XML namespace。
- 检测并报告不支持的 AUTOSAR 版本。
- 解析跨 Package 和跨文件引用。
- 显示缺失引用、重复路径和结构错误。
- 不应假设对象顺序固定。
- 导入失败时保留可诊断的错误信息。

### 7.2 导出

导出流程：
1. 选择目标 ECU。
2. 根据通信映射确定相关 Signal。
3. 找到相应 Data Element。
4. 收集所属 Interface。
5. 递归收集 Data Type 和其他必需依赖。
6. 检查名称冲突、缺失引用和未解决类型。
7. 展示导出预览。
8. 用户确认后写出 ARXML。
9. 对输出文件进行结构和引用检查。
10. 显示导出报告。

不要仅按 Signal 名称过滤导出对象。导出结果必须包含所需依赖，并保持引用正确。

“XML 可以解析”不等于“System Composer 能正确导入”。必须用目标 MATLAB/System Composer 版本做实际验收。

---

## 8. 项目文件和持久化

项目文件用于保存用户编辑成果，而不是替代原始 ARXML。

建议保存：
- 项目格式版本。
- 输入文件位置和必要的文件标识/摘要。
- 映射规则。
- Interface Model。
- Source Traceability。
- 用户编辑状态。
- 导出配置与最近一次导出信息。
- 必要的用户表格配置。

第一版可以选择 JSON 或 TOML 等易检查格式。只有在有明确需求时才引入 SQLite。

项目文件必须有格式版本字段，为未来迁移留出空间。不要未经明确需求就把全部原始 ARXML 内容重复嵌入项目文件。

---

## 9. 错误与诊断模型

所有解析、生成、验证和导出错误都应进入统一诊断模型，而不是只输出日志字符串。

建议字段：
- `severity`
- `code`
- `message`
- `object_id`（可选）
- `arxml_path`（可选）
- `source_file`（可选）
- `suggested_action`（可选）

典型错误：
- XML 解析失败。
- AUTOSAR 版本不支持。
- 对象引用不存在。
- 名称或路径冲突。
- 数据类型信息不足。
- Interface 分组或命名冲突。
- 源模型更新与人工编辑冲突。
- 导出依赖不完整。
- 输出 ARXML 不符合预期。
- System Composer 实际导入失败。

---

## 10. 实施阶段

### Phase 0：精致 UI 原型（当前首要任务）

先不做完整 ARXML 解析。

交付：
- 可运行的 Windows 桌面窗口。
- 完整主窗口布局。
- Project Explorer 树。
- 中央标签工作区。
- Signals / Interfaces / Data Elements / Data Types 表格页面。
- 右侧 Inspector。
- 底部 Problems / Logs。
- 状态栏。
- 使用模拟数据展示完整交互。
- 表格选中行后 Inspector 联动。
- 至少一个可编辑单元格。
- 主要按钮具备真实行为或清楚的禁用/未实现状态。
- Dock 若能可靠实现则加入；否则先用稳定的可调整大小分栏。
- Windows Release 构建说明与真实包体积测量结果。

**UI 质量验收标准：**
- 不是默认系统控件拼出来的粗糙原型。
- 不是网站 Dashboard 风格。
- 信息层级明确，留白合理，表格可读。
- 所有主要区域对齐，分隔线和间距一致。
- 选中、悬停、禁用、加载、错误状态都有明确视觉反馈。
- 中文和英文文本都能正常显示。
- 在 1280 × 800 左右窗口中仍然可用。
- 无导入数据时有正确空状态，不伪造真实导入成功。
- `cargo check` 通过，并提供运行方法。

### Phase 1：通信 ARXML 导入

- 导入文件。
- 建立 Communication Model。
- 显示 ECU、Network、Frame、PDU、Signal、Signal Group。
- 显示对象属性和关系。
- 诊断引用错误。
- 支持不含 SWC 的通信矩阵。

### Phase 2：Interface Model 生成与编辑

- 映射规则编辑器。
- Signal → Data Element。
- Interface 分组和命名规则。
- Data Type 候选推导。
- 对象来源追溯。
- 增量生成和人工修改保护。
- 模型验证。

### Phase 3：指定 ECU 导出

- 选择目标 ECU。
- 计算所需对象和依赖闭包。
- 导出预览。
- 生成 ARXML。
- 检查引用。
- 使用实际 System Composer 验证导入结果。

### Phase 4：质量完善

- 更完善的表格编辑能力。
- Undo / Redo。
- 工程文件版本迁移。
- 更全面的协议和 AUTOSAR 版本支持。
- 发布包体积优化。
- 文档和示例工程。

---

## 11. 第一版不做的内容

- 完整 SWC / Composition 设计器。
- SWC Port 完整自动生成与连接。
- SWC 内部行为设计。
- 取代 System Composer 的架构画布。
- 取代 DaVinci 的完整配置能力。
- 全部 AUTOSAR 版本与全部通信协议的一次性完整支持。
- 云端协作。
- 任意脚本扩展系统。
- 未经确认自动覆盖用户修改。
- 未经实际验证就宣称 System Composer 兼容。

---

## 12. AI 编程助手的第一个具体任务

请先完成 **Phase 0：精致 UI 原型**，而不是马上编写 ARXML 解析器。

执行步骤：

1. 检查现有 `roxy-arxml` 项目结构。
2. 核实 GPUI / gpui-kit 真实 API、版本、依赖和许可证。
3. 简要说明实现计划与新增依赖。
4. 实现本文档第 3、4、5 节描述的主窗口和交互。
5. 使用明确标记的 Mock Data 展示 Signals、Interfaces、Data Elements 和 Data Types。
6. 实现选中表格行与右侧 Inspector 的联动。
7. 实现至少一个可编辑字段，并在修改后显示 `Modified` 状态。
8. 让主要按钮具备合理状态；未实现的功能必须禁用或明确反馈。
9. 执行 `cargo check`，修复编译错误。
10. 在可运行环境中实际检查界面；若无法截图或运行，明确说明，不要声称已验证。
11. 汇报修改文件、运行命令、已完成内容、未完成内容和已知限制。

### 特别要求

- 请认真设计 UI，不要只做几个面板和默认表格。
- 不要只给静态截图或设计稿，必须实现可运行界面。
- 不要为了“看起来高级”加入没有实际用途的卡片、图表和动画。
- 不要虚构 GPUI API。
- 不要一次性实现所有业务功能。
- 先把界面层级、布局、表格、选中联动和基本编辑体验做好。
