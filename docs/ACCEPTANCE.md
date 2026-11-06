# MATLAB / DaVinci 验收

本文件记录工具输出（Interface ARXML、matrix ARXML、ECU Extract、DBC）在 MATLAB
System Composer / DaVinci Configurator 的验收步骤与结果。目标、范围与进度见
[PLAN.md](PLAN.md)。

## 1. MATLAB R2025b 已完成的验证

环境：MATLAB R2025b，AUTOSAR Blockset 25.2，System Composer 25.2。

- **Interface ARXML**：导入得到 14 个 DataInterface 和 2 个 ServiceInterface。
  `CameraService/GetCameraStatus` 的 IN 参数 `ObjectCount`、`CameraService/GetObjectCount`/
  `SetObjectCount` 的 field getter/setter，以及 `VehicleSpeedService/GetVehicleSpeed`/
  `GetEngineSpeed` 的 OUT 参数 `EngineSpeed` 均保留在导入结果中。ECU port map 同步列出
  这些服务的 Server/Client 端口。
- **matrix ARXML**：`arxml.importer` + `updateArchitecturalData` 导入含 CAN/CAN FD、
  Ethernet VLAN、Container/Multiplexed/Secured PDU、SoAd、SecOC props 和网关帧的文件，
  无 XSD 错误；更新报告没有自动或手动工作区更改。
- **R23-11 限制**：SystemTemplate 没有可移植的 SOME/IP service instance 部署和
  gateway-route 元素；二者不写入 matrix ARXML，保留在工程、CSV、interface 导出和诊断
  报告中（`RXA-3319`、`RXA-3320`）。

## 2. DaVinci 验收夹具

本机没有 DaVinci Configurator。夹具由内置示例矩阵生成（6 ECU、4 网络、13 帧、20 PDU、
55 信号，含 Container、Multiplexed、SecOC、SoAd、SOME/IP 服务实例、两个 Ethernet VLAN
和一条跨总线网关路由），默认生成在仓库外的 `roxy-arxml-davinci-acceptance` 目录，不进入
版本库。

| 文件 | 覆盖内容 | 导入后的检查点 |
|---|---|---|
| `VehiclePlatformClusterDisplayExtract_Matrix.arxml` | 跨 CanBd/CanPt/EthBackbone 三总线的 ECU Extract | ECU、3 个网络、帧/PDU/信号、以太网 VLAN/SoAd/SocketAddress、以它为网关的路由表 |
| `VehiclePlatformEngineControlExtract_Matrix.arxml` | CanPt/CAN FD 成员的 ECU Extract | CAN 与 CAN FD 帧、信号组、量程/单位 |
| `VehiclePlatformTransmissionControlExtract_Matrix.arxml` | CanPt/CanFd 成员的 ECU Extract | SecOC payload 帧的应用信号、CAN FD 帧标志 |
| `VehiclePlatform_ClusterDisplay_CanPt.dbc` | 单 ECU 单网络 DBC | Com/CanIf 报文、信号、周期、`GenMsgCycleTime` |
| `VehiclePlatform_ClusterDisplay_CanBd.dbc` | 单 ECU 单网络 DBC（含 Multiplexed 报文） | 多路复用报文按普通报文导入时的表现 |
| `VehiclePlatform_TransmissionControl_CanFd.dbc` | 单 ECU CAN FD DBC（SecOC payload） | 仅应用信号，无认证/新鲜度字段（预期，`RXA-3404`） |
| `VehiclePlatform_CanPt.dbc` / `VehiclePlatform_CanBd.dbc` | 整网 DBC | 全部报文与节点表 |
| `VehiclePlatform_Sample_Matrix.arxml` | 完整矩阵 ARXML（参考） | 一般不由 DaVinci 直接消费；用于对照 Extract 是否只裁掉了无关内容 |

## 3. 生成命令

在仓库根目录执行；ECU 级文件走 HTTP API：

```powershell
target\release\roxy-arxml.exe --write-sample-matrix <夹具目录>\VehiclePlatform_Sample_Matrix.arxml
target\release\roxy-arxml.exe --export-dbc <夹具目录>\VehiclePlatform_CanPt.dbc --network CanPt <夹具目录>\VehiclePlatform_Sample_Matrix.arxml
```

ECU Extract 与单 ECU DBC 用服务 API：启动 `roxy-arxml.exe`（`ROXY_NO_OPEN=1`），
`POST /api/sample` 载入示例后依次调用 `POST /api/matrix/save-ecu`（`{"ecu": <id>}`）
和 `POST /api/export-dbc-ecu`（`{"ecu": <id>, "network": <id>}`），保存返回的 `content`。
示例 ECU id：EngineControl=0、TransmissionControl=1、BodyControl=2、ClusterDisplay=3、
SafetyController=4、CameraSensor=5；网络 id：CanPt=0、CanBd=1、CanFd=2、EthBackbone=3。

已知会被阻断的组合，不要当缺陷记录：任一帧携带 Short/Long header 的 ContainerIPdu 时，
整网 DBC 不写出（`RXA-3402`；示例的 CanFd 含 SensorContainer，因此整网 CanFd DBC 被阻断，
单 ECU CanFd DBC 选用 TransmissionControl 规避）；SecOC 结构不进 DBC（`RXA-3404`）。

## 4. 验收步骤

1. 记录环境：DaVinci Configurator 版本、支持的 AUTOSAR 模式版本、导入入口
   （工程向导 / DBC 导入 / ECU Extract 导入）。
2. 导入 ECU Extract ARXML。检查：ECU 名称、网络与 VLAN、帧与 PDU 数量、信号布局
   （起始位/字节序/factor/offset/单位/量程）、信号组、SoAd SocketAddress 与连接
   bundle、SOME/IP 服务实例是否出现。记录导入器报错与警告。
3. 导入单 ECU DBC。检查：报文、信号、周期、值表、扩展帧；确认 DaVinci 接受的
   DBC 方言（`VFrameFormat`、`SIG_VALTYPE_` 等）。
4. 对照完整 matrix ARXML，确认 Extract 只裁掉了与目标 ECU 无关的内容。
5. 把结果填入下表，并据此更新 [PLAN.md](PLAN.md) 的 G4 状态和结论。

## 5. 预期诊断与已知限制

- matrix ARXML 文件头默认声明 `AUTOSAR_00050.xsd`（AUTOSAR R21-11）；Export Preview 的
  `Schema` 还可切换 `AUTOSAR_00052.xsd`（R23-11）和 `AUTOSAR_00044.xsd`（AUTOSAR 4.3.1）。
  前两者通过 MATLAB R2025b 的 XSD 校验；4.3.1 的 FlexRay cluster 已按 AUTOSAR Explorer
  模板写出，但完整 ARXML 在 CANoe 的导入仍未通过。DaVinci 若要求其他模式版本，再扩展
  G4 的 schema 选项。
- SOME/IP 服务实例部署与网关路由不写入 matrix ARXML（`RXA-3320`/`RXA-3319`），
  导入 DaVinci 时这两类按预期缺失。
- 非信号根 PDU 的周期不写入 ARXML（`RXA-3321`）；`I-SIGNAL-I-PDU-GROUP` 只列
  ISignalIPdu（`RXA-3322`）。
- SecOC 的密钥、CryptoServiceMapping 与认证算法不在矩阵模型内，由 BSW/SecOC 配置提供。

## 6. 结果记录

| 日期 | DaVinci 版本 | 夹具 | 结果 | 缺口与后续 |
|---|---|---|---|---|
|  |  |  |  |  |

## 7. 结论回写

- 全部夹具导入通过：G4 标为“已完成”，并在 [PLAN.md](PLAN.md) 记录 DaVinci 版本和
  AUTOSAR 模式版本。
- 只有部分通过：把失败项按“矩阵表达 / 导出 schema / DaVinci 方言”分类，回到 G5 或
  G4 的 schema 选项。
- 需要 R23-11：在 Export Preview 的 `Schema` 选择 R23-11；目标工具要求其他模式时再扩展选项。
