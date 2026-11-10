# 矩阵 ARXML 输出变化说明(roxy-can 测试用)

日期:2026-11-10  
相关提交:`e3fb404`(COMPU-METHOD 名称)、`b58f64d`(SYSTEM-SIGNAL 标记)、
`b014ab2`(量程拆分方法的后缀),以及之后的文档提交。  
**影响范围:只影响 `导出 → 导出矩阵 ARXML`(matrix ARXML)。** Interface ARXML、FIBEX、
DBC 的写法没有变化。

## 测试文件

```
C:\Users\chemp\source\rust\roxy-output-test\VehiclePlatform_Matrix_431.arxml
```

- 由提交 `b014ab2` 的构建从内置示例矩阵导出;
- AUTOSAR 4.3.1(`AUTOSAR_00044.xsd`,文件头 `schemaLocation` 可确认);
- 6 ECU / 4 network / 13 frame / 20 PDU / 55 signal / 5 signal group;
- 31 个 `COMPU-METHOD`、55 个带标记的 SYSTEM-SIGNAL;
- 复现方式:启动工具 → `加载示例` → `导出预览` 把 Schema 选 AUTOSAR 4.3.1 →
  `导出 → 导出矩阵 ARXML`。换 R21-11 / R23-11 时以下变化完全相同。

旧输出(本次修改前)可用提交 `f4f4181` 的构建按同样步骤生成,用于对比:旧输出每个信号
一个方法,共 43 个,名称形如 `EngineStatusEngineSpeed`。

## 1. COMPU-METHOD:名称、复用、默认编码、量程拆分

### 1.1 名称来自目录,不再由 PDU+信号拼接

旧:每个信号各写一个 `COMPU-METHOD`,名字是 `<PDU短名><Signal短名>`,例如
`EngineStatusEngineSpeed`。

新:名字取 `计算方法` 页目录条目的 `SHORT-NAME`,例如:

```xml
<COMPU-METHOD>
  <SHORT-NAME>EngineSpeedEncoding</SHORT-NAME>
  <CATEGORY>LINEAR</CATEGORY>
  <UNIT-REF DEST="UNIT">/Matrix/Units/Rpm</UNIT-REF>
  ...
</COMPU-METHOD>
```

名称本身没有稳定 ID 语义;请不要按旧名字或新名字做匹配,按 `COMPU-METHOD-REF` 路径匹配。

### 1.2 一个方法被多个信号共用

同一编码只写一次,多个 `I-SIGNAL` 的 `SYSTEM-SIGNAL/PHYSICAL-PROPS` 指向同一个路径。
示例:`TransmissionOverTempEncoding` 被 `BodyCommandCounter`、`ObjectId`、
`CameraFrameValid`、`Door*` 等 **12 个信号**共用,方法内容为 LINEAR、factor 1、offset 0、
无 limits、无单位。

```xml
<SYSTEM-SIGNAL>
  <SHORT-NAME>BodyCommandCounter</SHORT-NAME>
  <DESC><L-2 L="FOR-ALL">Roxy synthetic SYSTEM-SIGNAL: ...</L-2></DESC>
  <PHYSICAL-PROPS>
    <SW-DATA-DEF-PROPS-VARIANTS>
      <SW-DATA-DEF-PROPS-CONDITIONAL>
        <COMPU-METHOD-REF DEST="COMPU-METHOD">/Matrix/CompuMethods/TransmissionOverTempEncoding</COMPU-METHOD-REF>
      </SW-DATA-DEF-PROPS-CONDITIONAL>
    </SW-DATA-DEF-PROPS-VARIANTS>
  </PHYSICAL-PROPS>
</SYSTEM-SIGNAL>
```

### 1.3 默认编码也会写方法

只要矩阵目录里已有对应方法,即使信号是“factor 1 / offset 0 / 无单位 / 无值表”,也会写出
`COMPU-METHOD` 并让信号引用它(以前这类信号完全没有 `COMPU-METHOD-REF`)。解码结果不变,
只是文件里多了一个显式的 LINEAR 1/0 方法。

### 1.4 同一编码、不同物理量程 → 拆成两个方法

目录只按 factor/offset/unit/value table 区分,RANGE 是每个信号自己的。为了不把第一个信号的
limits 泄漏给共享同一编码的其他信号,写出时会把“同一目录方法 + 不同量程”拆成多个
`COMPU-METHOD`,第一个用目录名,后续用 **名称后缀**。

示例:

- `CoolantLevelEncoding`:factor 0.4、unit `%`、limits 0..250,被 `CoolantLevel` 使用;
- `CoolantLevelEncodingN11`:同样的 factor/unit,但**没有 limits**,被 `ObjectConfidence`、
  `DiagFuelLevel`、`StateOfCharge`、`AcceleratorPedal` 使用。

后缀由命名冲突处理生成(样例里是 `N11`),**不稳定,不要按名字解析**;应以每个信号实际指向
的 `COMPU-METHOD-REF` 为准。量程不同的拆分是有意行为,保证每个信号的 min/max 在导入后保持
原值。

### 1.5 导入侧

导入会先读文件里的整个 `COMPU-METHOD` 目录(名称、UNIT-REF、factor/offset、value 表),
再按内容把信号映射回目录条目;因此 `导出矩阵 ARXML → 导入矩阵` 后信号仍引用原名,供应商
对比也不会再把计算方法的改名当成冲突。

## 2. SYSTEM-SIGNAL:包装标记

矩阵模型允许信号没有独立的 `SystemSignal`。写出时仍会生成一个 `SYSTEM-SIGNAL` 来承载
`COMPU-METHOD-REF` 等物理属性,但会加一条 `DESC` 标记;`I-SIGNAL` 照旧引用它:

```xml
<SYSTEM-SIGNAL>
  <SHORT-NAME>EngineSpeed</SHORT-NAME>
  <DESC>
    <L-2 L="FOR-ALL">Roxy synthetic SYSTEM-SIGNAL: the matrix has no system signal for this I-SIGNAL.</L-2>
  </DESC>
  <PHYSICAL-PROPS>... COMPU-METHOD-REF ...</PHYSICAL-PROPS>
</SYSTEM-SIGNAL>
```

```xml
<I-SIGNAL>
  <SHORT-NAME>EngineSpeed</SHORT-NAME>
  ...
  <SYSTEM-SIGNAL-REF DEST="SYSTEM-SIGNAL">/Matrix/SystemSignals/EngineStatus/EngineSpeed</SYSTEM-SIGNAL-REF>
</I-SIGNAL>
```

导入时:

- 带标记的 SYSTEM-SIGNAL 仍提供计算方法/单位;
- 但不会把 `signal.system_signal` 填上,也不会报 `RXA-1123`(引用不存在);
- 真正共享的 SYSTEM-SIGNAL(扇出)不受影响,行为和以前一致。

**测试含义**:本文件里 55 个 SYSTEM-SIGNAL 全部带这个标记,它们不代表真实的逻辑信号扇出;
如果下游工具把它们当作独立 system signal 或 fan-out,请记录为该工具的行为差异。

## 3. 没有变化的部分

- 文件头与 schema 选择、包路径(`/Matrix`、`/Cluster`、`/ECU`)、元素顺序;
- Frame / PDU / Signal / Signal Group / ECU / Network 的结构与引用;
- `COMPU-METHOD` 的 CATEGORY、factor、offset、unit、value table 语义;
- FIBEX、Interface ARXML、DBC 的写法;
- 无 `SystemSignal` 的信号仍然写 `SYSTEM-SIGNAL-REF`(只是带标记);
- 内部引用检查通过,文件可被本工具重新导入。

## 4. roxy-can 测试清单

1. 用 AUTOSAR 4.3.1 导入 CANoe / AUTOSAR Explorer,确认 55 个 signal、单位、缩放、值表解码
   与旧文件一致。
2. 确认没有重复的 `COMPU-METHOD` 短名;共享方法的多个信号引用同一路径。
3. 确认默认编码信号也有 `COMPU-METHOD-REF`(LINEAR 1/0),解码仍为原值。
4. 对 `CoolantLevelEncoding` 与 `CoolantLevelEncodingN11` 分别检查 limits:前者 0..250,
   后者无 limits;对应信号解码后的物理范围不应互相串。
5. 检查 SYSTEM-SIGNAL 的 `DESC` 标记;如果工具把它当真实 system signal,记录行为。
6. 若再导出/回读,信号的方法名、min/max、factor/offset/unit 应保持稳定。
7. XSD 校验(AUTOSAR_00044.xsd)。

## 5. 已知的、与本次输出变化无关的往返噪声

用“本工具导出 → 再与本工具主矩阵对比”时,除了上面的变化,仍有 15 行差异,不是本次修改
引入,也不影响导入:

- Frame `Cycle`:非信号根 PDU 的周期不写 ARXML(`RXA-3321`);
- PDU `Receivers`:信号/PDU 接收关系在写出与读回时归属不完全对称(8 行);
- SoAd `Routes/Provided/Consumed`:SoAd 往返是近似(3 行);
- 1 行是验收时故意改的 MAC。

这些是后续可继续收敛的项,roxy-can 测试时不要把它们归因到 COMPU-METHOD 或 SYSTEM-SIGNAL
的改动上。
