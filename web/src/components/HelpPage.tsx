import { GLOSSARY, GLOSSARY_SOURCES } from "../glossary";

export function HelpPage() {
  return (
    <div className="help-page">
      <h2>Roxy ARXML 做什么</h2>
      <p>
        Roxy 读取通信矩阵（AUTOSAR ARXML 或 DBC），供你检查和编辑，并生成系统模型要绑定的
        发送方-接收方接口、数据元素和数据类型。应用组件、端口和行为在 Simulink System
        Composer 中构建。
      </p>
      <h3>范围筛选</h3>
      <p>
        帧、PDU、信号组和信号共用表格上方的“范围”栏。选择网络和 ECU，再把方向收窄为发送、
        接收或两者。切换这些页面时范围保持生效；点击“清除”会去掉范围，计数显示剩余行数。
      </p>
      <h3>全局搜索</h3>
      <p>
        按 <code>Ctrl+K</code> 打开全局对象搜索，可按名称搜索 Frame、PDU、Signal、ECU、
        Network、Interface、DataElement 和 DataType。上下键选择，Enter 打开，Esc 关闭。
        Frame 结果右侧还可以直接进入 <code>信号布局</code> 或 <code>FlexRay 槽位</code>。
      </p>
      <h3>追加 ARXML 文件</h3>
      <p>
        导入 ARXML 矩阵后，<strong>追加 ARXML</strong> 会把更多抽取内容追加到工程，而不是替换
        现有内容。已有对象、手工修改、删除和关系优先；新对象按 ARXML 路径匹配，已存在的路径
        会被忽略。只添加未匹配的对象及其带来的关系。规则和对生成对象的手工修改会保留，但工程
        回到“已导入”状态；在重新运行“生成接口”纳入新信号之前，“校验”和“导出”保持禁用。
        DBC 是一个自包含矩阵，不能追加到 ARXML 工程。
      </p>
      <h3>右键菜单</h3>
      <p>
        在表格行或通信矩阵的消息上点击右键。菜单可以编辑或重命名对象、复制名称，打开关联的
        帧、PDU、载荷、数据元素、数据类型和接口，把范围收窄到某个网络或 ECU，并列出某个 PDU
        的信号。数据类型、单位和基础类型行还可以显示引用它们的对象。方向键在菜单项之间移动；
        Escape、点击外部或调整窗口大小会关闭菜单。“删除”始终在最后，并保留确认步骤。
      </p>
      <h3>AUTOSAR 分层</h3>
      <table className="help-table">
        <thead>
          <tr><th>层</th><th>对象</th><th>所在位置</th></tr>
        </thead>
        <tbody>
          <tr>
            <td>通信</td>
            <td>帧、PDU、I-Signal、基础类型、计算方法</td>
            <td>网络…信号页面；保存矩阵时写出</td>
          </tr>
          <tr>
            <td>系统映射</td>
            <td>系统信号、数据类型映射集</td>
            <td>保存矩阵写系统信号；导出写映射集</td>
          </tr>
          <tr>
            <td>软件应用</td>
            <td>发送方-接收方接口、数据元素、应用数据类型、实现数据类型</td>
            <td>接口 / 数据元素 / 数据类型页面；导出时写出</td>
          </tr>
          <tr>
            <td>基础定义</td>
            <td>单位、计算方法、基础类型、数据约束</td>
            <td>基础类型 / 单位 / 计算方法页面；导出写出被使用的对象</td>
          </tr>
        </tbody>
      </table>
      <p className="hint">
        信号是 I-Signal：它的接收方就是该信号所在 PDU 到达的 ECU。接收方在 PDU 页面编辑。
        多个 I-Signal 可以引用同一个系统信号，这是 AUTOSAR 的信号扇出，每个实例仍属于一个
        PDU。系统信号在信号页面编辑。信号页面上的基础类型选择器选择一个已声明的
        SW-BASE-TYPE；编码决定是否有符号，位宽必须能容纳信号。同一 PDU 内的信号不能重叠，
        且必须落在 PDU 长度内；更新位必须在所有信号之外、PDU 之内。CAN FD 的 ContainerIPdu
        在 PDU 页面显示为类型“容器”；属性中列出所含的信号 PDU 及其全部信号。PDU 编辑器可以
        从未成帧的信号 PDU 创建容器，并编辑它们的头 ID 或偏移。多路复用 PDU 会列出静态和动态
        子 PDU；选择器字段和选择器信号在父对象上编辑，每个动态分支都会生成一个数据元素。导出
        预览会列出每个选择器代码及其信号，组件可以据此按选择器值切换。SecuredIPdu 显示为类型
        “安全”，并指向其载荷 PDU；属性中列出安全形式、头、数据 ID、新鲜度值 ID 以及引用的
        认证/新鲜度属性。载荷提供生成的应用信号；认证符和新鲜度值不会作为数据元素。使用独立
        认证符形式时，载荷在自己的帧中传输；否则载荷必须未成帧，并随安全 PDU 一起传输。
      </p>
      <p className="hint">
        计算方法可以是线性、文本表或线性 + 文本表。合并形式写一个线性缩放比例和精确文本值。
        每个生成的数据元素都有自己的应用数据类型，以对应信号命名（如 EngineSpeed），并通过
        DATA-TYPE-MAP 配一个同名实现数据类型，因此修改一个元素的类型不会影响另一个。
      </p>
      <p className="hint">
        以太网 VLAN ID 和物理层在网络页面编辑；每个 VLAN 写成独立的 EthernetPhysicalChannel，
        帧选择自己的 VLAN。ECU 编辑器选择该 ECU 的耦合端口 VLAN 成员关系和默认 VLAN；写回时
        输出 VLAN-MEMBERSHIPS 和 DEFAULT-VLAN-REF。PHY 写到每个 ECU 的耦合端口。以太网 ECU
        可以带单播 EUI-48 MAC，写在它的以太网通信控制器上。通用、用户定义和 IEEE 1722 帧类型
        在写回时保留。
      </p>
      <h3>导出内容</h3>
      <ul>
        <li>发送方-接收方接口及其数据元素。</li>
        <li>每个数据元素一个应用数据类型，以及同名实现类型、单位、计算方法和数据约束。</li>
        <li>数据类型映射集，每个应用类型一个 DATA-TYPE-MAP。</li>
        <li>
          不包含软件组件、端口或内部行为：这些在 System Composer 中构建，并让组件的数据类型
          映射引用指向 <code>&lt;package&gt;/DataTypeMappings/RoxyDataTypeMappings</code>。
        </li>
      </ul>
      <p className="hint">
        接口、数据元素和数据类型可以在属性面板中编辑。接口名称、元素所属接口/类型/备注以及
        数据类型名称、基础类型、单位和缩放会在“生成”后保留，并以 RXA-2205 报告。矩阵对象和
        生成对象上的“描述”字段是 AUTOSAR 的 <code>DESC</code> 段落，按带语言标记的 L-2 文本
        写出；它与 LONG-NAME 和通用 ANNOTATIONS 分离。
      </p>

      <h2>AUTOSAR 命名指南</h2>
      <p>
        名称使用英文大驼峰。schema 允许{" "}
        <code>[a-zA-Z][a-zA-Z0-9_]&#123;0,127&#125;</code>，但 AUTOSAR SW-C 命名约定对它覆盖的
        元素禁止下划线和元素种类前缀。
      </p>
      <h3>硬性约束</h3>
      <ul>
        <li>短名以字母开头，只能包含字母和数字。</li>
        <li>长度为 1–128 个字符；引用使用绝对或相对 shortName 路径。</li>
        <li>唯一性按大小写不敏感检查：<code>Status</code> 和 <code>status</code> 不能共存。</li>
      </ul>
      <h3>命名概念</h3>
      <table className="help-table">
        <thead>
          <tr><th>对象</th><th>规则</th><th>示例</th></tr>
        </thead>
        <tbody>
          <tr><td>ECU</td><td>角色名</td><td>EngineControl、BodyControl</td></tr>
          <tr><td>CAN 通信簇</td><td>网络名</td><td>CanPt、CanBd</td></tr>
          <tr><td>以太网通信簇</td><td>网络名；帧按长度区分，没有 FRAME-TYPE</td><td>EthBackbone、CameraStatus</td></tr>
          <tr><td>帧 / PDU</td><td>内容词干；需要时再加实例</td><td>EngineStatus、Mcu1StatusA</td></tr>
          <tr><td>信号</td><td>物理字段名；只在有歧义时加实例前缀</td><td>EngineSpeed、Mcu1Speed</td></tr>
          <tr><td>接口</td><td>内容名，不加种类前缀或实例</td><td>EngineStatus、WheelSpeed</td></tr>
          <tr><td>数据元素</td><td>字段名</td><td>EngineSpeed、DoorLockStatus</td></tr>
          <tr><td>数据类型</td><td>信号语义名，不加基础类型或种类前缀</td><td>EngineSpeed、GearPosition、GearRatio</td></tr>
          <tr><td>单位</td><td>可读 ASCII 名称，原文放在 DISPLAY-NAME</td><td>rpm、Nm、Pct、kmPerH</td></tr>
        </tbody>
      </table>
      <h3>命名检查清单</h3>
      <ul>
        <li>不要下划线。用大写分隔单词：<code>EngineControlEngineStatus</code>。</li>
        <li>不要 <code>If_</code>、<code>CM_</code>、<code>DC_</code> 或 <code>P_</code> 种类前缀。</li>
        <li>帧和 PDU 可以在不同包中共用同一个内容词干。</li>
        <li>标准 <code>AUTOSAR_Platform</code> 包保留其标准拼写。</li>
      </ul>
      <p className="hint">
        源文件名称如果无法原样写出，会变成信息行 RXA-3210；文件里始终使用清洗后、按大小写
        不敏感唯一的名称。
      </p>

      <h2>AUTOSAR 中英词汇对照</h2>
      <p>
        下表用于界面、矩阵和帮助中的术语对照。译法优先采用 MathWorks 中文文档、IBM 中文文档
        和公开专利/行业资料；缩写和 ARXML 元素名保留英文。个别术语在不同工具中会有别名，
        已在说明中注出。
      </p>
      {GLOSSARY.map((group) => (
        <section className="glossary-group" key={group.title}>
          <h3>{group.title}</h3>
          <table className="help-table glossary-table">
            <thead>
              <tr><th>英文</th><th>中文</th><th>说明</th></tr>
            </thead>
            <tbody>
              {group.entries.map((entry) => (
                <tr key={`${group.title}-${entry.en}`}>
                  <td><code>{entry.en}</code></td>
                  <td>{entry.zh}</td>
                  <td>{entry.note ?? "—"}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </section>
      ))}
      <h3>术语来源</h3>
      <ul>
        {GLOSSARY_SOURCES.map((source) => (
          <li key={source.href}>
            <a href={source.href} target="_blank" rel="noreferrer">
              {source.label}
            </a>
          </li>
        ))}
      </ul>
    </div>
  );
}
