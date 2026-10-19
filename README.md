# Roxy ARXML 使用说明

把通信矩阵（ARXML 或 DBC）变成可以交给 MATLAB System Composer 的接口模型：浏览矩阵、按规则生成
Sender-Receiver Interface、Data Element、Data Type，检查结果，再按指定 ECU 导出。

通信矩阵的读取已经实现：`Import Matrix` 解析 AUTOSAR Classic 系统描述（ARXML，FIBEX：
CAN-CLUSTER、CAN-FRAME、I-SIGNAL-I-PDU、I-SIGNAL、ECU-INSTANCE、SW-BASE-TYPE、COMPU-METHOD、UNIT）
或 Vector DBC 数据库，读不到的东西一律报诊断，不猜。导出写出真正的 ARXML（接口 + 应用/实现数据类型 +
类型映射），但**不写 SWC / Composition / Port**——那是 System Composer 的事，见文末的验证状态。

## 编译与运行

```
cargo build --release
target\release\roxy-arxml.exe                       # 空工程，从 Import Matrix 开始
target\release\roxy-arxml.exe --sample             # 启动即载入内置示例矩阵
target\release\roxy-arxml.exe --sample --generate  # 再执行一次 Generate Interfaces
target\release\roxy-arxml.exe --open <矩阵.arxml> [更多矩阵.arxml…]   # 启动即读取真实 ARXML（可多份）
target\release\roxy-arxml.exe --open <矩阵.dbc>    # 启动即读取一份 DBC
target\release\roxy-arxml.exe --selfcheck          # 无界面：走与界面同一条生成路径，打印报告结论与各结论行数
target\release\roxy-arxml.exe --open <矩阵.arxml> --rules  # 启动后直接打开 Mapping Rules 页
target\release\roxy-arxml.exe --import <矩阵.arxml|dbc…> # 无界面：读文件并打印对象数与全部诊断（- 表示从标准输入读一份）
target\release\roxy-arxml.exe --import <矩阵.arxml|dbc…> --generate   # 再对真实数据生成一次
target\release\roxy-arxml.exe --export-arxml <出.arxml> <矩阵.arxml|dbc…>   # 无界面：读→生成→写出 ARXML 并检查引用
target\release\roxy-arxml.exe --export-sample <出.arxml>   # 无界面：用内置示例矩阵走同一条导出路径
```

`--import` 在存在 Error 级诊断时以退出码 1 结束，可用作回归检查。多份文件按给出的顺序合并成
一张矩阵：对象按 ARXML 路径去重（先出现的胜出，重复路径汇总成一条 `RXA-1114`），跨文件的引用
在全部文件里查找，`RXA-1115` 说明这次是把哪几份当成一张矩阵读的。

窗口最小尺寸 1180 × 700，在 1280 × 800 下各面板均可用。

## 构建产物与体积

`cargo build --release` 只产出一个可执行文件，启动它不需要附带 DLL 或资源文件
（`target\release` 下除 `.exe` 与调试符号外没有别的依赖）。
release 配置：`opt-level = "s"`、`lto = "thin"`、`strip = true`、`codegen-units = 1`。
本机实测（Windows x64，2026-10-17）：`roxy-arxml.exe` 20,983,808 字节 ≈ **20.0 MiB**；
同目录的 `roxy_arxml.pdb` 是调试符号，发布时不必带上。

## 源码结构

代码按"输入 → 模型 → 生成 → 输出 → 界面"分层，每个源文件控制在约 800 行以内，
测试放在对应模块的 `tests/` 子目录里，不和生产代码挤在同一个文件。

```
src/
  main.rs              命令行入口：--selfcheck / --import / --export-arxml / --write-matrix
  import.rs            按扩展名/内容把文件分派给 ARXML 或 DBC 读取器
  arxml/               ARXML 读取：路径索引、通信骨架、信号/端口/信号组
  dbc_import.rs        DBC 读取（一份 DBC 是一个 CAN 网络）
  model/               领域模型与生成规则
    mod.rs             Comm / IfModel / Project 等数据结构
    rules.rs           分组、命名、类型映射规则及其试算
    generation.rs      按规则规划接口、数据元素和数据类型
    build.rs           重新生成时保留手工修改，并报告变化
    apply.rs           应用生成、复核队列、类型确认
    validate.rs        生成结果与矩阵的一致性检查
    export.rs          导出计划（写出谁、排除谁）
    properties.rs      右侧属性面板的数据行
    report.rs          生成报告的条目、级别与按钮
  matrix/              通信矩阵的内存编辑：增删改、关系修复、表单校验
  matrix_write/        把内存矩阵写成新的 ARXML（不改源文件）
  export/              把接口模型写成 System Composer 可读的 ARXML
  grid/                模型页、Problems、报告三套表格的构建与绘制
  panels/              Overview、Mapping Rules、Export Preview 三页
  app/                 窗口与交互
    mod.rs             Workbench 状态、窗口初始化
    types.rs           页面、动作和表单局部状态
    state.rs           选择、跳转、属性编辑、重新生成
    io.rs              导入/打开/保存/导出及确认框
    review.rs          复核队列和类型确认
    view.rs            标题栏、工具栏、页面列表与批量操作
    inspector.rs       Problems 面板、属性面板
    render.rs          根视图
    actions/           按对象分组的动作处理
    form.rs            矩阵编辑表单控件
    menu.rs            菜单、页面列表和搜索
    run.rs             窗口入口与快捷键
  project.rs            .roxyproj 工程文件的读写
  style.rs / help.rs / history.rs / mock.rs   样式、帮助页、撤销历史、内置示例
```

## 主窗口

- 顶部：标题栏（工程名 + 示例模型标记）、菜单栏、工具栏
  （`Import Matrix`、`Load Sample Model`、`Generate Interfaces`、`Validate`、`Rules`、`Save Matrix`、`Export ARXML`）。
  未实现的项显示为灰色，不会执行任何操作。
- 左侧 `PAGES`：十三个目标一列摆开，不折叠、不分组，每行是"类型图标 + 页面名 + 这一页有多少条"，
  最后的 `Help` 页是 AUTOSAR 命名与软件架构层映射指南（也可以走 `Help ▸ Naming Guide`），
  有问题的页面在后面再跟一个圆点和条数：红点写 `N errors`，黄点写 `N warnings`（生成报告里那些
  "需要你确认"的行就是 Warning）。同一页既有 Error 又有 Warning 时只写更严重的那个，手工改过的
  数据元素不算问题，所以不会让这一行凭空多出计数。只有 Info 的不算问题。所以生成完不用先翻报告，
  扫一眼这一列就知道该点哪一页。
  下面就是 `Filter objects…`：一输入，这一列立刻换成"跨页面匹配到的对象"，每行写明它属于哪一页，
  点一下即切到那一页并选中那一行；清空输入又回到页面列表。`Edit ▸ Find in Model…`（`Ctrl+F`）
  就是把光标放进这个框——只有这一个搜索框，也就没有两处结果不一致的问题。
  工具栏右上角三个按钮分别收起/展开左侧、右侧、底部面板；`View ▸ Pages` 与收起左侧是同一个开关。
  表格里被截断的文字（信号名、生成的数据元素名、报告中的原因与建议操作）鼠标悬停可看整句。
- 中央：当前这一个页面，每个对象类型一张表（ECUs、Networks、Frames、PDUs、Signals、Signal Groups、
  Interfaces、Data Elements、Data Types），加上 Overview、Mapping Rules、Export Preview 三个页面。
  表头可排序，拖动列的右边界可改列宽；指向另一个对象的单元格（如 Signals 页的 PDU、Data Elements 页
  的数据类型）在名字前带该对象的类型图标，与左侧页面列表用的是同一个图标，鼠标悬停有高亮并写明
  "Open … in PDUs"，点击即切到那一页并选中它。这类名称不加下划线——`Gateway_1` 这样的名字自带下划线，
  两者会叠成一条双线；可点这件事由图标和悬停高亮来说明。
  每行行首有一个勾选框：勾上几行后，页面标题右边出现 `Copy N rows`，`Data Elements` 页还会多出
  `Set data type for N`，一次把这些数据元素写成同一个数据类型（名字与源信号关系保留，之后重新生成
  不会覆盖手工选定的类型）。这个对话框里每个类型都写明它**会改动几行**（`uint16 · changes 12`，
  全都已经是这个类型时写 `already set on all of them`），并且在你勾选的行里已经有手选类型时，
  先说明"其中 N 个已经是你手工选的类型，选了就会被替换"。单击某行仍然是单选，勾选只用来一次处理多条。
  Signals、Interfaces、Data Elements、Data Types 四张表的表头下方有一排状态筛选：每个状态一个按钮，
  后面跟着这个状态的行数（例如 `Unmapped 1`、`Needs Review 3`），点一下表格只剩这些行，点 `All` 全部回来。
  数字始终是整页的计数，所以筛过之后仍然看得见别的状态有多少条。筛选只看屏幕上留下的行：
  被筛掉的行上原本勾掉的勾选框会一起取消，复制与批量改类型也就不会碰到看不见的行。
- 右侧 `PROPERTIES`：当前选中对象的分组属性，左侧是名称、右侧是值，长值换行显示。
  可编辑项是白框输入；矩阵对象的属性在这里只读，新增与修改用页头的 `New…` / `Edit…`
  （或双击行、行右键）——见下面的"修改通信矩阵"。
  信号带文本表（枚举）时，`Physical / Encoding` 组多一行 `Values`，显示前三个值与总数，悬停看完整对照。
- 底部：`Problems`、`Import Log`、`Generation Log`、`Export Log`、`Matrix Log` 五个标签。
  `Problems` 可按 Error / Warning / Info 过滤，双击一行跳到出问题的对象；这条命令在工具里就能做完的问题
  （例如"类型只是按位长挑的"）行末带 `Apply` 按钮，与 `Generation Log` 里同一个按钮是同一件事。
- 最底部状态栏：当前阶段、选中数量、信号/元素/接口计数、Error 与 Warning 数量。

## 工作流程

1. `Import Matrix` 选择 ARXML 或 DBC 通信矩阵，读到的对象数、格式版本与全部诊断写入 `Import Log`
   和 `Problems`，中央自动打开 Signals 页。文件不是 AUTOSAR/DBC、或里面没有信号时，
   会明确报错而不是装出结果。想先看界面可以用 `Load Sample Model` 载入内置示例矩阵。
   示例按帮助页的约定命名：帧和 PDU 共用内容词干并用 UpperCamel（如 `EngineStatus`），
   不用下划线或元素种类前缀；CAN 集群写明 `CAN, 500000 bit/s` 这样的速度，信号组只写集合内容。
   每个信号都声明了存储类型，所以默认生成和导出都是 **0 warning**。
2. `Rules` 打开 Mapping Rules 页面配置生成规则，先 `Preview Changes` 看影响，再
   `Apply and Regenerate` 写入模型。
3. `Generate Interfaces` 生成模型，底部自动停在 `Generation Log`，中央选中第一条需要你决定的对象。
4. `Validate` 检查引用、类型和分组，问题进入 `Problems`。还没生成模型时它不会报"0 个错误"，
   而是说明 `Nothing to validate yet: generate interfaces first.`。
5. `Export Preview` 选择目标 ECU、确认导出路径与将被写出/被排除的对象，再 `Export ARXML`。
   存在阻断项时会先要求确认，不会静默写出不完整的文件。

## 从 DBC 导入

`Import Matrix` 同时接受 ARXML 和 DBC；`File ▸ Import DBC…` 只筛选 `.dbc`。一份 DBC 是一张
CAN 网络：网络名取文件名，`BU_` 节点成为 ECU，每条 `BO_` 报文成为一帧和一个同名 PDU（长度、
发送节点、接收者都在），`SG_` 信号的起始位、位长、字节序、符号、factor/offset、min/max、单位、
`CM_` 注释和 `VAL_` 文本表都保留。`SIG_VALTYPE_` 声明为浮点的信号直接得到 `float32`/`float64`
基础类型；其余信号只给了位宽和符号，存储类型仍由生成阶段按位宽问一次（`RXA-2211`）。
周期读 `BA_ "GenMsgCycleTime"`，没有时读 `BA_ "CycleTime"`；`SIG_GROUP_` 进入信号组。
**起始位不转换**：DBC 与 AUTOSAR 的约定一致（Motorola 取 MSB，Intel 取 LSB），写出的
`START-POSITION` 就是 DBC 里的数字。

模型装不下的地方会明说：

- 多路复用信号按普通信号导入，`RXA-1131` Warning；可以在 `Mapping Rules / Signal selection`
  里排除相关消息。
- DBC 的接收者是**每信号**的，模型只存**每 PDU** 一个列表；取并集，`RXA-1132` Info 说明。
- 报文/节点注释没有字段可放（信号注释保留），`RXA-1133` Info。
- 多个发送节点（含 `BO_TX_BU_`）只取第一个，`RXA-1134` Info；没有发送节点的消息保留，`RXA-1112` Warning。
- 属性、初始值、环境变量和信号类型不导入，`RXA-1138` Info。
- 扩展帧只保存数字 ID，不保存标准/扩展标志；ID ≤ 0x7FF 的扩展帧写回时会变成标准帧，
  `RXA-1137` Info。CAN FD 的介质和长度保留，但 `Save Matrix` 写的是经典 CAN cluster，
  `RXA-1135` Info。
- 超过 64 位的信号或超过 64 字节的报文不导入，`RXA-1130` Error 点名对象。
- 非 UTF-8 的 DBC 按国内工具链常见的 GBK/ANSI 读取，读不了再试 Windows-1252，`RXA-1139` Info 说明用了哪一种。

DBC 工程随工程文件保存源路径，重新打开会重新读这份 DBC；`.dbc` 与 `.arxml` 不能混在一次导入里
（它们描述不同来源），一次也只导入一份 DBC。

## 修改通信矩阵

矩阵读错了不必回源文件改：在 Signals / PDUs / Frames / ECUs / Networks / Signal Groups 任一张表里，
用页面右上角的 `New…` / `Edit…` / `Delete…`，或者双击一行、右键选 `Edit…` / `Rename…` / `Delete…`，
也可以走 `Communication ▸ Edit Selected… / Rename Selected… / Delete Selected…`。所有命令都只改工程里的矩阵，
**磁盘上的 `.arxml` 永远不动**。

- **`New…`** 打开新建表单，名字预先填好一个当前没人用的（`NewSignal`、`NewPdu`…），可以直接建也可以改；
  信号必须选一个 PDU，帧可以选网络。建好后自动切到该对象所在的页并选中它，接口模型立即重新生成。
- **`Edit…`**（或双击一行）打开同一个表单，按对象类型给出字段：
  - 信号：名称、PDU、起始位、位长（1–64）、字节序、有无符号、factor、offset、最小值/最大值、单位；
  - PDU：名称、长度（1–64 字节）、挂在哪个帧、发送 ECU、接收 ECU（勾选列表，显示已选数量）；
  - 帧：名称、CAN 标识符（接受 `0x1A0` 这种写法）、长度、周期（留空表示非周期）、网络；
  - 网络：名称、Cluster、Medium；ECU：名称；
  - 信号组：名称、成员（所有信号的可滚动勾选列表，名字后面写它所在的 PDU；显示已选数量）。
- 表单的值在写入前逐项检查：位长/字节序/符号之外，**信号必须装进它的 PDU**（起始位+位长 ≤ PDU 字节数×8）、
  PDU 不能缩到装不下已有信号、同一网络里两个帧不能共用一个 CAN 标识符、factor 不能为 0、最小值不能大于最大值、
  名字不能为空或与同类重名。被拒绝时表单**不关**，下方写出 `Not applied: …` 指出是哪个字段，矩阵一个字都不改。
- **`Delete…`** 先在一个副本上真跑一遍删除，把结果写进确认框：删掉的是哪个对象、连带多少个信号，
  哪些帧会失去网络、哪些数据元素会失去源信号。你点 `Delete` 才真的删。
- 每次改动都能 `Undo`（整个工程快照），撤销后矩阵、接口模型和报告一起回到原样；改完自动重新生成，
  `Generation Log` 里能看到哪个元素、哪个类型、哪个接口跟着变了。
- 改过的矩阵随工程保存（见下），重新打开看到的还是你改过的那份，不会被源文件覆盖。

**当前还不支持**：把多条信号批量挪到另一个 PDU 或帧。其余字段都能在表单里改。

### 另存为矩阵 ARXML

`Save Matrix`（工具栏、`File ▸ Save Matrix ARXML…`、`Communication ▸ Save Matrix ARXML…`）把当前工程里的
通信矩阵写成一个**新的** AUTOSAR System Description，磁盘上的源文件一个字节都不改；在文件对话框里选中导入过的
源文件会被直接拒绝（`RXA-3310`）。文件包含 ECU、CAN cluster（带 `SPEED`）、CAN 帧、PDU（含循环周期）、
信号（位置、字节序、基础类型、factor/offset/单位、文本表、注释）、帧触发（含 CAN ID）和信号组。
所有对象都写入新文件的 `/Matrix`、`/ECU`、`/Cluster/<network>` 路径，和源文件里的旧路径无关；写出前检查
文件内每个引用都能解析，否则不写。`Matrix Log` 逐条说明这次写了什么、改了什么名、丢了什么：

`RXA-3300` 写出汇总（Info）、`RXA-3301` 哪个对象因为同包重名或 ARXML 命名规则改写（Info，带对象链接）、
`RXA-3302` 矩阵里有悬空引用，文件不写（Error）、`RXA-3303` 多少信号原来没声明存储类型，文件按位宽与符号
写成平台类型（Info；这些信号读回时就是声明过的类型）、`RXA-3304` 一个信号同时有文本表和 factor/offset，
只写文本表（Warning，用 `Edit…` 把缩放改回 1/0）、`RXA-3305` 单位名改写、原文保留在 `DISPLAY-NAME`（Info）、
`RXA-3306` 帧没有 PDU，写出一个空帧（Warning，用 `Edit…` 给它指定 PDU 后重写）、`RXA-3307` 没有可用成员的
信号组不写（Info）、`RXA-3308` 网络的 Cluster 文本不是位率写法，文件只写 CAN、不写 `SPEED`（Info）、
`RXA-3309` 这份文件不携带 SWC/ECUC、UUID、原路径、初始值、数据约束、传输属性和厂商扩展，且源文件没有被修改
（Info）、`RXA-3310` 选中的是导入的源文件，拒绝覆盖（Error）。

写出的文件再被本工具读入时，信号、PDU、帧、收发关系、网络、信号组和类型含义必须一致；`--write-matrix`
做同样的读回检查并打印计数。

## 生成规则

`Mapping Rules` 页面左侧五节，右侧编辑当前节，底部一行给出示例
`Signal: EngineSpeed  →  Data Element: EngineSpeed  →  Interface: EngineStatus`（内置示例在默认分组下的真实一行）。

前三节（分组、命名、类型）的编辑区下方各有 **`On this matrix`**：把该节的每个选项都在当前这份
矩阵上试算一遍，直接写出后果——`One interface per frame · 7 interfaces · 26 data elements`、
`One interface per sending ECU · 4 interfaces · 26 data elements`、`One common interface · 1 interfaces · 26 data elements`（内置示例上的真实数字），
命名一节给出 `EngineSpeed → EngineStatus` 这样的实例，类型一节给出 `10 data types · 0 flagged for review`。当前选项标 `current`。
这些数字来自生成器本身（与 `Generate Interfaces` 同一条代码路径），所以不会和真正的结果不一致；
规则输入非法时该行改说 `blocked by an invalid rule input`，不给算不出来的数字；
这份矩阵满足不了的分组方式（例如矩阵里没有信号组时选"按信号组分组"）在该行标
`this matrix cannot satisfy it`，生成后报告里也会有一条 `RXA-2212` 说明原因与改法。

- **Interface grouping**：**按帧（默认）** / 按发送 ECU / 按网络 / 按信号组 / 单一接口；接口名前缀
  `Interface prefix`；包路径 `Package`。按帧就是"一个帧一个接口"：帧里每个信号成为这个帧接口的一条数据元素，
  接口名取自帧名（`<帧名>`，默认不再加 `If_` 前缀）。同一个信号名出现在两个帧里（同一信号被打进两帧，矩阵里很常见）就是两条
  数据元素、一边一条，不会互相撞名；只有同一个帧（或同一接口）里出现两条同名不同编码的信号才算 `RXA-2202` 冲突。
  矩阵里若有两个帧共用同一个名字，按帧分组会把它们并到一个接口里，报告用一条 `RXA-2212` 点名是哪几个帧、
  让你改帧名或换分组方式。
- **Data element naming**：保留信号名 / 转大驼峰 / 加发送 ECU 前缀。改名不会丢失与源信号的关系。
- **Data type mapping**：两个选项都按"基础类型 + factor + offset + 单位 + 文本表"给类型（基础类型的名字里
  已经写了位长与符号，信号的位长属于数据元素，不参与类型的划分），所以缩放、单位或枚举表不同的信号
  不会挤进同一个类型里，每个类型带着自己的 factor/offset/单位写进导出的 `COMPU-METHOD`（MATLAB 侧就是
  `numerictype` 的 Slope/Offset，不会被丢掉）。两者只差在要不要把"按位长猜出来的类型"标成待确认：
  `Flag the guessed type` 标，`Accept the guessed type` 不标。类型名带上单位（`uint16Mph`、`uint16Rpm`），
  没有单位时用信号名（`uint16GearRatio`）；带文本表的信号也用信号名（`uint8GearPosition`），因为这张表只属于它。
  `Data Types` 页的 `Scaling` 列写出每个类型带的缩放，有文本表时写出 `text table, N values`。
`Used by` 列只显示使用该类型的数据元素数量，点击这个数字按钮会在右侧 `PROPERTIES` 面板列出具体名称；
列表里的每一项都是可点击的引用，点击后跳到对应的 Data Element。
  `Category` 是导出形状的预告：**只有带 factor/offset 的类型是 Application**（写出应用类型 + 映射）；
  枚举和"只有单位、没有缩放"的类型是 Implementation（写出带 compu 的实现类型，不需要映射）。
- **ECU export filtering**：勾选参与导出的 ECU；依赖对象始终自动收集。
- `Skip duplicate signal definitions`（在 Data type mapping 一节）：跳过被判定为重复的信号定义，
  被跳过的信号在报告里逐条列出，不会因为重名就静默合并。
- **Signal selection**：逐个 PDU 的开关，决定生成器可以读哪些 PDU 里的信号。哪些 PDU 属于
  网络管理或诊断由矩阵本身决定，工具不按名字猜，所以这里让你自己关。被关掉的 PDU 里的每个信号
  都会在报告里单独列一行，写明"它的 PDU 已被排除"。
- `Preview Changes` 用当前规则算一遍（含 PDU 开关与手工修改的保留情况），把结果写进
  `Generation Log`，徽标显示 `PREVIEW`，模型不动；确认后按 `Apply and Regenerate` 才写入。

报告表上方有四个筛选按钮：`All`、`Errors N`、`Warnings N`、`Info N`，每行最前面一列 `Severity`
写的就是这三个级别之一，与 `Problems` 标签用的是同一套词：**Error** 是导不出或在 MATLAB 里会出错的，
**Warning** 是等你决定的，**Info** 只陈述事实，不需要回答，也不进 `Problems`、不进状态栏的
`N to review`：生成了什么、信号比存储类型窄、你手工改的东西被保留下来、改规则后哪些对象被改写，
都是 Info。判级规则就一条：**在这个工具里做了动作能让它消失的才是 Warning**。
按钮上的数字始终是整份报告的计数，三个加起来等于 `All`。
这排按钮在 `Generation Log` 与 `Export Log` 两个标签上共用。
报告一共七列：`Severity`、`Outcome`（Created / Kept / Changed / Skipped / Conflict / Needs Review /
Info / Removed / Blocked）、`Code`、`Object`、`Apply`、`Why`、`Suggested action`。

`Suggested action` 写这条该怎么改。凡是这个改法本身就是一条现成命令、不需要你再判断的，
`Apply` 列直接给按钮：`Confirm` 接受这个只按位长挑出来的类型（同一个按钮也出现在 `Problems` 的对应行上），
`Reset` 把手工改过的数据元素按规则写回
（走的就是该表右键里的 `Reset to the rules`）。两个按钮按下都会立刻重算报告：那一行的 Warning 当场少一条，
`Confirm` 的那一行变成 `RXA-2209` 的 Info 留在报告里可读，`Reset` 的那一行直接消失。
两者都记在撤销历史里，`Ctrl+Z` 能收回；想收回一个已确认的类型，在 `Data Types` 表里右键选
`Flag this data type for review`。
`Preview Changes` 写出来的行没有按钮——预览什么都没写入，也就没有可供接受的对象。
报告是某一次生成的快照，若你已经在 `Data Types` 表里动过同一个类型，按钮不会反过来执行，
而是说明这一行来自上一次生成。一次要回答全部猜测类型的，仍然用下方的 `Confirm N data types`。
复制按钮（两个图标之一）复制**当前标签上看到的列表**：在 `Generation Log` 上复制的是报告行（制表符分隔，
带列名，最前面两行是本次结论和所用规则），在 `Problems` 上复制的是问题行，在日志标签上复制的是日志文本。

前缀或包路径不符合 ARXML 标识符规则时，页面顶部出现 `BLOCKS GENERATION` 提示，
`Apply and Regenerate` 变灰，`Generate Interfaces` 不写任何东西，报告里写明原因与改法。
前缀只能是字母、数字、下划线且以字母开头（留空表示不加前缀）；包路径必须以 `/` 开头，
每一段同样以字母开头，例如 `/ApplicationDataTypes`。

## 生成报告

`Generate Interfaces` 与 `Preview Changes` 都会在底部 `Generation Log` 留下报告：
第一行是结论（`APPLIED` 已写入 / `PREVIEW` 未改动 / `NOTHING WRITTEN` 被规则挡住），
第二行是本次使用的规则，下面逐条列出每个决定。单击报告里的某一行，右侧 Inspector 就显示这个对象（不会
把你正在看的页面换掉）；双击则跳到那个对象所在的表格并选中它，`Object` 列的链接是同一件事的另一种点法。
报告说的是规则本身（例如非法的前缀）而不是某个对象时，双击打开映射规则页；导出报告里的行同理，
没有对象的说指向导出预览页。

| 代码 | 结论 | 含义 |
| --- | --- | --- |
| RXA-2200 | Created | 生成的接口及其数据元素数量、分组依据 |
| RXA-2201 | Info / Skipped | 该信号没有生成数据元素：重复定义被跳过是 Info（生成文件仍然合规）；PDU 被排除或指向不存在的 PDU 时是 Skipped（Warning） |
| RXA-2202 | Conflict | 命名规则让**同一个接口里**的两个信号得到同名数据元素，而它们的编码不一样（位宽或类型不同），两个都保留，需要改名或改规则 |
| RXA-2203 | Info | 这一格的数据元素比信号宽：例如 3 bit 的信号落在 uint8 上，类型多留了 5 位。存储类型只有 1/8/16/32/64 位，所以这不是一个决定，只是事实 |
| RXA-2204 | Needs Review | 分组落点与规则不符：PDU 没有映射到帧、发送 ECU 不在矩阵里、信号不属于任何信号组 |
| RXA-2205 | Kept | 你手工改过名字或数据类型（或手工新建）的对象被保留，没有被规则覆盖；`Why` 写明规则本来会写什么，行末的 `Reset` 按钮（与该表右键的 `Reset to the rules` 是同一条命令）按规则写回。级别是 **Info**：模型就是你想的那样，这一行只说明它跟规则不一致，不算待办 |
| RXA-2206 | Blocked | 规则输入非法（前缀或包路径），本次没有写入任何对象 |
| RXA-2207 | Removed | 原来有的对象在当前规则下不再产生 |
| RXA-2208 | Needs Review | 两个编码得到同名类型，后一个已加序号区分 |
| RXA-2209 | Info | 这条 `RXA-2211` 你已经确认过（`Confirm data types` 或那一行的 `Confirm` 按钮），所以类型标记被清掉了；决定已经做了，它只留作记录，想改回去在 `Data Types` 表里右键 `Flag this data type for review` |
| RXA-2210 | Changed | 改规则以后，这个数据元素的名字、数据类型或所属接口和上次不一样了，`Why` 列写明 `旧 → 新`。级别是 **Info**：这是新规则已经写下去的结果，不是等你决定的事 |
| RXA-2211 | Needs Review | 矩阵只给了位长和符号、没给存储类型，所以这个类型是工具按宽度挑的，并写出有多少数据元素在用它；确认或换类型都是**一次决定一个类型**，不是逐个元素，行末的 `Confirm` 按钮就接受这一个类型。矩阵里声明过数值基础类型的信号不会出现这条；只有声明成字符数组这类写不进数值类型的（读进来的 Comfort.arxml 有三条，PowerTrain.arxml 有两条）才会 |
| RXA-2212 | Needs Review | 选的分组方式这份矩阵根本满足不了（没有信号组 / PDU 全都没映射到帧 / 矩阵里没有 ECU），或按帧分组时有两个帧共用同一个名字（它们的信号会被并到一个接口里）：整份报告只说一次原因和改法，不靠几十条重复行让你自己悟 |
| RXA-2213 | Created | 某个位长的基础类型被缩放或单位不同的信号用到（例如 uint16 同时是 CarSpeed 的 0.5·mph、EngSpeed 的 rpm 与 Voltage 的 V）：按基础类型给一行，列出拆出来的每个类型和它各自带的 factor/offset/单位，缩放不会丢 |
| RXA-2214 | Info | 同名同编码的信号在同一个接口里又出现一次（同一信号被打进两个 PDU/两帧）：只生成一个数据元素，报告点出被并入的那个信号，不算冲突也不丢信息 |

改了规则再 `Generate Interfaces`，报告不会只说"生成了多少个"：每个被规则改写的对象都会出一行 `Changed`，
把名字、类型、接口的变化一一写出来，结论行里也带上 `N changed`。规则没变时重新生成不会产生这些行——
同样的输入和规则必须得到同样的结果。
矩阵里的每个信号要么生成一个数据元素，要么在报告里有一行说明它为什么没生成（`Skipped`、`Conflict`、
被排除的 PDU 等），不会有信号既不出现也没有交代。

报告表上方还有 `Confirm N data types`：一次回答所有"类型只是按位长猜的"行。点开先列出这 N 个类型
各自管着哪几条数据元素，确认后重新生成，这些行变成 `RXA-2209` 的 **Info**：Warning 计数随之减少，
它们也从 `Problems` 与 `F3` 的待走名单里消失，只在报告里留作记录。
这个决定记在项目文件里，重新生成不会把它冲掉；想收回就在 `Data types` 表里右键那一行选
`Flag this data type for review`，单个类型也可以在那里直接确认；只想回答报告里的某一行，就用那一行
行末的 `Confirm`。
鼠标停在报告行的文字上可以看到没显示完的整句。

### 逐条走完等你决定的对象

`F3` 走到下一个等你决定的对象，`Shift+F3` 回到上一个；`Interface Model` 菜单里的
`Next Object to Review` 和 `Previous Object to Review` 是同一件事，没有对象可走时这两项是灰的。
每走一步会打开那个对象所在的表格、选中它并滚到那一行，底部 `Problems` 同步选中对应的那条问题，
然后弹一句 `3 of 22: 这一步要做什么`，后半句直接是报告里那一行给的建议。状态栏一开始写
`22 to review`，走过之后改成 `review 3/22`；重新 `Generate Interfaces` 会退回 `N to review`。
顺序是冲突排在最前，然后是 `Needs Review`、`Skipped`、`Removed` 的对象；`Kept` 与 `Changed` 已经降到
Info（模型已经是你要的样子、或规则已经写下去了），所以不进这份名单，也不进 `Problems`。同一个对象只走一次，它有几条理由时按最严重的那条排。报告里没有指向对象的行（比如规则本身非法）
不算在这份名单里，那些行照旧双击打开对应页面。

读取矩阵时的代码：`RXA-1000` 当前对象来自内置示例而不是读入的文件、
`RXA-1001` 这次把哪几份文件读成了什么（对象数、格式版本、耗时）、
`RXA-1100` 文件里没有 I-SIGNAL、`RXA-1101` 引用指向不存在的对象、
`RXA-1102` 帧没有挂在任何簇上、`RXA-1103` 帧里没有有效 PDU、`RXA-1104` PDU 组方向不是
IN/OUT、`RXA-1105` 信号没有 LENGTH、`RXA-1106` 信号的基本类型没法直接用（矩阵完全没写，或写的是字符数组这类
本工具写不成数值类型的）——记为 **Info**：要不要接受这个按宽度挑出来的类型，由 `RXA-2211` 一处问，一行一个类型，
还带 `Confirm` 按钮。矩阵声明的位宽不是平台位宽时（`Uint1`…`Uint7`、48 位等）不算猜：优先用能装下它的最小平台类型
（1–8 位 → `uint8`，9–16 → `uint16`，33–64 → `uint64`，依此类推），字符数组仍然按位长猜，`Why` 里点名编码
（例如 `ISO-8859-1`）、`RXA-1107` 信号没有映射进
任何 PDU、`RXA-1108` 同名同编码信号重复定义（合并成一条，**Info**）、`RXA-1109` COMPU-METHOD 找不到、`RXA-1110` 信号被
映射多次、`RXA-1111` 有 PDU 不含信号、`RXA-1112` 有 PDU 找不到发送 ECU、`RXA-1113` 文件声明的
schema 版本本构建没实测过（测过的 `AUTOSAR_4-2-1.xsd`、`AUTOSAR_00052.xsd` 记为 Info）、
`RXA-1114` 多个文件里出现同名 ARXML 路径（先出现的胜出，汇总成一条 **Info**，给出数量与前几个例子）、`RXA-1115` 本次把哪几份
文件当成一张矩阵读取、`RXA-1116` 重新打开工程时发现磁盘上的矩阵已经不是生成这个模型时的那一份（见下）、
`RXA-1117` 工程里改过的矩阵恢复了，但源文件读不到（改过的矩阵本身不受影响）、
`RXA-1118` 工程里改过的矩阵恢复了，同时磁盘上的矩阵文件在保存之后被改过（工具不会再拿新文件覆盖你的修改）、
`RXA-1119` 有 PDU 不在任何 OUT 组里，发送 ECU 是从 `I-SIGNAL-PORT` 的方向推出来的（Info；矩阵用端口
而不是 PDU 组表达收发时，这份信息照样能用来收窄导出）、
`RXA-1120` 有多少信号带文本表（枚举值）：生成仍用原始整数，`Properties` 的 `Values` 行显示对照表（Info）、
`RXA-1121` 读到了多少个信号组（Info；成员列在 `Signal Groups` 页，可作为分组规则的输入）、
`RXA-1122` 信号组里的成员指向不存在的信号，该成员被丢掉（Warning；补上定义它的文件，或在矩阵里删掉这个成员）。

DBC 导入的代码：`RXA-1130` 信号位宽或报文长度超出本工具能写的范围，该对象不导入（Error，点名对象）、
`RXA-1131` 多路复用信号按普通信号导入（Warning，排除相关消息见 Signal selection）、
`RXA-1132` DBC 的每信号接收者被合并成每 PDU 的并集（Info）、`RXA-1133` 报文/节点注释没有字段可放（Info）、
`RXA-1134` 一条消息有多个发送节点，取第一个（Info）、`RXA-1135` CAN FD 只保留介质与长度，写回矩阵是经典 CAN（Info）、
`RXA-1136` 同名信号或信号组被改名/取第一个（Info，点名对象）、`RXA-1137` 扩展帧 ID ≤ 0x7FF 写回会变成标准帧（Info）、
`RXA-1138` 属性、初始值、环境变量和信号类型不导入（Info）、`RXA-1139` 非 UTF-8 的 DBC 按 GBK/ANSI（必要时 Windows-1252）读取（Info）。

这些条目在 `Problems` 里都带一列 **Suggested action**：说清下一步做什么（补哪个文件、改数据库里的
哪个引用、还是接受当前的读法），没有一条只报问题不给办法。

真读进来的对象，Inspector 的 `Source` 行显示**文件名 + 来源位置**（ARXML 是路径，DBC 是
`BO_`/`SG_`/`SIG_GROUP_` 那一行；例如
`Comfort.arxml  /ISignal/CarSpeed`）；内置示例则明确写 `(mock sample)`。

校验与导出的代码：`RXA-2100` 信号没有对应数据元素、`RXA-2101` 源信号已不存在、
`RXA-2102` 数据元素没有类型、`RXA-2103` 接口为空、`RXA-2104` 类型仅由位长推导。
导出阻断项：`RXA-3100` 同名数据元素冲突、`RXA-3101` 用到的类型还没确认、
`RXA-3102` 数据元素没有类型。

被生成报告点过名的信号，校验时不再重复报 `RXA-2100`，一条问题只出现一次。

## 增量生成与人工修改

再次生成时：

- 手工改过名或改过数据类型的数据元素保留你改的样子，报告给出一行 `Kept`：改过名就写规则本来会写
  什么名字，只改过类型就写规则本来推出什么类型（不会把没改过的名字说成你改的）。
- 想收回这个手工改动：在该行右键选 `Reset to the rules`，名字与类型都按当前规则写回，
  `Modified` 标记与"手工保留"的说明一起清掉，下一次生成不再拿同一件事问你。
  这一步算一步操作，`Ctrl+Z` 能把手工改动原样退回来。
- 手工新建（没有源信号）的对象不会被删除，报告里说明它不由任何规则产生。
- 源信号已不在矩阵里的对象标为 `Orphaned`，不会被静默清掉。
- 相同输入 + 相同规则得到相同结果。

## 工程文件

`Save Project` 写 `.roxyproj`（JSON，当前格式版本 4）：格式版本、**读过的每一个矩阵文件的路径**、
这些文件当时的内容指纹、映射规则、接口模型、来源追溯、已确认的数据类型、ECU 导出选择、上次导出位置、
每张表的布局（排序列、状态筛选、拖过的列宽）、
最近一次生成报告、最近一次导出报告与最近一次矩阵写出报告；**如果你在工具里改过矩阵**，矩阵本身（以及被改名的对象原来的名字）
也属于工程的一部分。没改过的矩阵不会复制进工程文件，工程仍只是一份指向源文件的指针。
重新打开时：矩阵没改过就照旧把这些文件**全部重新读取**（合并读取的工程不会只回来第一个）；
改过就直接用工程里存的矩阵，源文件只重新读一遍用来核对指纹，绝不覆盖你的修改。找不到源文件时，
改过的矩阵照常恢复（`RXA-1117` 只说明文件读不到）；没改过的矩阵写明退回内置示例模型，而不是假装读到了。
如果某个文件在保存之后被改过，`Problems` 与 `Import Log` 会给出 `RXA-1116`（矩阵没改过，提示你重新生成
与磁盘对齐）或 `RXA-1118`（矩阵改过，说明工具用的是你改过的那份；想改用文件里的版本就重新 `Import Matrix`），
点名是哪几份。旧版（版本 1）只记了一个路径、版本 2 没有表格布局、版本 3 不存矩阵，这些工程文件仍能打开，
按原来的方式重新读取源文件。
保存的报告里还没有 `Apply` 那一项时，恢复出来的行只有文字建议，重新生成一次就带上按钮。

## 导出与验证状态

目标 ECU 至少保留一个勾选：取消最后一个不会生效，会给出提示——一个都不勾等于**全部 ECU**，
所以勾到只剩一个再取消就会把导出范围放大回整份矩阵。`Export Preview` 与 `Mapping Rules` 的
`Scope` 一行直接写明当前范围：`Exporting all 5 ECUs in the matrix.` 或
`Exporting 2 of 5 ECUs: Console, Gateway.`。
`Excluded` 一节列出**所有**没进文件的对象和原因：不只是够不着的信号，也包括被选 ECU 用不到的
数据元素、接口与数据类型，模型里的每个对象要么在写出清单里，要么在排除清单里。

`Export ARXML` 写出的文件包含：`AUTOSAR_Platform` 的 `SW-BASE-TYPE` 与
`IMPLEMENTATION-DATA-TYPE`、本工程的 `IMPLEMENTATION-DATA-TYPE`/`APPLICATION-PRIMITIVE-DATA-TYPE`
（带 `COMPU-METHOD`、`UNIT`、`DATA-CONSTR`）、`DATA-TYPE-MAPPING-SET`、以及
`SENDER-RECEIVER-INTERFACE` + `VARIABLE-DATA-PROTOTYPE` + `TYPE-TREF`。写之前会检查文件内
每个引用是否指向同一文件里的对象；有未解析引用时**不写文件**，`Export Log` 逐条列出原因。

元素的 `TYPE-TREF` 按类型形状选择，和 Simulink 自己能正常生成代码的组件写法一致：

- 没有缩放、没有单位、没有文本表 → 直接指向 `IMPLEMENTATION-DATA-TYPE`（平台类型）；
- 枚举文本表、或只有单位没有 factor/offset → 指向本工程写出的 `IMPLEMENTATION-DATA-TYPE`，
  它带 `TEXTTABLE` 或 `LINEAR` 的 `COMPU-METHOD`；这类元素**不需要**数据映射；
- 带 factor/offset → 写 `APPLICATION-PRIMITIVE-DATA-TYPE`，同时写一个同名
  `IMPLEMENTATION-DATA-TYPE`，并在 `.../DataTypeMappings/RoxyDataTypeMappings` 里给出
  `DATA-TYPE-MAP`。只有这类元素需要 Simulink 侧有应用类型到实现类型的映射。

这是为了解决 Simulink 的 `Expected application type to be mapped`：以前所有元素都是应用类型，
连 plain `uint8` 都要映射；现在普通、枚举、仅单位的元素直接落到实现类型，只有真正带缩放的
元素才进入映射集。带缩放的类型仍需要在 SLDD 里导入这份映射集（或在 AUTOSAR 字典里配置
App→Impl），最小可生成代码的示例就是用组件内部行为的 `DATA-TYPE-MAPPING-REFS` 指向这个映射集。

`RXA-3200` 写出的数据类型（应用类型叠在实现类型上；类型还没确认时 `Why` 会点明缩放仍未确认）、
`RXA-3201` 数据元素没有类型、`RXA-3202` 接口没有可写元素、`RXA-3203` 引用未解析、
`RXA-3204` 被排除对象及其原因、`RXA-3206` 单位名为了符合 ARXML 命名规则改写（Info，矩阵原文保留在
`DISPLAY-NAME` 里）、`RXA-3207` 有多少 PDU 没写发送/接收 ECU，因此目标 ECU 收不窄它们、
它们的信号总会导出（Info）、`RXA-3208` 哪些类型的文本表写成了 `TEXTTABLE` 计算方法（Info）、
`RXA-3209` 同一个类型既有文本表又有 factor/offset，文件只写文本表，缩放没有写进去（Warning，
用 `Edit…` 把缩放改回 1/0，或在矩阵文件里去掉文本表后重新导入）、`RXA-3210` 源文件里的名字不能直接
当 ARXML SHORT-NAME（含空格/符号/下划线、超长，或与同包对象只差大小写），文件里改写成合法且唯一的短名
（Info，报告行写明原文和实际写出的名字）、`RXA-3205` 勾选的 ECU 什么都够不着（没有可写对象）——
最后这种**不写文件**，过去这种情况会写出一份格式正确但空无一物的 ARXML，看起来像成功了。

矩阵里写成文本表的信号（例如 `0 = 停车`、`1 = 前进`）在导出的文件里是
`CATEGORY TEXTTABLE` 的 `COMPU-METHOD`：每个值一条 `COMPU-SCALE`，上下限都是那个原始码，
`VT` 保留矩阵里的原文（中文也原样写出），类型的 `SHORT-NAME` 由信号名构成。MATLAB 要求每条
`COMPU-SCALE` 有一个能当 C 标识符的名字（`SYMBOL` / `SHORT-LABEL`），所以文本是标识符时直接用
（`Off`），否则转写成标识符（`0 = Drive` → `N0_Drive`），完全不含 ASCII 的中文按原始码写成
`Value_0`、`Value_1`，同一张表里重名再编号；原文仍在 `VT` 里。文本表与 factor/offset 不能同时
表达，两者都有时文件保留文本表，`RXA-3209` 点名被舍掉的缩放。

目标 ECU 的勾选只收窄**声明了收发关系**的 PDU：没有写 sender/receiver 的 PDU 不属于任何 ECU，
按帧分组的接口照常导出，并在 `Export Log` 里由 `RXA-3207` 说明。所以像 `<redacted-network>.arxml` 这样
52 个 PDU 全都没有 OUT 组的矩阵，仍然能导出全部接口，不会被"什么都够不着"拦住。

文件里的每个名字与路径段都必须是 ARXML 标识符（字母开头，后面只能是字母、数字、下划线）。
一个不合格的名字会让 MATLAB 整份文件校验失败，所以矩阵里写成 `%`、`km/h`、`°C`、`1/s` 的单位
不会变成 `_`：符号按读音写进名字（`pct`、`km_per_h`、`deg_C`、`N1_per_s`），矩阵里的原文保留在
`DISPLAY-NAME` 里；名字以数字开头时补一个 `N`（`1/s` → `N1_per_s`）；两个单位写成同一个名字时，
后出现的编号（`m`、`m_2`、`m_3`）。

无界面验证：`--export-arxml <out.arxml> <矩阵.arxml|dbc>` 会读矩阵、生成、按全部 ECU 规划、
写出文件并打印未解析引用数（不为 0 时退出码 1）。`--export-sample <out.arxml>` 走同一条路，
但用的是内置示例矩阵。`--write-matrix <out.arxml> <矩阵.arxml|dbc>` 把矩阵写回成新文件，再读回并打印
计数、错误与警告数；`--write-sample-matrix <out.arxml>` 对内置示例做同一件事。

已在本机 MATLAB R2025b 实测：`arxml.importer` 能打开并校验导出的文件——内置示例和
`Comfort.arxml` 生成的两份接口文件都通过了；另存的矩阵文件（内置示例与
`<redacted-network>_500K.arxml`）也通过了 `arxml.importer` 的 schema 校验。从 `<redacted-network>.dbc`
导入后生成的接口文件与矩阵文件同样通过。`getComponentNames` 正常返回 0 个组件，说明通过了
schema 校验而不是报"无法验证"。
**未实测**：在 System Composer 里用这些接口建模型。按第一版边界本工具不写 SWC / Composition /
Port，这一步需要你在 System Composer 里引用接口后自行确认；确认之前不要宣称 System Composer 兼容。

## 撤销与重做

`Ctrl+Z` 撤销、`Ctrl+Shift+Z` 重做，`Edit` 菜单里同名两项在没有可撤销操作时是灰的。
一步 = 你的一次操作：改名字、改注释、换数据类型、改规则下拉项、勾选 PDU 是否参与生成、
勾选导出 ECU、`Confirm data types`、`Generate Interfaces` 都各算一步；
勾几行再 `Set data type for N` 也是一步，撤销一次整批退回原来的类型。
同一个输入框里连打几个字符算一步，不会让你按十次撤销才退回去。
撤销会把规则输入框、表格、Inspector 和底部报告一起恢复到当时的样子——报告与模型必须同时回到
上一步，否则屏幕上会留下已经撤销掉的那份说明。`Generation Log` 里会多一行
`Undid …` / `Redid …`，撤销这件事本身也留了记录。
最多往回 25 步；新建工程、打开工程或读入矩阵会清空这段历史。

## 当前限制

- 读取只覆盖通信矩阵（AUTOSAR Classic 系统描述 / FIBEX）。跨文件引用、SWC 与
  服务接口暂不解析，遇到缺失的部分会报诊断。信号组会从真实矩阵的 `I-SIGNAL-GROUP`
  读进来（成员也各自有 PDU 内的位置，分组不影响位置）；`MULTIPLEXED-I-PDU` 还不解析，
  本机没有带多路复用的真实矩阵可对照，这类 PDU 不会被当成普通 PDU 读入，其中的信号会以
  “没有映射进任何 PDU”出现。
- 导出不写 SWC / Composition / Port，也不写 `SW-ADDR-METHOD` 之外的地址分配配置。
- `Undo` / `Redo` 只回到上一次**你的操作**为止（最多 25 步，见上）。
- `Edit ▸ Preferences…` 只管理工程的表格布局：列出工程记住了哪几张表的排序、状态筛选和拖过的列宽，
  每张表一个 `Clear` 把它放回默认布局（这一步会标记工程未保存，`Save Project` 后生效）。
- 面板用可拖拽分栏固定布局，不是可停靠窗口。表的列宽、排序与状态筛选**会随工程文件保存**：
  列边界可以拖动改宽度，`Save Project` 会记住每张表的排序列、状态筛选和拖过的宽度，
  重新打开工程就是关掉的樣子；`New Project` 或读入新矩阵回到默认布局。
- 类型只在矩阵确实给出缩放与单位时才写这些值，不做推测。
