//! Tests for reading DBC databases into the communication model.

use crate::dbc_import;
use crate::model::{ByteOrder, PduKind, Severity};

const MATRIX: &str = r#"VERSION ""

NS_ :
    NS_DESC_
    CM_
    BA_DEF_
    BA_
    VAL_
    SIG_GROUP_

BS_:

BU_: EngineControl BodyControl Display

BO_ 256 EngineStatus: 8 EngineControl
 SG_ EngineSpeed : 0|16@1+ (1,0) [0|6500] "rpm" Display
 SG_ EngineRunning : 16|1@0+ (1,0) [0|1] "" Display
 SG_ EngineTemperature : 23|8@0- (0.5,-40) [-40|87.5] "degC" Display,BodyControl
 SG_ Gear : 39|2@0+ (1,0) [0|3] "" Display

BO_ 2147483904 ExtendedStatus: 8 BodyControl
 SG_ Temperature : 7|16@0- (0.1,-40) [-40|100] "degC" EngineControl
 SG_ FloatValue : 0|32@1+ (1,0) [0|0] "" EngineControl

BA_DEF_ BO_ "GenMsgCycleTime" INT 0 65535;
BA_DEF_ BO_ "CycleTime" INT 5 1000;
BA_DEF_ SG_ "GenSigStartValue" FLOAT 0 1000;
BA_DEF_DEF_ "GenMsgCycleTime" 0;
BA_ "GenMsgCycleTime" BO_ 256 100;
BA_ "CycleTime" BO_ 2147483904 20;

CM_ SG_ 256 EngineSpeed "Crank speed.";
CM_ BO_ 256 "Engine status frame.";

VAL_ 256 Gear 0 "Park" 1 "Reverse" 2 "Neutral" 3 "Drive";
VAL_ 256 EngineRunning 0 "Off" 1 "On";

SIG_GROUP_ 256 Powertrain 1 : EngineSpeed EngineRunning;
SIG_VALTYPE_ 2147483904 FloatValue : 1;
"#;

fn read() -> crate::arxml::Import {
    dbc_import::parse_text("TestProtocol.dbc", MATRIX).expect("parse the DBC")
}

#[test]
fn a_dbc_becomes_frames_pdus_and_signals() {
    let import = read();
    let comm = &import.comm;
    assert_eq!(comm.networks.len(), 1);
    assert_eq!(comm.networks[0].name, "TestProtocol");
    assert_eq!(comm.networks[0].medium, "CAN");
    assert_eq!(comm.ecus.len(), 3, "one ECU per BU_ node");
    assert_eq!(comm.frames.len(), 2);
    assert_eq!(comm.pdus.len(), 2);
    assert_eq!(comm.signals.len(), 6);

    let frame = comm
        .frames
        .iter()
        .find(|frame| frame.name == "EngineStatus")
        .expect("the standard message");
    assert_eq!(frame.can_id, 256);
    assert_eq!(frame.length, 8);
    assert_eq!(frame.cycle_ms, Some(100));
    let pdu = comm
        .frame_pdu_id(frame.id)
        .and_then(|id| comm.pdu(id))
        .expect("the PDU of the frame");
    assert_eq!(pdu.name, "EngineStatus");
    assert_eq!(
        comm.pdu_relation_senders(pdu.id)
            .first()
            .and_then(|id| comm.ecu(*id))
            .map(|ecu| ecu.name.as_str()),
        Some("EngineControl")
    );
    let receivers: Vec<&str> = comm
        .pdu_relation_receivers(pdu.id)
        .into_iter()
        .filter_map(|id| comm.ecu(id).map(|ecu| ecu.name.as_str()))
        .collect();
    assert_eq!(receivers, vec!["BodyControl", "Display"]);

    let speed = comm
        .pdu_signal_ids(pdu.id)
        .first()
        .and_then(|id| comm.signal(*id))
        .filter(|signal| signal.name == "EngineSpeed")
        .expect("EngineSpeed is the first signal");
    assert_eq!(speed.length, 16);
    assert_eq!(
        comm.signal_byte_order(speed.id),
        Some(ByteOrder::LeastSignificantFirst)
    );
    assert_eq!(speed.factor, 1.0);
    assert_eq!(speed.unit.as_deref(), Some("rpm"));
    assert_eq!(speed.comment.as_deref(), Some("Crank speed."));
    assert_eq!(
        speed.base_type, None,
        "an integer DBC signal states no storage type"
    );

    let temperature = comm
        .signals
        .iter()
        .find(|signal| signal.name == "EngineTemperature")
        .expect("the scaled signal");
    assert!(temperature.signed);
    assert_eq!(comm.signal_start_bit(temperature.id), Some(23));
    assert_eq!(
        comm.signal_byte_order(temperature.id),
        Some(ByteOrder::MostSignificantFirst)
    );
    assert_eq!(temperature.factor, 0.5);
    assert_eq!(temperature.offset, -40.0);
    assert_eq!(temperature.unit.as_deref(), Some("degC"));

    let gear = comm
        .signals
        .iter()
        .find(|signal| signal.name == "Gear")
        .expect("the text table");
    assert_eq!(
        gear.values,
        vec![
            (0, "Park".to_string()),
            (1, "Reverse".to_string()),
            (2, "Neutral".to_string()),
            (3, "Drive".to_string()),
        ]
    );

    let extended = comm
        .frames
        .iter()
        .find(|frame| frame.name == "ExtendedStatus")
        .expect("the extended message");
    assert_eq!(extended.can_id, 0x100);
    assert_eq!(extended.cycle_ms, Some(20), "CycleTime is the fallback");
    let float = comm
        .signals
        .iter()
        .find(|signal| signal.name == "FloatValue")
        .expect("the float signal");
    assert_eq!(
        float
            .base_type
            .and_then(|id| comm.base_type(id))
            .map(|base| base.name.as_str()),
        Some("float32")
    );

    assert_eq!(comm.groups.len(), 1);
    let group = &comm.groups[0];
    assert_eq!(group.name, "Powertrain");
    let members: Vec<&str> = comm
        .group_members(group.id)
        .into_iter()
        .filter_map(|id| comm.signal(id).map(|signal| signal.name.as_str()))
        .collect();
    assert_eq!(members, vec!["EngineSpeed", "EngineRunning"]);
}

/// DBC receivers are per signal; a Signal is an ISignal here, so the PDU's
/// union is the receiver list and the import says so.
#[test]
fn a_dbc_reports_the_receiver_union() {
    let import = read();
    assert!(
        import
            .diagnostics
            .iter()
            .any(|line| line.code == "RXA-1132" && line.severity == Severity::Info),
        "the receiver union must be stated"
    );
    let comm = &import.comm;
    let pdu = comm
        .pdus
        .iter()
        .find(|pdu| pdu.name == "EngineStatus")
        .expect("EngineStatus");
    let receivers: Vec<&str> = comm
        .pdu_relation_receivers(pdu.id)
        .into_iter()
        .filter_map(|id| comm.ecu(id).map(|ecu| ecu.name.as_str()))
        .collect();
    assert_eq!(receivers, ["BodyControl", "Display"]);
}

/// A CAN FD DBC whose message is longer than 8 bytes marks that frame FD and
/// asks for the data-phase rate that a DBC cannot state.
#[test]
fn a_can_fd_dbc_marks_long_frames_and_asks_for_the_data_rate() {
    let text = r#"VERSION ""
BU_: ECU_A ECU_B
BO_ 100 Big: 12 ECU_A
 SG_ Payload : 0|32@1+ (1,0) [0|0] "" ECU_B
"#;
    let import = dbc_import::parse_text("Big.dbc", text).expect("parse the DBC");
    let network = &import.comm.networks[0];
    assert!(network.can_fd, "a >8-byte message implies CAN FD");
    assert_eq!(network.data_rate, None);
    let frame = &import.comm.frames[0];
    assert_eq!(frame.length, 12);
    assert!(frame.can_fd, "a >8-byte frame must be marked CAN FD");
    assert!(
        import
            .diagnostics
            .iter()
            .any(|line| { line.code == "RXA-1135" && line.suggested_action.as_deref().is_some() })
    );
}

/// A DBC multiplexer becomes a MultiplexedIPdu with one dynamic child PDU per
/// selector code; the selector signal is identified on the parent.
#[test]
fn a_multiplexed_dbc_is_imported_as_dynamic_parts() {
    let text = r#"VERSION ""
BU_: ECU_A ECU_B
BO_ 100 Muxed: 8 ECU_A
 SG_ Selector M : 0|2@1+ (1,0) [0|3] "" ECU_B
 SG_ First m0 : 8|8@1+ (1,0) [0|255] "" ECU_B
 SG_ Second m1 : 8|8@1+ (1,0) [0|255] "" ECU_B
 SG_ Static : 32|8@1+ (1,0) [0|255] "" ECU_B
VAL_ 100 Selector 0 "Speed" 1 "Temperature" ;
"#;
    let import = dbc_import::parse_text("Mux.dbc", text).expect("parse the DBC");
    assert_eq!(import.comm.signals.len(), 4);
    assert!(
        import
            .diagnostics
            .iter()
            .any(|line| line.code == "RXA-1131" && line.severity == Severity::Info),
        "one-level multiplexing imports without a warning"
    );
    let parent = import
        .comm
        .pdus
        .iter()
        .find(|pdu| pdu.name == "Muxed")
        .expect("the multiplexed PDU");
    assert_eq!(parent.kind, PduKind::Multiplexed);
    let selector = parent.selector.as_ref().expect("selector field");
    assert_eq!((selector.start_bit, selector.length), (0, 2));
    assert_eq!(
        selector
            .signal
            .and_then(|id| import.comm.signal(id))
            .map(|signal| signal.name.as_str()),
        Some("Selector")
    );
    let parts: Vec<(Option<u32>, &str)> = import
        .comm
        .multiplexed_parts(parent.id)
        .into_iter()
        .filter_map(|part| {
            import
                .comm
                .pdu(part.part)
                .map(|pdu| (part.selector_code, pdu.name.as_str()))
        })
        .collect();
    assert_eq!(
        parts,
        [
            (Some(0), "Muxed_m0"),
            (Some(1), "Muxed_m1"),
            (None, "Muxed_static")
        ],
        "one dynamic child PDU per selector code, plus the static part"
    );
    assert_eq!(
        import.comm.frame_pdu_id(import.comm.frames[0].id),
        Some(parent.id)
    );
    for (code, child_name, expected) in [
        (0u32, "Muxed_m0", vec!["First", "Selector"]),
        (1, "Muxed_m1", vec!["Second"]),
    ] {
        let part = import
            .comm
            .multiplexed_parts(parent.id)
            .into_iter()
            .find(|part| part.selector_code == Some(code))
            .expect("the dynamic part");
        let child = import.comm.pdu(part.part).expect("the child PDU");
        assert_eq!(child.name, child_name);
        let mut signals: Vec<&str> = import
            .comm
            .pdu_direct_signal_ids(child.id)
            .into_iter()
            .filter_map(|id| import.comm.signal(id))
            .map(|signal| signal.name.as_str())
            .collect();
        signals.sort_unstable();
        assert_eq!(signals, expected, "dynamic part m{code} carries");
    }
    // The selector is one signal even though AUTOSAR repeats it in each layout.
    let selector_id = selector.signal.expect("selector signal");
    assert_eq!(
        import
            .comm
            .isignal_pdu_mappings
            .iter()
            .filter(|mapping| mapping.isignal == selector_id)
            .count(),
        1
    );

    let mut project = crate::model::Project {
        comm: import.comm,
        ..Default::default()
    };
    crate::model::apply_generation(&mut project);
    let selector_signal = project
        .comm
        .signals
        .iter()
        .find(|signal| signal.name == "Selector")
        .expect("the selector signal");
    let selector_element = project
        .model
        .elements
        .iter()
        .find(|element| element.source_signal == Some(selector_signal.id))
        .expect("the selector data element");
    let selector_type = selector_element
        .data_type
        .and_then(|id| project.model.data_type(id))
        .expect("the selector data type");
    assert_eq!(
        selector_type.values.len(),
        2,
        "the selector value labels become an enum-like text table"
    );
    let (text, report) = crate::matrix_write::arxml(&project);
    assert!(!report.blocked(), "{}", report.headline());
    assert!(text.contains("<MULTIPLEXED-I-PDU>"), "{text}");
    assert!(
        text.contains("<SELECTOR-FIELD-CODE>0</SELECTOR-FIELD-CODE>"),
        "{text}"
    );
    assert!(
        text.contains("<SELECTOR-FIELD-CODE>1</SELECTOR-FIELD-CODE>"),
        "{text}"
    );
    let back = crate::arxml::parse_all(&[("written.arxml".to_string(), text)])
        .expect("read the written multiplexed matrix");
    let parent = back
        .comm
        .pdus
        .iter()
        .find(|pdu| pdu.name == "Muxed")
        .expect("the written multiplexed PDU");
    assert_eq!(parent.kind, PduKind::Multiplexed);
    assert_eq!(back.comm.multiplexed_parts(parent.id).len(), 3);
    let static_part = back
        .comm
        .multiplexed_parts(parent.id)
        .into_iter()
        .find(|part| part.selector_code.is_none())
        .and_then(|part| back.comm.pdu(part.part))
        .expect("the written static part");
    assert_eq!(static_part.name, "MuxedStatic");
    assert_eq!(back.comm.pdu_direct_signal_ids(static_part.id).len(), 1);
    assert_eq!(
        parent
            .selector
            .as_ref()
            .and_then(|selector| selector.signal)
            .and_then(|id| back.comm.signal(id))
            .map(|signal| signal.name.as_str()),
        Some("Selector")
    );
}

/// A signal wider than this tool can write is named and skipped, not silently
/// widened or dropped.
#[test]
fn an_unwritable_signal_width_is_reported() {
    let text = r#"VERSION ""
BU_: ECU_A
BO_ 100 Bad: 8 ECU_A
 SG_ TooWide : 0|65@1+ (1,0) [0|0] "" ECU_A
 SG_ Fine : 0|8@1+ (1,0) [0|255] "" ECU_A
"#;
    let import = dbc_import::parse_text("Bad.dbc", text).expect("parse the DBC");
    assert_eq!(import.comm.signals.len(), 1);
    let line = import
        .diagnostics
        .iter()
        .find(|line| line.code == "RXA-1130")
        .expect("the skipped signal");
    assert_eq!(line.severity, Severity::Error);
    assert!(line.suggested_action.is_some());
}

/// A project read from a DBC reopens from the same `.dbc` source, not from an
/// ARXML fallback.
#[test]
fn a_dbc_project_reopens_from_its_source_file() {
    let dir = std::env::temp_dir().join(format!("roxy-arxml-dbc-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let matrix = dir.join("TestProtocol.dbc");
    std::fs::write(&matrix, MATRIX).expect("write the DBC");
    let import = crate::import::parse_files(&[matrix.clone()]).expect("read the DBC");
    let mut project = crate::model::Project::default();
    project.name = "TestProtocol".into();
    project.source_file = Some("TestProtocol.dbc".into());
    project.source_paths = vec![matrix.clone()];
    project.source_stamps = import.stamps.clone();
    project.provenance = import.provenance.clone();
    project.mock = false;
    project.comm = import.comm;
    project.diagnostics = import.diagnostics;
    project.stage = crate::model::Stage::Imported;

    let file = dir.join("protocol.roxyproj");
    crate::project::save(&file, &project).expect("save the project");
    let loaded = crate::project::load(&file).expect("load it back");
    assert!(!loaded.mock);
    assert_eq!(loaded.comm.frames.len(), 2);
    assert_eq!(loaded.comm.signals.len(), 6);
    assert!(
        loaded
            .provenance
            .values()
            .any(|(_, path)| path.contains("SG_ EngineSpeed in EngineStatus")),
        "the DBC source line must survive the reopen"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// The DBC model must be usable by both outputs: an interface ARXML for MATLAB
/// and a new matrix ARXML that reads back with the same signal meaning.
#[test]
fn a_dbc_feeds_both_exports() {
    let import = read();
    let mut project = crate::model::Project::default();
    project.name = "TestProtocol".into();
    project.comm = import.comm;
    crate::model::apply_generation(&mut project);
    let plan = crate::model::plan_export(&project);
    let (text, report) = crate::export::arxml(&project, &plan);
    assert!(!text.is_empty(), "{}", report.headline());
    assert_eq!(crate::export::check_references(&text), Vec::<String>::new());

    let (matrix, report) = crate::matrix_write::arxml(&project);
    assert!(!matrix.is_empty(), "{}", report.headline());
    assert!(!report.blocked(), "{}", report.headline());
    let back = crate::arxml::parse_all(&[("from_dbc.arxml".into(), matrix)])
        .expect("read the matrix back");
    assert_eq!(back.comm.frames.len(), 2);
    assert_eq!(back.comm.signals.len(), 6);
    assert_eq!(back.comm.networks[0].name, "TestProtocol");
    assert_eq!(back.comm.groups.len(), 1);
    let temperature = back
        .comm
        .signals
        .iter()
        .find(|signal| signal.name == "EngineTemperature")
        .expect("the scaled signal");
    assert_eq!(back.comm.signal_start_bit(temperature.id), Some(23));
    assert_eq!(temperature.factor, 0.5);
    assert_eq!(temperature.offset, -40.0);
    let gear = back
        .comm
        .signals
        .iter()
        .find(|signal| signal.name == "Gear")
        .expect("the text table");
    assert_eq!(gear.values.len(), 4, "VAL_ must survive the matrix write");
    let frame = frame_named(&back, "EngineStatus");
    assert_eq!(frame.cycle_ms, Some(100));
    let float = back
        .comm
        .signals
        .iter()
        .find(|signal| signal.name == "FloatValue")
        .expect("the float signal");
    assert_eq!(
        float
            .base_type
            .and_then(|id| back.comm.base_type(id))
            .map(|base| base.name.as_str()),
        Some("float32")
    );
}

fn frame_named<'a>(import: &'a crate::arxml::Import, name: &str) -> &'a crate::model::Frame {
    import
        .comm
        .frames
        .iter()
        .find(|frame| frame.name == name)
        .expect("the frame")
}

/// Chinese DBC tools write ANSI/GBK. A non-UTF-8 file must still import, and
/// the reader must say which encoding it used.
#[test]
fn a_gbk_dbc_is_read_with_its_comments() {
    let source = "VERSION \"\"\nBU_: A B\nBO_ 100 Msg: 8 A\n SG_ Speed : 0|8@1+ (1,0) [0|255] \"\" B\nCM_ SG_ 100 Speed \"中文注释\";\n";
    let (bytes, _, _) = encoding_rs::GBK.encode(source);
    let dir = std::env::temp_dir().join(format!("roxy-arxml-gbk-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let path = dir.join("gbk.dbc");
    std::fs::write(&path, bytes).expect("write the GBK file");
    let import = crate::import::parse_files(&[path]).expect("read the GBK DBC");
    assert_eq!(import.comm.signals.len(), 1);
    assert_eq!(import.comm.signals[0].comment.as_deref(), Some("中文注释"));
    assert!(
        import
            .diagnostics
            .iter()
            .any(|line| line.code == "RXA-1139" && line.message.contains("GBK")),
        "the encoding fallback must be stated"
    );
    let _ = std::fs::remove_dir_all(&dir);
}



/// GenSigStartValue is the DBC raw initial value, so it maps directly to
/// I-SIGNAL/INIT-VALUE instead of being reported as an unsupported attribute.
#[test]
fn a_dbc_initial_value_becomes_the_i_signal_init_value() {
    let source = "VERSION \"\"\nBU_: A B\nBO_ 100 Msg: 8 A\n SG_ Speed : 0|8@1+ (1,0) [0|255] \"\" B\nBA_DEF_ SG_ \"GenSigStartValue\" INT 0 255;\nBA_ \"GenSigStartValue\" SG_ 100 Speed 7;\n";
    let import = crate::dbc_import::parse_text("init.dbc", source).expect("read the DBC");
    assert_eq!(import.comm.signals.len(), 1);
    assert_eq!(import.comm.signals[0].init_value, Some(7.0));
    assert!(
        !import
            .diagnostics
            .iter()
            .any(|line| line.code == "RXA-1138" && line.message.contains("initial")),
        "an imported initial value must not be reported as dropped"
    );
}
