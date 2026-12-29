# roxy-arxml → canvat 原生 GUI 迁移

迁移目标：把浏览器工作台（Preact + TypeScript + Vite，经 Axum 本地 HTTP 服务提供）
完整迁到 `canvat` 原生窗口。**迁移已完成**：默认且唯一的 GUI 是 canvat 原生窗口；
旧 Preact 前端、Axum 运行服务、`web/` 目录和 `rust-embed` 静态资源已从发布程序中移除。
`src/server/` 只作为测试期保留的历史 JSON API 契约夹具，不参与运行时构建。

依赖改为 GitHub 上的固定提交（与 `roxy-can` 相同）：
`canvat = { git = "https://github.com/chemPolonium/canvat", rev = "df60b5277024735e2a7b74e4f6628341076c24cd", default-features = false, features = ["window"] }`（v0.14.0）。
Direct2D / DirectWrite 原生窗口、集成无边框窗口 chrome 与原生贴靠/最大化动画、连续横向滚动的虚拟表格、三态表头排序（升序/降序/取消）、
交替行底色与表头/表体列分隔线、统一 3 行/列滚轮步进、精准触控板滚轮与横向滚轮、
`ListState` 鼠标滚轮/点击控制、表格 resize 指针辅助、矢量滚动条与 `BarStyle` 进度条、
覆盖层、图层局部不透明 backdrop、可配置窗口背景色、菜单（按下-拖动-释放选择、连续整行高亮、
分组/分隔线）、下拉/多选控件、可拖拽分栏、tooltip、确认对话框、`Theme` / `ThemePalette`
Dark / Orange / Roxy 预设、Markdown 富文本渲染、窗口位置/尺寸/最大化状态持久化、文件对话框、
窗口生命周期和后台重绘唤醒都来自该版本。
`roxy-arxml` 不使用与本应用无关的新能力：BigText 大字号层、像素定位文字层、
离屏 PNG 导出、代码编辑器、文件夹选择对话框与 `TreeState` 树形控件均未接入；
BigText 留给其他应用。
`Cargo.lock` 记录 git 提交与依赖解析结果；项目级 `.cargo/config.toml` 仅用于其余
crates.io 依赖的 `mirror` 别名，`canvat` 本身直接从 GitHub 获取。

## 已完成

### 原生外壳与基础交互

- 原生三栏工作台外壳：顶部菜单栏、筛选输入、页面列表、虚拟化表格、属性 Inspector、
  报告/校验/导出标签、底部帮助与状态栏；支持窗口尺寸变化和最小尺寸提示。
- 菜单栏下拉菜单、动态右键上下文菜单、`Ctrl+K` 命令面板（命令、全部页面和全局对象搜索）。
- `LayerStack` 浮层栈、模态暗化、外部点击/Esc 关闭、关闭后焦点恢复、嵌套下拉/多选弹层。
- `TableState` 虚拟化、列宽拖拽、排序、横向/纵向滚动、键盘与鼠标选择、右键菜单。
- canvat 0.3.0 矢量滚动条（含像素级拖动）已随表格与列表滚动条渲染启用。
- 0.3.1 的模态遮罩会压暗单元格、边界规则线和矢量层；底层表格滚动条在遮罩下正确变暗，
  模态自身的滚动条/矢量保持正常亮度。
- 0.3.1 的 tooltip 点击透传：通过 `OverlayRoute::ClosedPassThrough` 关闭 tooltip 后继续
  路由同一次点击，第一次点击即可选中下层对象；提示框带边框且文字保持常规字重。
- 模态表单把鼠标 Move/Up 事件转发给所有字段（含不可见字段的 outside 清理），垂直移动到
  另一行或标签列时前一字段的 hover/pressed 样式会正确清除。
- 分栏分隔条和表头列宽拖拽在悬停/拖动时使用水平或垂直 resize 鼠标指针。
- 0.4.0 的 `TableState` 横向滚动按连续字符格偏移工作：最大偏移严格等于
  `可滚列总宽 - 可滚视口宽`，滚动条拖动、Shift+滚轮、键盘滚动与左右边缘列裁剪口径一致，
  不会再整列跳屏或滚到只剩最后一列。
- 主题切换：顶部 `视图` 菜单可选择 `Roxy主题` / `Orange主题` / `Dark主题`，命令面板
  提供对应主题命令，`Ctrl+T` 在 Roxy → Orange → Dark 间循环切换；`canvat::Theme` /
  `ThemePalette` 已接入，`native/theme.rs` 只负责选择 `Theme::roxy()` / `Theme::orange()` /
  `Theme::dark()` 并暴露框架样式，应用侧删除手写 hex 调色板与按钮/表格/弹窗/菜单/tooltip 样式构造；
  所有页面、表格、属性栏、报告栏、模态表单、确认框、弹出菜单和 tooltip 共用同一套
  调色板 token。表单标签/输入/帮助/错误、命令面板输入、筛选框和确认框分别复用
  `Theme.field` / `Theme.dialog` 原生样式，自绘面板/文本仅引用 `ThemePalette` token。
  主题写入 canvat 共享状态文件（`theme=roxy/orange/dark`，旧 `light` 兼容读取为 Roxy），启动前通过
  `PersistedState::load` 恢复并在切换时通过 `Context::set_state_value` 持久化，
  默认 `Roxy主题`（`Theme::roxy()`）。
- 表头排序三态：0.6.0 的 `TableState` 原生按“不排序 → 升序 → 降序 → 不排序”循环，
  第三次点击发出 `TableEvent::SortCleared { col }`；roxy 在收到 `SortChanged` /
  `SortCleared` 后重建显示顺序并恢复原始数据顺序，表头箭头由 canvat 绘制。
- 0.5.0 / 0.6.0 的 `Backdrop` 与 `View::cover` 已接入：每个浮层窗口只在自己矩形内
  通过 `Backdrop::OpaqueLocal` / `apply_for_layer` 清空并覆盖底层单元格、边界规则和
  矢量片段，模态弹窗窗口自身完全不透明，底层文字/线条/滚动条不会透出来；窗口外界面
  保持原颜色与内容不变（不压暗、不全屏覆盖）。弹出菜单、下拉和 tooltip 同样只在不透明
  矩形内显示。底部报告栏的标签页使用 `TabsState`，报告/校验/导出三个页签的内容由
  `MarkdownDocument::parse` + `MarkdownDocument::render` 按 `Theme.markdown` 原生渲染
  （标题、列表、加粗与引用块），删除应用层手写逐行 `print_clipped` 布局；0.6.0 的
  BigText 大字号功能未使用。
- 0.6.0 的窗口几何持久化已接入：`WindowConfig::state_path` 把窗口位置、尺寸和最大化
  状态保存到 `%LOCALAPPDATA%\roxy-arxml\window.state`（无 `LOCALAPPDATA` 时回退到
  `APPDATA` 或应用目录），启动时恢复并夹取到屏幕工作区。
- 0.6.0 的精准触控板滚轮累积与横向滚轮已接入：0.10.3 起 `TableState` 原生统一按
  3 行/3 列步进处理纵向、`Shift+滚轮` 与横向滚轮，删除 roxy 之前手写的表格滚轮拦截；
  左侧页面列表改用 `ListState::handle_mouse` / `handle_wheel` 原生点击、双击与 3 行滚轮。
- 0.8.0 的表格交替行底色已接入：`TableStyle` 配置 `row_style` / `row_alt_style`，
  `draw_table` 改由 `TableState::render_rows` 绘制整行底色（选中行仍由
  `selected_row_style` 覆盖），删除应用层手写的逐行 `fill_bg` 循环；0.10.5/0.10.7
  的表头/表体列分隔线字段由 `Theme.table` 提供。供应商文件比较弹窗的差异列表也改用
  `TableState`：列定义、表头、交替行/选中行底色、纵向滚动、滚轮与选中/激活事件均由
  canvat 原生处理，删除应用层手写的列表行背景与列偏移绘制。
- 0.9.0 的内置滚动条委托 `BarStyle`，0.9.0 的 `ProgressState::render_vector` 已用于
  后台生成/校验进度条；0.10.x 的菜单连续整行高亮与分组/分隔线样式由 `Theme.popup`
  直接提供，`PopupStyle` 不再在应用层手写。
- 0.10.6 的 `TableState::pointer_shape_at` / `cancel_drag` 已接入表头列宽拖拽指针与
  失焦时取消拖动，替代应用层手动 `TableHit::HeaderResize` 判断；0.10.8 的
  `WindowConfig::background` / `Context::set_background_color` 已接入，窗口边缘/离屏
  留白随深浅主题切换同步更新。0.10.9–0.10.12 的滚动保持修复、菜单 hover 清理和
  `SelectState` placeholder 背景修复随依赖更新自动生效。
- 最新无边框窗口支持已接入：`WindowConfig::borderless(true)` +
  `BorderlessChrome::Integrated`，第 0 行菜单栏右侧为原生最小化/最大化/关闭按钮预留
  `View::window_controls_rect()`，品牌文字避开控制区，菜单标题右侧空白注册为
  `View::add_window_drag_rect` 标题栏拖动区（支持原生拖动、贴靠、双击最大化/还原和圆角阴影）。
- 菜单新交互已接入：菜单打开时调用 `MenuState::clear_highlight()` 避免首项预高亮；
  宿主转发 Move/Drag/Up 以支持按下-拖动-释放选择、拖出菜单清除高亮和菜单外释放取消，
  同时保留点击菜单标题松开后菜单保持打开的行为。
- 最新已接入共享状态持久化：`canvat::PersistedState` 与 `Context::set_state_value`
  让主题选择（`theme=roxy/orange/dark`）和窗口几何共用同一个 `window.state` 文件，启动前
  恢复主题避免首帧闪烁；无边框窗口最大化时的客户区裁剪修复随版本自动生效。
  `SplitState::overlay_divider` 零格矢量分隔线与 `resize_grip(true)` 已接入三栏分栏：
  分隔线不占用字符行列，改为边界上的 1px 矢量线且只负责显示；交互改为各分栏右上角
  固定 1×1 格握柄（`render_divider` 原生绘制握柄/悬停/拖动状态，拖动与双击重置由
  canvat 原生处理）。宿主仍通过 `handle_mouse_low_priority` 传入内容认领结果：握柄
  优先于表头等控件，握柄之外内容优先于分隔条，报告标签页位于同一行时不再被边界命中带
  干扰。表头列宽指针改用 `TableState::pointer_shape_at_mouse` 的亚格精度判定。
  `DropdownButton` 下拉按钮仍不使用（roxy 顶部菜单栏与右键菜单继续使用 `MenuBarState`
  + `MenuState`；v0.14.0 菜单结果改为 `MenuPath`，roxy 取 `leaf_index()` 处理单层菜单）。
  v0.13.0 起滚动条统一使用 `ScrollbarStyle` / `Theme::scrollbar_style()`
  （页面背景轨道、40% 不透明度滑块与主题边框），Inspector 与表单滚动条改由
  `theme::scrollbar_style()` 提供样式；输入框接入 `TextInputState::set_focused`，
  筛选框/表单文本框/命令面板输入在失焦时显示 canvat 原生静态灰光标。
  v0.14.0 的表格自动列宽已接入：`reload_table` 用 `tables::content_widths` 计算每列
  含左右各 1 格渲染内边距的最大内容宽度，通过 `TableState::set_column_content_widths`
  交给 canvat 并调用 `auto_fit_columns`；双击表头列分隔线由 canvat 原生按该内容宽度
  自动调整分隔线左侧列宽，不误触发排序。主表与供应商比较表的单元格文本改用
  `TableState::render_cell_text`：按未裁剪列宽对齐并按左右裁剪偏移绘制、先清除可见
  旧字形，宽列横向滚动时文字随 `h_scroll` 正常移动，固定列和相邻列不会重叠或被旧帧
  残留覆盖；表头标题由 canvat `render_header` 用同样的裁剪方式绘制。v0.12.0 的 `TextInputState` 鼠标选择（点击定位光标、拖动选区、
  双击选词/三击全选、块光标保留底层字形）已接入筛选框、命令面板输入框与模态表单
  文本框，宿主转发拖动期间事件并显示 IBeam 光标。
- 导入格式支持 ARXML、DBC 与 ASAM FIBEX 3.x XML（`.xml` 后缀，按根元素识别）；FIBEX 读取簇时序、通道/frame triggering、PDU/signal 实例、CODING/UNIT-SPEC 与 ECU connector 端口方向，详细说明见 README。
- 三栏分栏使用 `SplitState`：拖动页面栏 / 属性栏 / 报告栏分隔条调整宽高，双击分隔条
  重置该栏，`Ctrl+0` 重置全部，`Ctrl+1/2/3` 折叠/展开对应面板。
- 表格单元格使用 `TooltipState`：悬停时通过 overlay 层显示完整文本、`detail` 或 `title`
  提示（被截断的单元格也会显示完整内容）。
- 删除对象、套接字、连接束、SOME/IP 服务、网关路由和路由组前，以及未保存修改退出
  前使用 `ConfirmDialog` 确认（危险按钮、可取消、可键盘/鼠标操作，由 canvat 原生渲染
  与处理焦点/按键/点击）；退出确认按钮为“保存 / 放弃 / 取消”。
- 右侧 Inspector 中的对象引用（`Value::Ref` / `Value::Refs`）绘制为青色下划线超链接，
  悬停高亮并切换手形指针；点击后跳转到对应页面并选中目标对象。
- 右侧 Inspector 使用 `ScrollAreaState` 管理属性行（含自动换行后的物理行）：内容超出时
  显示矢量滚动条，鼠标滚轮、滚动条点击/拖动和捕获拖动均由 canvat 原生处理；切换选中
  对象时自动回到顶部。
- 搜索过滤与范围筛选：按网络 / ECU / 收发方向过滤帧、PDU、信号组和信号（网络与 ECU
  右键菜单设置，上下文菜单或命令可清除），状态栏显示范围。
- Windows 原生打开/保存文件对话框、文件拖放；动态标题、关闭确认（保存/放弃/取消）、
  应用图标；后台线程生成/校验 + `RepaintHandle` 主动唤醒重绘。
- 同步会话层 `native/session.rs` 直接调用共享领域模型与写出器，不经过 HTTP；
  所有修改可撤销/重做，失败编辑不污染撤销栈。

### 页面（22 个全部原生）

- 概览、通信矩阵（ECU 链路表）、网络流量（网络/帧负载与网关转发）、
  信号 / 槽位布局（位布局与 FlexRay 调度表）。
- 以太网（SocketAddress / SoAd Bundle / RoutingGroup）、SOME/IP 服务、网关。
- 网络、ECU、帧、PDU、信号组、信号。
- 接口、数据元素、数据类型、基础类型、单位、计算方法。
- 导出预览（导出计划、ECU 端口、SOME/IP 服务、网关、多路复用、排除项、阻断项、
  基线摘要与变更）、映射规则（动态选项与结果预览）、帮助。

### 编辑器与命令

- 通用模态表单框架 `native/form.rs`：可滚动字段、文本/数字输入、复选框、可搜索单选
  下拉、多选清单、提示行、错误行、删除按钮、嵌套弹层与键盘/鼠标操作。
- 矩阵对象编辑器：ECU（网络、MAC、以太网 VLAN 成员/默认 VLAN）、网络（CAN/CAN FD、
  Ethernet VLAN/PHY、FlexRay 簇参数）、帧（CAN/FlexRay/Ethernet、PDU 列表、发送/接收方）、
  PDU（Signal / Container / Multiplexed / Secured 全部字段）、信号（布局、编码、量程、
  目录关联、文本表、发送方）、信号组。
- 目录与生成模型编辑器：Unit（含合并到其他单位）、CompuMethod（线性/文本表/线性+文本表）、
  Interface、DataElement、DataType；类型复核确认与清除人工确认。
- 以太网/SoAd 编辑器：SocketAddress、SoAd Bundle（PDU 路由与路由组）。
- SOME/IP 服务编辑器（事件组/事件/方法/参数/字段/消费方/SD 配置）。
- 网关路由编辑器（ECU、源/目标网络与 PDU、信号级映射）。
- 对象说明 DESC、重命名、路由组重命名、删除（可撤销）、新建。
- 规则编辑器：接口前缀、包路径、分组、命名、类型映射、两开关、类型共享、参与生成的
  PDU；规则页选项行 Enter 即可应用。
- 供应商文件对比与合并：只读差异、新增/已更改选择、全选、添加全部新对象、应用所选
  （Changed 应用全部可合并字段）、导出差异 CSV。
- 接口 ARXML drift 对比、SWC 端口 ARXML 检查、基线设置与基线变更 CSV、可追溯性 CSV。
- 导出：接口 ARXML、矩阵 ARXML、按网络范围矩阵 ARXML、DBC（可选择网络）、FIBEX
  （可选择网络）、选中 ECU ARXML 抽取、按 ECU 导出 DBC（可选择 ECU/网络）、当前表 CSV、
  接口/矩阵/ECU 导出结果报告。
- 工程命令：新建、加载示例、导入 ARXML/DBC、追加 ARXML、打开/保存/另存 `.raproj`
  （兼容打开旧版 `.roxyproj`）、
  导出 ECU 范围、撤销/重做、schema 切换（R21-11 / R23-11 / AUTOSAR 4.3.1）。

## 已移除

- `--web` 启动入口与 Axum 监听服务。
- Preact/TypeScript/Vite 前端 `web/`（包括静态资源和前端构建配置）。
- `rust-embed` 与 `mime_guess` 运行依赖、`build.rs` 的前端资源重建钩子。
- 运行时的 JSON HTTP API；`src/server/` 与 `axum`/`tokio`/`tower` 等只在测试期编译，
  用于保留既有领域命令契约回归。运行依赖仅保留核心领域、DBC/ARXML 解析与 canvat。

## 验证

```powershell
cargo test --all-targets
cargo check --all-targets
```

原生侧测试会把所有页面在示例矩阵上绘制到 `canvat::Buffer`，确保表格构建、布局和绘制
不会 panic；还会构建、渲染并提交全部原生编辑器表单。领域模型的既有测试、历史 JSON
契约测试与 XSD/语义校验继续运行。
