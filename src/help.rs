//! The naming guide page: AUTOSAR's identifier rules, naming by element
//! semantics across the communication and software-architecture layers, and a
//! complete VCU / four-motor-controller example.

use gpui_kit::component::label::Label;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::separator::Separator;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::{AnyElement, IntoElement, ParentElement, Styled as _, div, px};

use crate::style;

enum Block {
    Section(&'static str),
    Sub(&'static str),
    Text(&'static str),
    Bullets(&'static [&'static str]),
    Table([&'static str; 3], &'static [[&'static str; 3]]),
    Code(&'static str),
}

const BLOCKS: &[Block] = &[
    Block::Text(
        "本页把两件事分开：AUTOSAR 元模型的硬约束（名字形态、命名空间、引用），以及 AUTOSAR SW-C Modeling Guide 的命名约定（短名只用字母和数字、CamelCase、不用元素种类前缀）。硬约束和命名约定都在下面列出；工程上还可以按域和层分包，但包布局不是元模型要求。最后用一台 VCU 和四台电机控制器给出完整示例。",
    ),
    Block::Section("一、AUTOSAR 的硬约束与命名约定"),
    Block::Text(
        "每个 Identifiable/Referrable 对象都有一个 SHORT-NAME。schema 的 Identifier 约束是 [a-zA-Z][a-zA-Z0-9_]*、maxLength 128；AUTOSAR SW-C 命名规范进一步要求短名只用字母和数字、不用下划线（TR_SWNR_00003），并用大写字母分隔词干（TR_SWNR_00009）。路径由 / 分隔的 shortName 组成；引用可以是以 / 开头的绝对路径，也可以是相对于 ReferenceBase 的相对路径，但不能只写一个裸短名。字符串本身区分大小写，但 SHORT-NAME 的唯一性检查按大小写不敏感执行：X 和 x 不能在同一命名空间共存，同一个 AR-PACKAGE 内也不能重名。",
    ),
    Block::Bullets(&[
        "不能有空格、连字符、点号、百分号、斜杠或中文；中文、单位和原始拼写放到 DESC、LONG-NAME 或 DISPLAY-NAME 里。",
        "短名以字母开头，只含字母和数字；1/s 这类单位要转写成 N1PerS。下划线虽然被 schema 接受，但 SW-C 命名规范不允许。",
        "不同包里可以有同名对象；引用写绝对路径或相对路径，不能只写短名，也不能靠大小写区分两个对象。",
        "SW-C 命名规范不允许用元素种类前缀（TR_SWNR_00007）；I-SIGNAL、CAN-FRAME、I-SIGNAL-I-PDU 这些元素类本身已经说明对象是什么。名字应表达业务语义，不要用 If、Pdu、Cm 这类前缀补足语义；本工具默认不添加 If、CM、DC 前缀。标准包名（如 AUTOSAR_Platform）按规范拼写保留。",
    ]),
    Block::Section("二、通信层命名"),
    Block::Text(
        "通信层的名字描述总线上的对象：ECU 节点、CAN 网络、帧、PDU、I-SIGNAL 交互信号、SYSTEM-SIGNAL 系统信号、计算方法和单位。帧和 PDU 是具体的总线对象；按工程约定，常把发送方或通道写进它们的名字以便区分，但元模型并不要求。信号首先表达物理量；SYSTEM-SIGNAL 是可复用的系统层对象，名字应保持发送方中立。计算方法和单位描述物理量，可以被多个对象复用。",
    ),
    Block::Table(
        ["元素", "在元模型中的角色", "命名原则与示例"],
        &[
            ["AR-PACKAGE", "命名空间", "按域、层、类别分包是工程约定，元模型不规定固定布局；例如 /Powertrain/Communication/Signals"],
            ["ECU-INSTANCE", "物理 ECU 节点", "用节点名；VCU、MCU1"],
            ["CAN-CLUSTER", "CAN 网络/集群", "用网络名；CanPt"],
            ["CAN-FRAME", "总线上的帧", "表达载荷内容；同内容多帧时再加实例前缀；EngineStatus"],
            ["I-SIGNAL-I-PDU", "帧内的 PDU", "与帧使用同一内容词干；DoorLayout；和帧分属不同包时可以同名"],
            ["I-SIGNAL", "交互层信号", "表达物理量；同一物理量有多个发送方或同包重名时再加实例前缀；EngineSpeed、Mcu1Speed"],
            ["SYSTEM-SIGNAL", "系统层可复用信号", "与 I-SIGNAL 同一词干，不加发送方；EngineSpeed"],
            ["COMPU-METHOD", "原始值与物理值的换算", "用物理量命名；MotorSpeed。相同定义的多个信号共用一条"],
            ["UNIT", "物理单位", "用 ASCII 可读短名，原文放 DISPLAY-NAME；rpm、Nm、degC"],
            ["I-SIGNAL-GROUP", "信号集合", "用集合内容命名；WheelSpeeds"],
            ["数据元素（data element）", "软件侧没有 BUS-ELEMENT 这个元模型类；S/R 接口里的数据元素对应 VARIABLE-DATA-PROTOTYPE", "只写字段名；Speed、Torque、ErrorCode"],
        ],
    ),
    Block::Sub("通信层的命名原则"),
    Block::Bullets(&[
        "帧和 PDU 常带发送方或通道前缀，这是工程约定：Mcu1StatusA、DoorLayout。信号默认只写物理量（EngineSpeed），只有同一物理量有多个发送方、或同一包里重名时才加实例前缀。",
        "缩放和文本表在 COMPU-METHOD 里，单位是它引用的 UNIT；这些都不写进信号名，不要用 Mcu1SpeedX01 这种名字编码缩放。文本表是 COMPU-METHOD 的 category TEXTTABLE。",
        "方向不写进信号名。系统层由 ECU 的 COMMUNICATION-CONNECTOR 上的 I-SIGNAL-PORT / I-PDU-PORT / FRAME-PORT 的 COMMUNICATION-DIRECTION 表达；软件层由 P-PORT / R-PORT 及连接表达。",
        "按类别分到 /Frames、/Pdus 等包是推荐布局，不是元模型要求。不同包中的同名对象合法；只有放在同一个包里时才需要用 Pdu 后缀保证包内唯一。",
        "短名用 UpperCamel，并用大写字母分隔不同词干或编号；这是可读性约定，不是 schema 要求，避免随意缩写。",
    ]),
    Block::Section("三、软件架构层命名"),
    Block::Text(
        "软件架构层描述谁提供、谁请求哪些数据。SENDER-RECEIVER-INTERFACE 是类型，可被多个组件复用；P-PORT-PROTOTYPE 和 R-PORT-PROTOTYPE 是组件上的实例，方向由元素类本身表达。APPLICATION-SW-COMPONENT-TYPE 描述组件类型，COMPOSITION-SW-COMPONENT-TYPE 描述系统组合。",
    ),
    Block::Table(
        ["元素", "在元模型中的角色", "命名原则与示例"],
        &[
            ["SENDER-RECEIVER-INTERFACE", "一组数据元素的类型", "表达内容，不带实例；MotorStatusA"],
            ["VARIABLE-DATA-PROTOTYPE", "接口中的数据元素（data element）", "只写字段；Speed、Torque、ErrorCode"],
            ["APPLICATION-SW-COMPONENT-TYPE", "软件组件类型", "用组件角色；MCU1、VCU"],
            ["P-PORT-PROTOTYPE", "提供数据的端口", "用所提供的数据命名；同一组件内唯一"],
            ["R-PORT-PROTOTYPE", "请求数据的端口", "用所请求的数据或对端命名；同一组件内唯一"],
            ["SW-COMPONENT-PROTOTYPE", "组合中的组件实例", "组件名 + 实例编号；Mcu1Instance"],
            ["COMPOSITION-SW-COMPONENT-TYPE", "系统组合", "用系统名；Powertrain"],
            ["ASSEMBLY-SW-CONNECTOR", "P 端口到 R 端口的连接", "用接口或数据命名；Mcu1StatusA"],
        ],
    ),
    Block::Sub("接口类型和端口实例分开"),
    Block::Text(
        "四个电机控制器的状态帧结构相同，所以只定义一份状态接口；四个 MCU 各自提供自己的 P 端口，VCU 为每个电机建一个 R 端口，端口类型复用同一接口。实例名只出现在帧、PDU、端口、组件和组件原型上；I-SIGNAL 只在同一物理量有多个发送方或同包重名时带实例前缀；可复用接口、SYSTEM-SIGNAL 和数据元素不带实例。",
    ),
    Block::Text(
        "如果一个帧里携带四条彼此独立的扭矩指令，这四条指令就是同一接口里的四个数据元素，本例中的名字带电机实例：TorqueCmdMcu1 … TorqueCmdMcu4。这与“四个电机共用一份物理量定义”是两种情况：前者是四个不同的数据元素，后者是一个可复用的类型。",
    ),
    Block::Section("四、通信层到软件架构层的对应关系"),
    Block::Table(
        ["通信层", "软件架构层", "对应方式"],
        &[
            ["I-SIGNAL / SYSTEM-SIGNAL", "VARIABLE-DATA-PROTOTYPE", "物理信号生成数据元素；缩放、偏移和单位由应用数据类型承载"],
            ["COMPU-METHOD + UNIT", "APPLICATION-PRIMITIVE-DATA-TYPE", "物理值的 Slope/Offset 和单位；使用应用数据类型时需要 App→Impl 映射"],
            ["I-SIGNAL-I-PDU 中的位置", "不进入接口", "START-POSITION、字节序和位长描述总线布局"],
            ["CAN-FRAME", "不进入接口", "标识符、DLC 和周期描述总线布局与时序；接口只描述数据"],
            ["发送 / 接收 ECU", "P-PORT / R-PORT + ASSEMBLY-SW-CONNECTOR", "系统层的收发由触发和通信端口表达，软件层的数据流由 P/R 端口和连接表达，两者不是同一层"],
            ["I-SIGNAL-GROUP", "不进入接口", "只说明 PDU 内哪些信号成组；软件侧不单独建接口，也不改变名字"],
        ],
    ),
    Block::Text(
        "命名上的桥梁是同一个字段词干：通信层 EngineSpeed（I-SIGNAL），数据元素 EngineSpeed，接口 EngineStatus，端口 EngineStatus（VCU 侧），data element EngineSpeed。接口和数据元素保持无实例；帧、PDU、端口和组件实例可以带发送方或实例名。",
    ),
    Block::Text(
        "AUTOSAR 数据类型分为应用数据类型和实现数据类型。应用数据类型表达物理值，实现数据类型表达存储表示。接口可以直接使用实现数据类型（例如只有单位或文本表、没有物理缩放时）；如果接口使用 APPLICATION-PRIMITIVE-DATA-TYPE，则要给出配套的 IMPLEMENTATION-DATA-TYPE，并在 DATA-TYPE-MAPPING-SET 中用 DATA-TYPE-MAP 把两者连起来。带 factor/offset 的类型通常用应用数据类型承载物理值，再由映射落到实现类型。",
    ),
    Block::Section("五、示例：一台 VCU 和四台电机控制器"),
    Block::Text(
        "四台电机控制器 MCU1…MCU4 通过一条 500 kbit/s 的 CanPt 与 VCU 通信，周期 10 ms。每个 MCU 发两帧 8 字节状态，VCU 发一帧 8 字节扭矩指令；帧 ID 和字节布局是示例，以实际通信矩阵为准。",
    ),
    Block::Code(
        "ECU-INSTANCE:  VCU, MCU1, MCU2, MCU3, MCU4\nCAN-CLUSTER:  CanPt, 500 kbit/s\n\nMCU1 frames:  Mcu1StatusA  0x181  8 B  10 ms\n              Mcu1StatusB  0x182  8 B  10 ms\nMCU2 frames:  Mcu2StatusA  0x191      Mcu2StatusB  0x192\nMCU3 frames:  Mcu3StatusA  0x1A1      Mcu3StatusB  0x1A2\nMCU4 frames:  Mcu4StatusA  0x1B1      Mcu4StatusB  0x1B2\nVCU frame:    VcuMotorCmd  0x080  8 B  10 ms",
    ),
    Block::Sub("状态帧 A：转速、扭矩、电流、电压"),
    Block::Table(
        ["帧", "字节与信号", "发送 → 接收"],
        &[
            ["Mcu1StatusA", "0–1 Mcu1Speed u16, 1 rpm；2–3 Mcu1Torque s16, 0.1 Nm；4–5 Mcu1Current s16, 0.1 A；6–7 Mcu1Voltage u16, 0.1 V", "MCU1 → VCU"],
            ["Mcu2StatusA", "同布局，MCU1 换成 MCU2", "MCU2 → VCU"],
            ["Mcu3StatusA", "同布局，MCU1 换成 MCU3", "MCU3 → VCU"],
            ["Mcu4StatusA", "同布局，MCU1 换成 MCU4", "MCU4 → VCU"],
        ],
    ),
    Block::Sub("状态帧 B：温度、错误码和帧保护"),
    Block::Table(
        ["帧", "字节与信号", "发送 → 接收"],
        &[
            ["Mcu1StatusB", "0 Mcu1Temperature u8, offset −40, 1 degC；1–2 Mcu1ErrorCode u16；3 Mcu1FaultLevel u8；4 Mcu1Counter u8；5 Mcu1Crc u8；6–7 保留", "MCU1 → VCU"],
            ["Mcu2StatusB", "同布局，MCU1 换成 MCU2", "MCU2 → VCU"],
            ["Mcu3StatusB", "同布局，MCU1 换成 MCU3", "MCU3 → VCU"],
            ["Mcu4StatusB", "同布局，MCU1 换成 MCU4", "MCU4 → VCU"],
        ],
    ),
    Block::Sub("VCU 扭矩指令帧"),
    Block::Table(
        ["帧", "字节与信号", "发送 → 接收"],
        &[
            ["VcuMotorCmd", "0–1 VcuTorqueCmdMCU1 s16, 0.1 Nm；2–3 VcuTorqueCmdMCU2；4–5 VcuTorqueCmdMCU3；6–7 VcuTorqueCmdMCU4", "VCU → MCU1–MCU4"],
        ],
    ),
    Block::Text(
        "四条指令在同一个帧里，所以本例按帧内容建一个 MotorCmd 接口，把它们作为四个数据元素；这是设计选择，不是元模型要求。计算方法和物理量共享：MotorSpeed、MotorTorque、MotorCurrent、MotorVoltage、MotorTemperature；错误码用 MotorErrorCode（TEXTTABLE，例如 0=NoError、1=OverCurrent、2=OverVoltage、3=Overtemp、4=Encoder、15=Internal）。",
    ),
    Block::Sub("软件架构"),
    Block::Code(
        "Component MCU1\n  P-PORT StatusA   : MotorStatusA  (Speed, Torque, Current, Voltage)\n  P-PORT StatusB   : MotorStatusB  (Temperature, ErrorCode, FaultLevel, Counter, Crc)\n  R-PORT MotorCmd  : MotorCmd      (TorqueCmdMcu1..MCU4)\n\nComponent VCU\n  R-PORT Mcu1StatusA : MotorStatusA\n  R-PORT Mcu1StatusB : MotorStatusB\n  ... MCU2, MCU3, MCU4 各一组\n  P-PORT MotorCmd     : MotorCmd\n\nComposition Powertrain\n  prototypes Vcu1, Mcu1Instance, Mcu2Instance, Mcu3Instance, Mcu4Instance\n  Mcu1Instance.StatusA  -> Vcu1.Mcu1StatusA\n  Mcu1Instance.StatusB  -> Vcu1.Mcu1StatusB\n  Vcu1.MotorCmd  -> Mcu1Instance.MotorCmd ...",
    ),
    Block::Text(
        "四个 MCU 的 P 端口复用 MotorStatusA 和 MotorStatusB，VCU 的 R 端口也复用同一类型；实例差异只体现在端口名和组件名上。VCU 的 MotorCmd 连到四个 R 端口；如果模型要求端口 1:1，就为每个电机建一个 P 端口，接口类型仍然是 MotorCmd。",
    ),
    Block::Text(
        "四条指令在同一个接口里，每个 MCU 的 R 端口必须在 NONQUEUED-RECEIVER-COM-SPEC 中用 DATA-ELEMENT-REF 只引用自己的 TorqueCmdMcun；不限定数据元素就会把四条指令全部接收。若不想依赖接收端过滤，就为每个电机定义一个只含 TorqueCmd 的接口，VCU 侧相应地建四个 P 端口。",
    ),
    Block::Sub("包结构"),
    Block::Text(
        "下面是推荐布局，不是元模型规定；AR-PACKAGE 的层级和名字由项目自定，关键是让同名对象落在不同包里，引用才不会有歧义。",
    ),
    Block::Code(
        "/Powertrain\n  /Communication\n    /Clusters/CanPt\n    /Frames/Mcu1StatusA, Mcu1StatusB, ...\n    /Pdus/Mcu1StatusA, Mcu1StatusB, ...\n    /Signals/Mcu1Speed, Mcu1Torque, ...\n    /SystemSignals/MotorSpeed, MotorTorque, ...\n    /CompuMethods/MotorSpeed, MotorTorque, MotorTemperature\n    /Units/rpm, Nm, A, V, degC\n  /DataTypes\n    /ApplicationDataTypes/MotorSpeed, MotorTorque, ...\n    /ImplementationDataTypes/uint16, sint16, uint8, ...\n    /DataTypeMappings/Powertrain\n  /Software\n    /Interfaces/MotorStatusA, MotorStatusB, MotorCmd\n    /Components/MCU1, MCU2, MCU3, MCU4, VCU\n    /Compositions/Powertrain",
    ),
    Block::Section("六、落地检查清单"),
    Block::Bullets(&[
        "SHORT-NAME 合法，并且在同一 AR-PACKAGE 内唯一；唯一性按大小写不敏感检查。中文、空格、百分号、斜杠只出现在显示文本里。",
        "短名只含字母和数字，不用下划线，用 UpperCamel 分隔词干；不要用 If、CM、DC、Pdu 这类元素种类前缀。",
        "元素类已经说明对象是什么；名字表达业务语义，不依赖前缀区分 frame、PDU、signal。",
        "帧和 PDU 按约定带发送方或通道；信号和 SYSTEM-SIGNAL 默认不带实例，只有同一物理量有多个发送方或同包重名时才加。",
        "方向不写进信号名；系统层由 COMMUNICATION-DIRECTION、软件层由 P/R 端口和连接表达。",
        "帧和 PDU 使用同一内容词干；分属 /Frames 和 /Pdus 时可以同名，同包时才加 Pdu 后缀保证唯一。",
        "一个物理字段一条 COMPU-METHOD 和一个类型；定义相同就共用，不要按电机复制。",
        "接口使用 APPLICATION-PRIMITIVE-DATA-TYPE 时要给出 DATA-TYPE-MAP；只用 IMPLEMENTATION-DATA-TYPE 时不需要应用类型映射，带 factor/offset 的物理量通常走应用类型。",
        "一个帧携带四条独立指令时，接口里的四个数据元素必须带实例后缀；不要把它们压成一个字段。这只是本例的设计选择，不是元模型要求。",
    ]),
];

pub fn page() -> AnyElement {
    let content = v_flex()
        .w_full()
        .gap_2()
        .px_4()
        .py_4()
        .children(BLOCKS.iter().map(render_block));
    v_flex()
        .size_full()
        .min_h_0()
        .child(style::page_header("Help", vec![]))
        .child(
            div()
                .flex_1()
                .min_h_0()
                .overflow_y_scrollbar()
                .child(h_flex().w_full().justify_center().child(content)),
        )
        .into_any_element()
}

fn render_block(block: &Block) -> AnyElement {
    match block {
        Block::Section(title) => v_flex()
            .w_full()
            .pt_3()
            .gap_1()
            .child(Label::new(*title).text_lg())
            .child(Separator::horizontal())
            .into_any_element(),
        Block::Sub(title) => Label::new(*title).text_sm().into_any_element(),
        Block::Text(text) => Label::new(*text).text_sm().w_full().into_any_element(),
        Block::Bullets(items) => v_flex()
            .w_full()
            .gap_1()
            .children(items.iter().map(|item| {
                h_flex()
                    .w_full()
                    .items_start()
                    .gap_1()
                    .child(Label::new("•").text_sm())
                    .child(div().flex_1().min_w_0().child(Label::new(*item).text_sm()))
                    .into_any_element()
            }))
            .into_any_element(),
        Block::Table(headers, rows) => {
            let header = h_flex()
                .w_full()
                .items_start()
                .gap_2()
                .child(cell(headers[0], 210.))
                .child(cell(headers[1], 0.))
                .child(cell(headers[2], 150.));
            let mut table = v_flex()
                .w_full()
                .gap_1()
                .child(header)
                .child(Separator::horizontal());
            for row in rows.iter() {
                table = table
                    .child(
                        h_flex()
                            .w_full()
                            .items_start()
                            .gap_2()
                            .child(cell(row[0], 210.))
                            .child(cell(row[1], 0.))
                            .child(cell(row[2], 150.)),
                    )
                    .child(Separator::horizontal());
            }
            table.into_any_element()
        }
        Block::Code(text) => div()
            .w_full()
            .overflow_x_scrollbar()
            .child(
                v_flex().gap_0().pb_2().children(
                    text.lines()
                        .map(|line| Label::new(line).font_family("Consolas").text_xs()),
                ),
            )
            .into_any_element(),
    }
}

fn cell(text: &'static str, width: f32) -> AnyElement {
    let body = div().min_w_0().child(Label::new(text).text_sm());
    if width > 0.0 {
        div()
            .w(px(width))
            .flex_shrink_0()
            .child(body)
            .into_any_element()
    } else {
        div().flex_1().min_w_0().child(body).into_any_element()
    }
}

