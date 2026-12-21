# roxy-arxml → canvat 原生 GUI 迁移

迁移目标：把浏览器工作台（Preact + TypeScript + Vite，经 Axum 本地 HTTP 服务提供）
迁到 `canvat` 原生窗口。旧浏览器界面在迁移期间保留，通过 `roxy-arxml --web` 启动；
默认启动改为 canvat 原生窗口。

依赖固定为 crates.io 上的 `canvat = "0.2.0-alpha.7"`，只启用 `window` 特性：
Direct2D / DirectWrite 原生窗口、覆盖层、菜单、虚拟表格、文件对话框、窗口生命周期和
后台重绘唤醒都来自该版本。`Cargo.lock` 记录 crates.io 版本与校验和；项目级
`.cargo/config.toml` 暂把本机全局配置里的 `mirror` 别名指到已同步 alpha.7 的
crates.io 镜像（rsproxy），待清华稀疏索引同步后可删除，不影响其他环境直连 crates.io。

## 已完成（第一阶段）

- 原生三栏工作台外壳：顶部菜单栏、筛选输入、页面列表、虚拟化表格、属性 Inspector、
  报告/校验/导出标签、底部帮助与状态栏；支持窗口尺寸变化和最小尺寸提示。
- 页面与表格：
  - 概览、通信矩阵（ECU 链路表）、网络、ECU、帧、PDU、信号、信号组；
  - 接口、数据元素、数据类型、基础类型、单位、计算方法；
  - 导出预览（导出计划、排除项、阻断项）、映射规则（规则选项与当前值）、帮助。
- 交互基础设施：
  - 菜单栏下拉菜单、右键上下文菜单、`Ctrl+K` 命令面板；
  - `LayerStack` 浮层栈、模态暗化、外部点击/Esc 关闭、关闭后焦点恢复；
  - `TableState` 虚拟化、列宽拖拽、排序、横向/纵向滚动、键盘与鼠标选择；
  - 搜索过滤与表格单元格筛选；
  - Windows 原生打开/保存文件对话框、文件拖放；
  - 动态标题、关闭确认（有未保存修改时保存/放弃/取消）、应用图标；
  - 后台线程生成/校验 + `RepaintHandle` 主动唤醒重绘，不依赖高频 Tick。
- 已接通的工程命令：
  - 加载示例、导入矩阵（ARXML/DBC）、追加 ARXML、打开/保存 `.roxyproj`；
  - 生成接口、校验、撤销/重做、切换 AUTOSAR schema（R21-11 / R23-11 / 4.3.1）；
  - 导出接口 ARXML、导出矩阵 ARXML、导出 DBC、导出 FIBEX、导出当前表 CSV、
    导出选中 ECU 的矩阵抽取 ARXML。
- 同步会话层 `native/session.rs` 直接调用共享领域模型与写出器，不经过 HTTP。

## 待迁移

- 复杂编辑器与表单：矩阵对象编辑器（Frame/PDU/Signal/ECU/Network 创建与修改）、
  目录编辑器（Unit / CompuMethod）、SoAd / SOME/IP / Gateway 编辑器、接口/元素/类型编辑器。
- 页面内专用控件：通信矩阵 ECU × ECU 网格与消息详情、位布局/FlexRay 调度可视化、
  网络流量图、ECU/网络范围筛选、规则编辑、导出预览范围与基线操作。
- 供应商对比/字段级合并与导入报告、接口/SWC 对比、基线报告、结构化类型提示。
- 页面占位（当前显示“待迁移”）：可视化、网络流量、以太网、SOME/IP 服务、网关。
- 迁移完成后移除 Axum 服务、`web/` 前端和 `rust-embed` 静态资源。

## 验证

```powershell
cargo test --all-targets
```

原生侧测试会把所有页面在示例矩阵上绘制到 `canvat::Buffer`，确保表格构建、布局和
绘制不会 panic；领域模型的既有测试与 XSD/语义校验继续运行。
