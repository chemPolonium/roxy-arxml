# 后续能力

本清单只列尚未进入主线的方向，作为取舍依据，不是交付承诺。当前可用能力、页面操作和导出内容见 [README](../README.md)；软件边界见 [软件定位与流程边界](POSITIONING.md) 和 [System Composer / Simulink 能力边界](SYSTEM-COMPOSER-BOUNDARY.md)。

原则：只有出现明确项目需求，并且目标 System Composer 版本能实际消费时才启动；不为了“功能齐全”提前实现 TSN、交换机或完整 SOME/IP SD。

## SOME/IP 服务层

当前通信矩阵覆盖 SoAd 传输、SocketAddress、Connection Bundle、PDU 路由和 routing group，SOME/IP 只保留服务名称。需要进入 SOA/服务接口设计时再评估：

- service identifier、instance identifier、major/minor version；
- provided/consumed service instance、event group、event/field/method 名称与标识；
- SD 单播/多播端点和 SD 时序配置的读写子集；
- 服务、实例、端点与 PDU 路由对应的服务级矩阵视图；
- 只导出 System Composer 能直接消费的服务接口；SD、部署和事件组留在通信矩阵。

验收：一份 SOME/IP 样例导入后能列出服务实例及其服务 ID、实例 ID 和 event group；写回并重新导入不丢字段。

## LIN 与 FlexRay

当前只支持 CAN、CAN FD 和车载以太网。项目包含 LIN 时再扩展 LIN Cluster、Frame、Signal、调度表、PID/checksum 和 LDF 导入导出，并复用现有 PDU/信号/接口生成流程。FlexRay 只在明确需求下单独评估。

验收：一份 LDF 能导入、编辑并导出，不破坏现有 CAN/Ethernet 流程。

## 以太网高级能力

按“通信矩阵必需”和“网络配置专用”区分，以下能力不默认进入主线：

- 一帧承载多个 PDU 的 Ethernet 模型；
- 多播地址、SD 多播、服务发现拓扑；
- VLAN priority/PCP、untagged membership、QoS；
- TSN（802.1Qbv/Qav）、gPTP、交换机拓扑；
- E2E Profile、网络管理（NM/PNC）在矩阵中的声明。

如果项目不做 TSN/交换机配置，这些能力保持冻结，避免把工具做成网络配置器。

## 网关映射的深化

当前网关路由为 PDU 级，已校验网关网络归属、PDU 可达性和目标帧周期。出现项目需求时再评估：

- 信号级映射：同一 PDU 内只转发部分信号，或源/目标信号改名、缩放；
- 带宽占用估算和循环路径分析；
- R23-11 Gateway 模型的 ARXML 表达（标准 SystemTemplate 目前没有可移植的 gateway-route 元素）。

## 质量与交付

- AUTOSAR XSD/模式版本校验；
- 扩充真实 Vector/CANoe ARXML 和 DBC 回归语料；
- 大矩阵性能、导入/写回确定性和错误恢复；
- CLI/CI 回归、工程文件兼容和文档同步。

每次发布都应能用固定语料跑完整导入 → 生成 → 写回 → 重读 → 对比流程。

## 非目标

- 不生成 SWC、组件、端口、RTE 或 BSW/ECUC 配置。
- 不生成 ECU 代码、不编译、不烧写、不做 HIL。
- 不做需求管理、E/E 架构、线束、几何布置。
- 不扩展超出 System Composer 接口能力的结构化/序列化类型。
- 不为未确认的项目需求提前实现 TSN、交换机和完整 SOME/IP SD。
