//! Test-time semantic checks through `autosar-data-abstraction`.
//!
//! The XSD tests in `schema_tests` prove that the documents are structurally
//! valid. These tests load the same sample and generated files strictly with
//! `autosar-data`, then use the typed abstraction API to prove that the
//! elements mean what the domain model says: CAN/FlexRay clusters and timing,
//! frames and PDU mappings, signal layouts, data types, units, encodings,
//! interfaces, services and ECUs.
//!
//! Two abstraction limits are asserted explicitly instead of papered over:
//! `Frame` does not model `ETHERNET-FRAME`, and `ISignalGroup` is the raw
//! per-PDU element while the domain model folds those copies into logical
//! groups.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use autosar_data::{AutosarModel, Element, ElementName};
use autosar_data_abstraction::{
    ArPackage, AutosarModelAbstraction, ByteOrder, EcuInstance, IdentifiableAbstractionElement,
    communication::{
        AbstractFrame, AbstractFrameTriggering, AbstractPdu, AbstractPhysicalChannel,
        CanAddressingMode, CanCluster, CanFrame, CanFrameTriggering, Cluster,
        ContainerIPduHeaderType, CycleRepetition, FlexrayCommunicationCycle, Frame, ISignal,
        ISignalIPdu, Pdu, RxAcceptContainedIPdu, SignalPdu,
    },
    datatype::{
        AbstractImplementationDataType, ApplicationArrayDataType, ApplicationArraySize,
        ApplicationDataType, ApplicationPrimitiveCategory, ApplicationPrimitiveDataType,
        ApplicationRecordDataType, AutosarDataType, BaseTypeEncoding, CompuMethod,
        CompuMethodCategory, CompuMethodContent, DataConstrType, ImplementationDataCategory,
        ImplementationDataType, SwBaseType, Unit,
    },
    software_component::{ArgumentDirection, ClientServerInterface, SenderReceiverInterface},
};
use roxmltree::Document;

use crate::model::SchemaVersion;

fn sample_path(name: &str) -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("samples")
        .join(name)
}

fn read_sample(name: &str) -> String {
    let path = sample_path(name);
    std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

/// Load an ARXML document in strict mode and check all model-wide invariants.
fn load_strict(name: &str, text: &str) -> AutosarModelAbstraction {
    let model = AutosarModel::new();
    let (file, warnings) = model
        .load_buffer(text.as_bytes(), name, true)
        .unwrap_or_else(|error| panic!("{name}: strict load failed: {error}"));
    assert!(
        warnings.is_empty(),
        "{name}: strict load produced warnings: {warnings:?}"
    );
    let broken = model.check_references();
    assert!(
        broken.is_empty(),
        "{name}: {} broken reference(s): {:?}",
        broken.len(),
        broken
            .iter()
            .filter_map(|weak| weak.upgrade())
            .map(|element| {
                let dest = element
                    .attribute_value(autosar_data::AttributeName::Dest)
                    .map(|value| value.to_string());
                let target = element
                    .get_reference_target()
                    .ok()
                    .map(|target| (target.element_name(), target.path().ok(), target.xml_path()));
                (element.element_name(), element.xml_path(), dest, target)
            })
            .collect::<Vec<_>>()
    );
    let (incompatibilities, _mask) = file.check_version_compatibility(file.version());
    assert!(
        incompatibilities.is_empty(),
        "{name}: data is incompatible with its declared version {:?}: {incompatibilities:?}",
        file.version()
    );
    AutosarModelAbstraction::new(model)
}

fn element(model: &AutosarModelAbstraction, path: &str) -> Element {
    model
        .get_element_by_path(path)
        .unwrap_or_else(|| panic!("missing element {path}"))
}

fn typed<T>(model: &AutosarModelAbstraction, path: &str) -> T
where
    T: TryFrom<Element>,
    T::Error: std::fmt::Debug,
{
    element(model, path)
        .try_into()
        .unwrap_or_else(|error| panic!("{path}: unexpected element type: {error:?}"))
}

fn package_elements(model: &AutosarModelAbstraction, path: &str) -> Vec<Element> {
    let package: ArPackage = typed(model, path);
    package.elements().collect()
}

fn raw_tag_count(text: &str, tag: &str) -> usize {
    let document = Document::parse(text).expect("ARXML is well-formed XML");
    document
        .descendants()
        .filter(|node| node.is_element() && node.tag_name().name() == tag)
        .count()
}

fn abstraction_order(order: crate::model::ByteOrder) -> ByteOrder {
    match order {
        crate::model::ByteOrder::MostSignificantFirst => ByteOrder::MostSignificantByteFirst,
        crate::model::ByteOrder::LeastSignificantFirst => ByteOrder::MostSignificantByteLast,
    }
}

fn generated_project(schema: SchemaVersion) -> crate::model::Project {
    let mut project = crate::mock::sample(None);
    project.schema = schema;
    crate::model::apply_generation(&mut project);
    project
}

const SCHEMAS: [SchemaVersion; 3] = [
    SchemaVersion::R21_11,
    SchemaVersion::R23_11,
    SchemaVersion::R4_3_1,
];

#[test]
fn domain_arxml_strictly_loads_with_typed_semantics() {
    for schema in SCHEMAS {
        let project = crate::domain_export::sample_domain_project(schema);
        let (text, report) = crate::domain_export::arxml(&project);
        assert!(!text.is_empty(), "{}", report.headline());
        let model = load_strict("domains.arxml", &text);
        let types = package_elements(&model, "/DataDictionary/Types");
        assert_eq!(types.len(), 12, "{schema:?}");
        let record: ApplicationRecordDataType = typed(&model, "/DataDictionary/Types/SpeedRecord");
        assert_eq!(record.name().as_deref(), Some("SpeedRecord"), "{schema:?}");
        let array: ApplicationArrayDataType = typed(&model, "/DataDictionary/Types/ByteArray4");
        assert_eq!(array.name().as_deref(), Some("ByteArray4"), "{schema:?}");
        let interfaces = package_elements(&model, "/DataDictionary/Interfaces");
        assert_eq!(interfaces.len(), 3, "{schema:?}");
        let _: SenderReceiverInterface = typed(&model, "/DataDictionary/Interfaces/SpeedInterface");
        let _: ClientServerInterface = typed(&model, "/DataDictionary/Interfaces/SpeedService");
        assert!(
            model
                .get_element_by_path("/SoftwareComponents/Controller")
                .is_some()
        );
    }
}

#[test]
fn domain_arxml_roundtrip_preserves_record_field_types_and_access_order() {
    for schema in SCHEMAS {
        let project = crate::domain_export::sample_domain_project(schema);
        let (text, report) = crate::domain_export::arxml(&project);
        assert!(!text.is_empty(), "{}", report.headline());
        let imported = crate::arxml::parse_all(&[("domains.arxml".into(), text)]).expect("parse");
        let record = imported
            .domains
            .dictionary
            .data_types
            .iter()
            .find(|item| item.name == "SpeedRecord")
            .expect("record");
        let fields: Vec<(String, String)> = record
            .fields
            .iter()
            .map(|field| {
                (
                    field.name.clone(),
                    imported.domains.dictionary.type_ref_label(&field.ty),
                )
            })
            .collect();
        assert!(
            fields
                .iter()
                .any(|(name, ty)| name == "Speed" && ty == "Speed")
                && fields
                    .iter()
                    .any(|(name, ty)| name == "Bytes" && ty == "ByteArray4"),
            "{schema:?}: {fields:?}"
        );
        let mut parsed_project = crate::model::Project::default();
        parsed_project.schema = schema;
        parsed_project.comm = imported.comm;
        parsed_project.domains = imported.domains;
        let (reexport, report) = crate::domain_export::arxml(&parsed_project);
        assert!(
            !reexport.is_empty(),
            "{}: {}",
            schema.label(),
            report.headline()
        );
        load_strict(&format!("domains-roundtrip-{schema:?}.arxml"), &reexport);
        let send = reexport.find("DATA-SEND-POINTS").expect("send access");
        let receive = reexport
            .find("DATA-RECEIVE-POINT-BY-VALUES")
            .expect("receive access");
        assert!(receive < send, "receive access must precede send access");
    }
}

#[test]
fn abstraction_strictly_loads_samples_and_generated_arxml() {
    for name in [
        "flexray-demo.arxml",
        "comfort-matrix.arxml",
        "powertrain-matrix.arxml",
        "structured-interface.arxml",
        "dictionary-swc.arxml",
    ] {
        let text = read_sample(name);
        let model = load_strict(name, &text);
        assert_eq!(model.files().count(), 1, "{name}");
    }

    for schema in SCHEMAS {
        let project = generated_project(schema);
        let plan = crate::model::plan_export(&project);
        let (interface, report) = crate::export::arxml(&project, &plan);
        assert!(!report.blocked(), "{schema:?}: {}", report.headline());
        load_strict(&format!("interface-{schema:?}.arxml"), &interface);

        let (matrix, report) = crate::matrix_write::arxml(&project);
        assert!(!report.blocked(), "{schema:?}: {}", report.headline());
        load_strict(&format!("matrix-{schema:?}.arxml"), &matrix);
    }
}

#[test]
fn generated_system_description_strictly_loads() {
    for schema in SCHEMAS {
        let project = crate::domain_export::sample_system_project(schema);
        let (text, report) = crate::system_export::arxml(&project);
        assert!(!report.blocked(), "{schema:?}: {}", report.headline());
        load_strict(&format!("system-{schema:?}.arxml"), &text);
        for ecu in project.comm.ecus.iter().take(2) {
            let (extract, report) = crate::system_export::ecu_extract(&project, ecu.id);
            assert!(
                !report.blocked(),
                "{schema:?} ECU {}: {}",
                ecu.name,
                report.headline()
            );
            load_strict(&format!("system-{}-{schema:?}.arxml", ecu.name), &extract);
        }
    }
}

#[test]
fn abstraction_strictly_loads_generated_flexray_matrix_arxml() {
    let text = read_sample("flexray-demo.arxml");
    let imported = crate::arxml::parse_all(&[("flexray-demo.arxml".to_string(), text)])
        .expect("parse the FlexRay sample");
    // The FlexRay sample uses the AUTOSAR 4.3.1 profile that was verified
    // against CANoe 12; that is the schema where the complete FlexRay writer
    // (per-channel connectors and signal/PDU ports) is defined.
    let schema = SchemaVersion::R4_3_1;
    let project = crate::model::Project {
        comm: imported.comm.clone(),
        schema,
        ..Default::default()
    };
    let (matrix, report) = crate::matrix_write::arxml(&project);
    assert!(!report.blocked(), "{schema:?}: {}", report.headline());
    load_strict(&format!("flexray-matrix-{schema:?}.arxml"), &matrix);
}

#[test]
fn abstraction_reads_flexray_demo_semantics() {
    let text = read_sample("flexray-demo.arxml");
    let model = load_strict("flexray-demo.arxml", &text);
    let system = model
        .find_system()
        .expect("the FlexRay sample has a system");

    let clusters: Vec<Cluster> = system.clusters().collect();
    assert_eq!(clusters.len(), 1);
    match &clusters[0] {
        Cluster::FlexRay(cluster) => {
            assert_eq!(cluster.name().as_deref(), Some("FlexBus"));
            let settings = cluster.settings();
            assert_eq!(settings.baudrate, 10_000_000);
            assert!((settings.cycle - 0.005).abs() < 1e-12);
            let channels = cluster.physical_channels();
            let channel_a = channels.channel_a.as_ref().expect("channel A");
            let channel_b = channels.channel_b.as_ref().expect("channel B");
            assert_eq!(channel_a.name().as_deref(), Some("FlexBusChannelA"));
            assert_eq!(channel_b.name().as_deref(), Some("FlexBusChannelB"));

            let expected_timing = FlexrayCommunicationCycle::Repetition {
                base_cycle: 0,
                cycle_repetition: CycleRepetition::C2,
            };
            for channel in [channel_a, channel_b] {
                let triggerings = channel.frame_triggerings().collect::<Vec<_>>();
                assert_eq!(triggerings.len(), 1);
                let triggering = &triggerings[0];
                assert_eq!(triggering.slot(), Some(10));
                assert_eq!(triggering.timing(), Some(expected_timing));
                let frame = triggering.frame().expect("triggering has a frame");
                assert_eq!(frame.name().as_deref(), Some("FlexFrame"));
                assert_eq!(frame.length(), Some(64));
                assert_eq!(triggering.pdu_triggerings().count(), 1);
                assert_eq!(triggering.frame_ports().count(), 2);
            }
        }
        other => panic!("FlexBus must be a FlexRay cluster, got {other:?}"),
    }

    let frames: Vec<Frame> = system.frames().collect();
    assert_eq!(frames.len(), 1);
    match &frames[0] {
        Frame::Flexray(frame) => {
            assert_eq!(frame.name().as_deref(), Some("FlexFrame"));
            assert_eq!(frame.length(), Some(64));
            let mappings: Vec<_> = frame.mapped_pdus().collect();
            assert_eq!(mappings.len(), 1);
            assert_eq!(mappings[0].start_position(), Some(0));
            assert_eq!(
                mappings[0].byte_order(),
                Some(ByteOrder::MostSignificantByteLast)
            );
            let pdu = mappings[0].pdu().expect("frame maps a PDU");
            assert_eq!(pdu.name().as_deref(), Some("FlexPdu"));
            assert_eq!(pdu.length(), Some(16));
        }
        other => panic!("FlexFrame must be a FlexRay frame, got {other:?}"),
    }

    let pdus: Vec<Pdu> = system.pdus().collect();
    assert_eq!(pdus.len(), 1);
    match &pdus[0] {
        Pdu::ISignalIPdu(pdu) => {
            assert_eq!(pdu.name().as_deref(), Some("FlexPdu"));
            assert_eq!(pdu.length(), Some(16));
            let signals: Vec<_> = pdu.mapped_signals().collect();
            assert_eq!(signals.len(), 1);
            let mapping = &signals[0];
            assert_eq!(mapping.start_position(), Some(0));
            assert_eq!(
                mapping.byte_order(),
                Some(ByteOrder::MostSignificantByteFirst)
            );
            let signal = mapping.signal().expect("signal mapping");
            assert_eq!(signal.name().as_deref(), Some("FlexSignal"));
            assert_eq!(signal.length(), Some(16));
            assert_eq!(
                signal.datatype().and_then(|base| base.name()).as_deref(),
                Some("uint16")
            );
        }
        other => panic!("FlexPdu must be an ISignalIPdu, got {other:?}"),
    }

    let signals: Vec<ISignal> = system.isignals().collect();
    assert_eq!(signals.len(), 1);
    assert_eq!(signals[0].name().as_deref(), Some("FlexSignal"));
    assert_eq!(signals[0].mappings().len(), 1);
    assert_eq!(
        signals[0]
            .system_signal()
            .and_then(|signal| signal.name())
            .as_deref(),
        Some("FlexSignal")
    );
    assert_eq!(system.isignal_groups().count(), 0);

    let ecus: BTreeSet<String> = system
        .ecu_instances()
        .filter_map(|ecu| ecu.name())
        .collect();
    assert_eq!(
        ecus,
        BTreeSet::from(["FlexReceiver".to_string(), "FlexSender".to_string()])
    );
}

#[test]
fn abstraction_reads_synthetic_matrix_samples_semantics() {
    // Comfort: CAN cluster, frames, PDUs, signals, units, encodings and ECUs.
    let comfort_text = read_sample("comfort-matrix.arxml");
    let comfort = load_strict("comfort-matrix.arxml", &comfort_text);
    let cluster: CanCluster = typed(&comfort, "/Cluster/ComfortBus/ComfortBus");
    assert_eq!(cluster.name().as_deref(), Some("ComfortBus"));
    assert_eq!(cluster.baudrate(), Some(500_000));
    let channel = cluster.physical_channel().expect("ComfortBus channel");
    assert_eq!(channel.name().as_deref(), Some("ComfortBusChannel"));
    assert_eq!(channel.frame_triggerings().count(), 3);

    let frame: CanFrame = typed(&comfort, "/Frames/ComfortFrame");
    assert_eq!(frame.length(), Some(8));
    let frame_mapping = frame.mapped_pdus().next().expect("ComfortFrame mapping");
    assert_eq!(frame_mapping.start_position(), Some(0));
    assert_eq!(
        frame_mapping.pdu().and_then(|pdu| pdu.name()).as_deref(),
        Some("ComfortPdu")
    );

    let pdu: ISignalIPdu = typed(&comfort, "/PDU/ComfortPdu");
    assert_eq!(pdu.length(), Some(8));
    let mappings: Vec<_> = pdu.mapped_signals().collect();
    assert_eq!(mappings.len(), 3);
    let expected = [("CarSpeed", 0), ("EngineSpeed", 16), ("Voltage", 32)];
    for (name, start) in expected {
        let mapping = mappings
            .iter()
            .find(|mapping| {
                mapping.signal().and_then(|signal| signal.name()).as_deref() == Some(name)
            })
            .unwrap_or_else(|| panic!("ComfortPdu must map {name}"));
        assert_eq!(mapping.start_position(), Some(start));
        assert_eq!(
            mapping.byte_order(),
            Some(ByteOrder::MostSignificantByteLast)
        );
    }

    let speed: ISignal = typed(&comfort, "/Signals/EngineSpeed");
    assert_eq!(speed.length(), Some(16));
    assert_eq!(
        speed.datatype().and_then(|base| base.name()).as_deref(),
        Some("uint16")
    );
    assert_eq!(speed.mappings().len(), 1);

    // Odometer intentionally names no base type; the abstraction preserves that gap.
    let odometer: ISignal = typed(&comfort, "/Signals/Odometer");
    assert_eq!(odometer.length(), Some(32));
    assert_eq!(odometer.datatype(), None);

    let mph: Unit = typed(&comfort, "/DT/U_mph");
    assert_eq!(mph.display_name().as_deref(), Some("mph"));
    let cm: CompuMethod = typed(&comfort, "/DT/CM_CarSpeed");
    assert_eq!(
        cm.unit().and_then(|unit| unit.display_name()).as_deref(),
        Some("mph")
    );
    let ecu: EcuInstance = typed(&comfort, "/ECU/BodyECU");
    assert_eq!(ecu.name().as_deref(), Some("BodyECU"));
    assert_eq!(package_elements(&comfort, "/ECU").len(), 3);

    // Powertrain: a second, independent CAN sample with the same shape.
    let powertrain_text = read_sample("powertrain-matrix.arxml");
    let powertrain = load_strict("powertrain-matrix.arxml", &powertrain_text);
    let cluster: CanCluster = typed(&powertrain, "/Cluster/PowertrainBus/PowertrainBus");
    assert_eq!(cluster.name().as_deref(), Some("PowertrainBus"));
    assert_eq!(cluster.baudrate(), Some(500_000));
    let frame: CanFrame = typed(&powertrain, "/PowertrainFrames/PowertrainFrame");
    assert_eq!(frame.length(), Some(8));
    let pdu: ISignalIPdu = typed(&powertrain, "/PowertrainPdu/PowertrainPdu");
    assert_eq!(pdu.length(), Some(4));
    let signals: Vec<_> = pdu.mapped_signals().collect();
    assert_eq!(signals.len(), 2);
    assert_eq!(signals[0].start_position(), Some(0));
    assert_eq!(signals[1].start_position(), Some(16));
    assert_eq!(
        signals[0]
            .signal()
            .and_then(|signal| signal.datatype())
            .and_then(|base| base.name())
            .as_deref(),
        Some("uint16")
    );
    assert_eq!(
        signals[1]
            .signal()
            .and_then(|signal| signal.datatype())
            .and_then(|base| base.name())
            .as_deref(),
        Some("uint8")
    );
    let nm: Unit = typed(&powertrain, "/PowertrainDT/U_Nm");
    assert_eq!(nm.display_name().as_deref(), Some("Nm"));
    assert_eq!(
        typed::<EcuInstance>(&powertrain, "/ECU/EngineECU")
            .name()
            .as_deref(),
        Some("EngineECU")
    );
    assert_eq!(package_elements(&powertrain, "/ECU").len(), 2);
}

#[test]
fn abstraction_reads_structured_interface_sample_semantics() {
    let text = read_sample("structured-interface.arxml");
    let model = load_strict("structured-interface.arxml", &text);

    let array_interface: SenderReceiverInterface = typed(&model, "/Interfaces/ArrayInterface");
    assert_eq!(array_interface.name().as_deref(), Some("ArrayInterface"));
    let elements: Vec<_> = array_interface.data_elements().collect();
    assert_eq!(elements.len(), 1);
    assert_eq!(elements[0].name().as_deref(), Some("ArraySignal"));
    match elements[0].data_type().expect("ArraySignal data type") {
        AutosarDataType::ApplicationArrayDataType(array) => {
            assert_eq!(array.name().as_deref(), Some("ByteArray4"));
            assert_eq!(array.size(), Some(ApplicationArraySize::Fixed(4)));
            match array.array_element().expect("array element").data_type() {
                Some(ApplicationDataType::Primitive(primitive)) => {
                    assert_eq!(primitive.name().as_deref(), Some("Byte"));
                }
                other => panic!("ByteArray4 element must be primitive, got {other:?}"),
            }
        }
        other => panic!("ArraySignal must use an application array, got {other:?}"),
    }

    let record_interface: SenderReceiverInterface = typed(&model, "/Interfaces/RecordInterface");
    assert_eq!(record_interface.name().as_deref(), Some("RecordInterface"));
    let elements: Vec<_> = record_interface.data_elements().collect();
    assert_eq!(elements.len(), 1);
    assert_eq!(elements[0].name().as_deref(), Some("RecordSignal"));
    match elements[0].data_type().expect("RecordSignal data type") {
        AutosarDataType::ApplicationRecordDataType(record) => {
            assert_eq!(record.name().as_deref(), Some("SpeedRecord"));
            let fields: Vec<_> = record
                .record_elements()
                .map(|field| {
                    let name = field.name().expect("record field name");
                    let ty = match field.data_type() {
                        Some(ApplicationDataType::Primitive(primitive)) => {
                            primitive.name().unwrap_or_default()
                        }
                        Some(other) => panic!("unexpected record field type {other:?}"),
                        None => panic!("record field {name} has no type"),
                    };
                    (name, ty)
                })
                .collect();
            assert_eq!(
                fields,
                vec![
                    ("Speed".to_string(), "Speed".to_string()),
                    ("Counter".to_string(), "Counter".to_string()),
                ]
            );
        }
        other => panic!("RecordSignal must use an application record, got {other:?}"),
    }

    let byte: ApplicationPrimitiveDataType = typed(&model, "/StructuredTypes/Byte");
    assert_eq!(byte.name().as_deref(), Some("Byte"));
    assert_eq!(byte.category(), Some(ApplicationPrimitiveCategory::Value));

    let byte_array: ApplicationArrayDataType = typed(&model, "/StructuredTypes/ByteArray4");
    assert_eq!(byte_array.size(), Some(ApplicationArraySize::Fixed(4)));

    let speed_record: ApplicationRecordDataType = typed(&model, "/StructuredTypes/SpeedRecord");
    assert_eq!(speed_record.record_elements().count(), 2);

    let byte_idt: ImplementationDataType = typed(&model, "/StructuredTypes/ByteIdt");
    assert_eq!(byte_idt.category(), Some(ImplementationDataCategory::Value));
    assert_eq!(
        byte_idt.base_type().and_then(|base| base.name()).as_deref(),
        Some("uint8")
    );

    let array_idt: ImplementationDataType = typed(&model, "/StructuredTypes/ByteArray4Idt");
    assert_eq!(
        array_idt.category(),
        Some(ImplementationDataCategory::Array)
    );
    assert_eq!(array_idt.array_size(), Some(4));

    let record_idt: ImplementationDataType = typed(&model, "/StructuredTypes/SpeedRecordIdt");
    assert_eq!(
        record_idt.category(),
        Some(ImplementationDataCategory::Structure)
    );
    let fields: Vec<_> = record_idt
        .sub_elements()
        .map(|field| {
            (
                field.name().expect("field name"),
                field.category(),
                field
                    .base_type()
                    .or_else(|| field.referenced_type().and_then(|ty| ty.base_type()))
                    .and_then(|base| base.name()),
            )
        })
        .collect();
    assert_eq!(fields.len(), 2);
    assert_eq!(fields[0].0, "Speed");
    assert_eq!(fields[1].0, "Counter");
    assert_eq!(fields[0].1, Some(ImplementationDataCategory::TypeReference));
    assert_eq!(fields[0].2.as_deref(), Some("uint16"));
    assert_eq!(fields[1].2.as_deref(), Some("uint8"));
}

#[test]
fn abstraction_matches_generated_interface_semantics() {
    for schema in SCHEMAS {
        let project = generated_project(schema);
        let plan = crate::model::plan_export(&project);
        let (text, report) = crate::export::arxml(&project, &plan);
        assert!(!report.blocked(), "{schema:?}: {}", report.headline());

        let name = format!("interface-{schema:?}.arxml");
        let model = load_strict(&name, &text);
        let package_path = project.rules.package.trim_end_matches('/');

        let mut typed_interfaces: BTreeMap<String, SenderReceiverInterface> = BTreeMap::new();
        let mut typed_services: BTreeMap<String, ClientServerInterface> = BTreeMap::new();
        for element in package_elements(&model, package_path) {
            match element.element_name() {
                ElementName::SenderReceiverInterface => {
                    let interface = SenderReceiverInterface::try_from(element)
                        .expect("SenderReceiverInterface conversion");
                    typed_interfaces.insert(interface.name().expect("interface name"), interface);
                }
                ElementName::ClientServerInterface => {
                    let service = ClientServerInterface::try_from(element)
                        .expect("ClientServerInterface conversion");
                    typed_services.insert(service.name().expect("service name"), service);
                }
                _ => {}
            }
        }
        assert_eq!(typed_interfaces.len(), 14, "{schema:?}");
        assert_eq!(typed_services.len(), 2, "{schema:?}");

        // Every generated interface and its element order/type/mapping must
        // correspond to the domain model.
        for interface in &project.model.interfaces {
            let typed_interface = typed_interfaces
                .get(&interface.name)
                .unwrap_or_else(|| panic!("{schema:?}: missing interface {}", interface.name));
            let mut expected_elements: Vec<_> = interface
                .elements
                .iter()
                .filter_map(|id| project.model.element(*id))
                .map(|element| element.name.clone())
                .collect();
            expected_elements.sort();
            let mut actual_elements: Vec<_> = typed_interface
                .data_elements()
                .map(|element| element.name().expect("data element name"))
                .collect();
            actual_elements.sort();
            assert_eq!(
                actual_elements, expected_elements,
                "{schema:?}: data elements of {}",
                interface.name
            );

            for typed_element in typed_interface.data_elements() {
                let element_name = typed_element.name().expect("data element name");
                let model_element = project
                    .model
                    .elements
                    .iter()
                    .find(|element| element.name == element_name)
                    .unwrap_or_else(|| {
                        panic!(
                            "{schema:?}: generated data element {element_name} has no model entry"
                        )
                    });
                let app_type = match typed_element.data_type().expect("data element type") {
                    AutosarDataType::ApplicationPrimitiveDataType(app) => app,
                    other => panic!(
                        "{schema:?}: {element_name} must use an application primitive type, got {other:?}"
                    ),
                };
                assert_eq!(
                    app_type.name().as_deref(),
                    Some(element_name.as_str()),
                    "{schema:?}: application type name for {element_name}"
                );
                assert_eq!(
                    app_type.category(),
                    Some(ApplicationPrimitiveCategory::Value),
                    "{schema:?}: category for {element_name}"
                );
                assert!(
                    app_type.data_constraint().is_some(),
                    "{schema:?}: {element_name} must carry a DATA-CONSTR"
                );

                let data_type = model_element
                    .data_type
                    .and_then(|id| project.model.data_type(id))
                    .unwrap_or_else(|| panic!("{schema:?}: {element_name} has no data type"));
                let expected_compu = data_type.values.len() > 0
                    || data_type.unit.is_some()
                    || data_type.factor.is_some()
                    || data_type.offset.is_some();
                assert_eq!(
                    app_type.compu_method().is_some(),
                    expected_compu,
                    "{schema:?}: compu method presence for {element_name}"
                );

                let implementation_name = element_name.clone();
                let typed_impl: ImplementationDataType = typed(
                    &model,
                    &format!("{package_path}/ImplementationDataTypes/{implementation_name}"),
                );
                assert_eq!(
                    typed_impl.category(),
                    Some(ImplementationDataCategory::Value),
                    "{schema:?}: implementation category for {element_name}"
                );
                assert_eq!(
                    typed_impl
                        .base_type()
                        .and_then(|base| base.name())
                        .as_deref(),
                    Some(data_type.impl_type.as_str()),
                    "{schema:?}: implementation base type for {element_name}"
                );
            }
        }

        // Specific encodings and constraints the sample is designed to show.
        let speed: ApplicationPrimitiveDataType =
            typed(&model, &format!("{package_path}/ApplDataTypes/EngineSpeed"));
        let speed_cm = speed.compu_method().expect("EngineSpeed compu method");
        assert_eq!(speed_cm.category(), Some(CompuMethodCategory::Linear));
        assert_eq!(
            speed_cm
                .unit()
                .and_then(|unit| unit.display_name())
                .as_deref(),
            Some("rpm")
        );
        match speed_cm.content().expect("EngineSpeed content") {
            CompuMethodContent::Linear(linear) => {
                assert!((linear.factor - 1.0).abs() < 1e-12);
                assert!((linear.offset - 0.0).abs() < 1e-12);
                assert!((linear.divisor - 1.0).abs() < 1e-12);
            }
            other => panic!("EngineSpeed must be LINEAR, got {other:?}"),
        }
        let speed_constr = speed.data_constraint().expect("EngineSpeed constraint");
        let rule = speed_constr
            .data_constr_rules()
            .next()
            .expect("EngineSpeed constraint rule");
        assert_eq!(rule.rule_type(), DataConstrType::Physical);
        assert_eq!(rule.lower_limit(), Some(0.0));
        assert_eq!(rule.upper_limit(), Some(6500.0));

        let temp: ApplicationPrimitiveDataType = typed(
            &model,
            &format!("{package_path}/ApplDataTypes/EngineTemperature"),
        );
        let temp_cm = temp.compu_method().expect("EngineTemperature compu method");
        assert_eq!(temp_cm.category(), Some(CompuMethodCategory::Linear));
        assert_eq!(
            temp_cm
                .unit()
                .and_then(|unit| unit.display_name())
                .as_deref(),
            Some("degC")
        );
        match temp_cm.content().expect("EngineTemperature content") {
            CompuMethodContent::Linear(linear) => {
                assert!((linear.factor - 0.5).abs() < 1e-12);
                assert!((linear.offset + 40.0).abs() < 1e-12);
                assert!((linear.divisor - 1.0).abs() < 1e-12);
            }
            other => panic!("EngineTemperature must be LINEAR, got {other:?}"),
        }
        let temp_impl: ImplementationDataType = typed(
            &model,
            &format!("{package_path}/ImplementationDataTypes/EngineTemperature"),
        );
        assert_eq!(
            temp_impl
                .base_type()
                .and_then(|base| base.name())
                .as_deref(),
            Some("uint8")
        );
        assert_eq!(temp_impl.compu_method(), None);

        let gear: ApplicationPrimitiveDataType = typed(
            &model,
            &format!("{package_path}/ApplDataTypes/GearPosition"),
        );
        let gear_cm = gear.compu_method().expect("GearPosition compu method");
        assert_eq!(gear_cm.category(), Some(CompuMethodCategory::TextTable));
        match gear_cm.content().expect("GearPosition content") {
            CompuMethodContent::TextTable(entries) => {
                let table: Vec<(i64, String)> = entries
                    .into_iter()
                    .map(|entry| (entry.value as i64, entry.text))
                    .collect();
                assert_eq!(
                    table,
                    vec![
                        (0, "Park".to_string()),
                        (1, "Reverse".to_string()),
                        (2, "Neutral".to_string()),
                        (3, "Drive".to_string()),
                    ]
                );
            }
            other => panic!("GearPosition must be TEXTTABLE, got {other:?}"),
        }

        // Platform base types and units.
        for (base_name, bits) in [("boolean", 8), ("sint16", 16), ("uint16", 16), ("uint8", 8)] {
            let base: SwBaseType =
                typed(&model, &format!("/AUTOSAR_Platform/BaseTypes/{base_name}"));
            assert_eq!(base.name().as_deref(), Some(base_name));
            assert_eq!(base.bit_length(), Some(bits), "{base_name}");
        }
        let uint8: SwBaseType = typed(&model, "/AUTOSAR_Platform/BaseTypes/uint8");
        assert_eq!(uint8.base_type_encoding(), Some(BaseTypeEncoding::None));

        let typed_units: BTreeSet<(String, String)> =
            package_elements(&model, &format!("{package_path}/Units"))
                .into_iter()
                .map(|element| {
                    let unit: Unit = element.try_into().expect("Unit");
                    (
                        unit.name().expect("unit short name"),
                        unit.display_name().unwrap_or_default(),
                    )
                })
                .collect();
        let expected_units: BTreeSet<(String, String)> = project
            .comm
            .units
            .iter()
            .map(|unit| (unit.short_name.clone(), unit.display_name.clone()))
            .collect();
        assert_eq!(typed_units, expected_units, "{schema:?}");

        // Client-server services: names, operations and argument direction.
        let camera = typed_services
            .get("CameraService")
            .expect("CameraService exists");
        let ops: Vec<(String, String, ArgumentDirection)> = camera
            .operations()
            .map(|operation| {
                let op_name = operation.name().expect("operation name");
                let args: Vec<_> = operation.arguments().collect();
                assert_eq!(args.len(), 1, "{op_name} has one argument");
                let arg_name = args[0].name().expect("argument name");
                let direction = args[0].direction().expect("argument direction");
                (op_name, arg_name, direction)
            })
            .collect();
        assert_eq!(
            ops,
            vec![
                (
                    "GetCameraStatus".to_string(),
                    "ObjectCount".to_string(),
                    ArgumentDirection::In
                ),
                (
                    "GetObjectCount".to_string(),
                    "ObjectCount".to_string(),
                    ArgumentDirection::Out
                ),
                (
                    "SetObjectCount".to_string(),
                    "ObjectCount".to_string(),
                    ArgumentDirection::In
                ),
            ]
        );
        let vehicle = typed_services
            .get("VehicleSpeedService")
            .expect("VehicleSpeedService exists");
        let op_names: Vec<_> = vehicle
            .operations()
            .map(|operation| operation.name().expect("operation name"))
            .collect();
        assert_eq!(
            op_names,
            vec!["GetVehicleSpeed".to_string(), "GetEngineSpeed".to_string()]
        );
    }
}

#[test]
fn abstraction_matches_generated_matrix_semantics() {
    for schema in SCHEMAS {
        let project = generated_project(schema);
        let (text, report) = crate::matrix_write::arxml(&project);
        assert!(!report.blocked(), "{schema:?}: {}", report.headline());

        let name = format!("matrix-{schema:?}.arxml");
        let model = load_strict(&name, &text);
        let system = model.find_system().expect("generated matrix has a SYSTEM");

        // Clusters and physical channels.
        let clusters: BTreeMap<String, Cluster> = system
            .clusters()
            .map(|cluster| (cluster.name().expect("cluster name"), cluster))
            .collect();
        assert_eq!(clusters.len(), project.comm.networks.len(), "{schema:?}");
        for network in &project.comm.networks {
            let cluster = clusters
                .get(&network.name)
                .unwrap_or_else(|| panic!("{schema:?}: missing cluster {}", network.name));
            match (network.medium.as_str(), cluster) {
                ("Ethernet", Cluster::Ethernet(eth)) => {
                    let channels: Vec<_> = eth.physical_channels().collect();
                    assert_eq!(channels.len(), 2, "{schema:?}: VLAN channels");
                    let primary = channels
                        .iter()
                        .find(|channel| channel.name().as_deref() == Some("EthBackboneChannel"))
                        .expect("EthBackboneChannel");
                    assert_eq!(primary.connectors().count(), 3);
                    assert_eq!(primary.signal_triggerings().count(), 7);
                }
                (_, Cluster::Can(can)) => {
                    let channel = can.physical_channel().expect("CAN physical channel");
                    let expected_frames = project
                        .comm
                        .frames
                        .iter()
                        .filter(|frame| frame.network == network.id)
                        .count();
                    assert_eq!(
                        channel.frame_triggerings().count(),
                        expected_frames,
                        "{schema:?}: frame triggerings on {}",
                        network.name
                    );
                    if network.can_fd {
                        assert_eq!(
                            can.can_fd_baudrate(),
                            network.data_rate.map(|rate| rate as u32),
                            "{schema:?}: CAN FD baudrate on {}",
                            network.name
                        );
                    } else {
                        assert_eq!(can.can_fd_baudrate(), None, "{schema:?}: {}", network.name);
                    }
                }
                other => panic!("{schema:?}: unexpected cluster shape {other:?}"),
            }
        }

        // Abstraction gap: Frame only models CAN/FlexRay/LIN, not ETHERNET-FRAME.
        let raw_can_frames = raw_tag_count(&text, "CAN-FRAME");
        let raw_ethernet_frames = raw_tag_count(&text, "ETHERNET-FRAME");
        assert_eq!(
            raw_can_frames + raw_ethernet_frames,
            project.comm.frames.len(),
            "{schema:?}: raw frame elements"
        );
        assert_eq!(raw_ethernet_frames, 1, "{schema:?}");
        let typed_frames: BTreeMap<String, Frame> = system
            .frames()
            .map(|frame| (frame.name().expect("frame name"), frame))
            .collect();
        assert_eq!(
            typed_frames.len(),
            project.comm.frames.len() - raw_ethernet_frames,
            "{schema:?}: typed Frame deliberately excludes Ethernet frames"
        );
        for domain_frame in &project.comm.frames {
            if domain_frame.ethernet.is_some() {
                assert!(
                    !typed_frames.contains_key(&domain_frame.name),
                    "{schema:?}: Ethernet frame {} must not appear in typed Frame",
                    domain_frame.name
                );
                continue;
            }
            let frame = typed_frames
                .get(&domain_frame.name)
                .unwrap_or_else(|| panic!("{schema:?}: missing frame {}", domain_frame.name));
            assert_eq!(
                frame.length(),
                Some(domain_frame.length),
                "{schema:?}: {}",
                domain_frame.name
            );
            let mapping = frame
                .mapped_pdus()
                .next()
                .unwrap_or_else(|| panic!("{schema:?}: {} has no PDU mapping", domain_frame.name));
            assert_eq!(mapping.start_position(), Some(0));
            let domain_mapping = project
                .comm
                .frame_pdu_mappings
                .iter()
                .find(|mapping| mapping.frame == domain_frame.id)
                .expect("domain frame mapping");
            assert_eq!(
                mapping.byte_order(),
                Some(abstraction_order(domain_mapping.byte_order)),
                "{schema:?}: byte order on {}",
                domain_frame.name
            );
            let domain_pdu = project.comm.pdu(domain_mapping.pdu).expect("domain pdu");
            assert_eq!(
                mapping.pdu().and_then(|pdu| pdu.name()).as_deref(),
                Some(domain_pdu.name.as_str()),
                "{schema:?}: mapped PDU on {}",
                domain_frame.name
            );
        }

        // Frame triggerings carry the CAN identifier and addressing mode.
        let mut triggerings: BTreeMap<String, CanFrameTriggering> = BTreeMap::new();
        for cluster in system.clusters() {
            if let Cluster::Can(can) = cluster {
                let channel = can.physical_channel().expect("CAN channel");
                for triggering in channel.frame_triggerings() {
                    let frame_name = triggering
                        .frame()
                        .and_then(|frame| frame.name())
                        .expect("triggered frame");
                    triggerings.insert(frame_name, triggering);
                }
            }
        }
        let can_frames: Vec<_> = project
            .comm
            .frames
            .iter()
            .filter(|frame| frame.ethernet.is_none())
            .collect();
        assert_eq!(triggerings.len(), can_frames.len(), "{schema:?}");
        for domain_frame in can_frames {
            let triggering = triggerings
                .get(&domain_frame.name)
                .unwrap_or_else(|| panic!("{schema:?}: no triggering for {}", domain_frame.name));
            assert_eq!(
                triggering.identifier(),
                Some(domain_frame.can_id),
                "{schema:?}: CAN identifier for {}",
                domain_frame.name
            );
            assert_eq!(
                triggering.addressing_mode(),
                Some(if domain_frame.extended {
                    CanAddressingMode::Extended
                } else {
                    CanAddressingMode::Standard
                }),
                "{schema:?}: addressing mode for {}",
                domain_frame.name
            );
            assert_eq!(
                triggering.physical_channel().ok().and_then(|ch| ch.name()),
                Some(format!(
                    "{}Channel",
                    project
                        .comm
                        .network(domain_frame.network)
                        .expect("network")
                        .name
                )),
                "{schema:?}: channel for {}",
                domain_frame.name
            );
        }

        // PDUs: counts, kinds, lengths, signal placement and subtype semantics.
        let typed_pdus: BTreeMap<String, Pdu> = system
            .pdus()
            .map(|pdu| (pdu.name().expect("pdu name"), pdu))
            .collect();
        assert_eq!(typed_pdus.len(), project.comm.pdus.len(), "{schema:?}");
        let typed_pdu_names: BTreeSet<String> = typed_pdus.keys().cloned().collect();
        let domain_pdu_names: BTreeSet<String> = project
            .comm
            .pdus
            .iter()
            .map(|pdu| pdu.name.clone())
            .collect();
        assert_eq!(typed_pdu_names, domain_pdu_names, "{schema:?}");

        let kind_counts =
            typed_pdus
                .values()
                .fold(BTreeMap::<&'static str, usize>::new(), |mut counts, pdu| {
                    let kind = match pdu {
                        Pdu::ISignalIPdu(_) => "ISignalIPdu",
                        Pdu::ContainerIPdu(_) => "ContainerIPdu",
                        Pdu::MultiplexedIPdu(_) => "MultiplexedIPdu",
                        Pdu::SecuredIPdu(_) => "SecuredIPdu",
                        other => panic!("{schema:?}: unexpected generated PDU type {other:?}"),
                    };
                    *counts.entry(kind).or_default() += 1;
                    counts
                });
        assert_eq!(kind_counts.get("ISignalIPdu"), Some(&17), "{schema:?}");
        assert_eq!(kind_counts.get("ContainerIPdu"), Some(&1), "{schema:?}");
        assert_eq!(kind_counts.get("MultiplexedIPdu"), Some(&1), "{schema:?}");
        assert_eq!(kind_counts.get("SecuredIPdu"), Some(&1), "{schema:?}");

        for domain_pdu in &project.comm.pdus {
            let pdu = typed_pdus
                .get(&domain_pdu.name)
                .unwrap_or_else(|| panic!("{schema:?}: missing PDU {}", domain_pdu.name));
            assert_eq!(
                pdu.length(),
                Some(domain_pdu.length),
                "{schema:?}: {}",
                domain_pdu.name
            );
            match domain_pdu.kind {
                crate::model::PduKind::Signal => {
                    let Pdu::ISignalIPdu(ipdu) = pdu else {
                        panic!("{schema:?}: {} must be ISignalIPdu", domain_pdu.name);
                    };
                    for signal_id in project.comm.pdu_signal_ids(domain_pdu.id) {
                        let domain_signal = project.comm.signal(signal_id).expect("domain signal");
                        let mapping = ipdu
                            .mapped_signals()
                            .find(|mapping| {
                                mapping.signal().and_then(|signal| signal.name()).as_deref()
                                    == Some(domain_signal.name.as_str())
                            })
                            .unwrap_or_else(|| {
                                panic!(
                                    "{schema:?}: {} does not map {}",
                                    domain_pdu.name, domain_signal.name
                                )
                            });
                        assert_eq!(
                            mapping.start_position(),
                            project.comm.signal_start_bit(signal_id),
                            "{schema:?}: start bit of {} in {}",
                            domain_signal.name,
                            domain_pdu.name
                        );
                        assert_eq!(
                            mapping.byte_order(),
                            project
                                .comm
                                .signal_byte_order(signal_id)
                                .map(abstraction_order),
                            "{schema:?}: byte order of {} in {}",
                            domain_signal.name,
                            domain_pdu.name
                        );
                    }
                }
                crate::model::PduKind::Container => {
                    let Pdu::ContainerIPdu(container) = pdu else {
                        panic!("{schema:?}: {} must be ContainerIPdu", domain_pdu.name);
                    };
                    assert_eq!(
                        container.header_type(),
                        Some(ContainerIPduHeaderType::ShortHeader)
                    );
                    assert_eq!(
                        container.rx_accept_contained_ipdu(),
                        Some(RxAcceptContainedIPdu::AcceptConfigured)
                    );
                    let mut contained: Vec<_> = container
                        .contained_ipdu_triggerings()
                        .map(|triggering| {
                            triggering
                                .pdu()
                                .and_then(|pdu| pdu.name())
                                .expect("contained PDU")
                        })
                        .collect();
                    contained.sort();
                    assert_eq!(
                        contained,
                        vec!["RadarStatus".to_string(), "UltrasonicStatus".to_string()]
                    );
                }
                crate::model::PduKind::Multiplexed => {
                    let Pdu::MultiplexedIPdu(multiplexed) = pdu else {
                        panic!("{schema:?}: {} must be MultiplexedIPdu", domain_pdu.name);
                    };
                    assert_eq!(
                        multiplexed
                            .static_part()
                            .and_then(|pdu| pdu.name())
                            .as_deref(),
                        Some("BodyCommandStatus")
                    );
                    let mut alternatives: Vec<_> = multiplexed
                        .dynamic_part_alternatives()
                        .map(|part| {
                            (
                                part.selector_field_code().expect("selector code"),
                                part.ipdu().and_then(|pdu| pdu.name()).expect("dynamic PDU"),
                                part.is_initial_dynamic_part(),
                            )
                        })
                        .collect();
                    alternatives.sort();
                    assert_eq!(
                        alternatives,
                        vec![
                            (1, "DoorCommand".to_string(), Some(false)),
                            (2, "LightCommand".to_string(), Some(false)),
                        ]
                    );
                    assert_eq!(
                        multiplexed.selector_field(),
                        Some((8, 0, ByteOrder::MostSignificantByteLast))
                    );
                }
                crate::model::PduKind::Secured => {
                    let Pdu::SecuredIPdu(secured) = pdu else {
                        panic!("{schema:?}: {} must be SecuredIPdu", domain_pdu.name);
                    };
                    assert_eq!(secured.use_as_cryptographic_ipdu(), Some(false));
                    let payload = secured
                        .payload_pdu_triggering()
                        .and_then(|triggering| triggering.pdu())
                        .and_then(|pdu| pdu.name());
                    assert_eq!(payload.as_deref(), Some("PowertrainStatus"));
                    let props = secured.secure_communication_props().expect("Sec props");
                    assert_eq!(props.data_id, Some(0x1234));
                    assert_eq!(props.freshness_value_id, Some(0x5678));
                    assert_eq!(props.secured_area_offset, Some(4));
                    assert_eq!(props.secured_area_length, Some(24));
                }
            }
        }

        // Signals: every I-Signal is modelled, has its system signal, base type
        // and one mapping with the domain bit position and byte order.
        let typed_signals: BTreeMap<String, ISignal> = system
            .isignals()
            .map(|signal| (signal.name().expect("signal name"), signal))
            .collect();
        assert_eq!(
            typed_signals.len(),
            project.comm.signals.len(),
            "{schema:?}"
        );
        for domain_signal in &project.comm.signals {
            let signal = typed_signals
                .get(&domain_signal.name)
                .unwrap_or_else(|| panic!("{schema:?}: missing signal {}", domain_signal.name));
            assert_eq!(
                signal.length(),
                Some(domain_signal.length as u64),
                "{schema:?}: {}",
                domain_signal.name
            );
            let expected_base = domain_signal
                .base_type
                .and_then(|id| project.comm.base_type(id))
                .map(|base| base.name.clone());
            assert_eq!(
                signal.datatype().and_then(|base| base.name()),
                expected_base,
                "{schema:?}: base type for {}",
                domain_signal.name
            );
            assert_eq!(
                signal
                    .system_signal()
                    .and_then(|system_signal| system_signal.name()),
                Some(domain_signal.name.clone()),
                "{schema:?}: system signal for {}",
                domain_signal.name
            );
            let mappings = signal.mappings();
            assert!(
                !mappings.is_empty(),
                "{schema:?}: mappings for {}",
                domain_signal.name
            );
            let expected_start = project.comm.signal_start_bit(domain_signal.id);
            let expected_order = project
                .comm
                .signal_byte_order(domain_signal.id)
                .map(abstraction_order);
            assert!(
                mappings.iter().any(|mapping| {
                    mapping.start_position() == expected_start
                        && mapping.byte_order() == expected_order
                }),
                "{schema:?}: no mapping of {} at {expected_start:?}/{expected_order:?}: {:?}",
                domain_signal.name,
                mappings
                    .iter()
                    .map(|mapping| (mapping.start_position(), mapping.byte_order()))
                    .collect::<Vec<_>>()
            );
        }

        // Signal groups: abstraction sees the 9 raw per-PDU elements while the
        // domain model normalises them to the 5 logical groups.
        let raw_groups: Vec<String> = system
            .isignal_groups()
            .map(|group| group.name().expect("signal group name"))
            .collect();
        let mut raw_group_names = raw_groups.clone();
        raw_group_names.sort();
        assert_eq!(
            raw_group_names,
            vec![
                "BodyCommands".to_string(),
                "BodyCommands".to_string(),
                "BodyCommands".to_string(),
                "CameraObjects".to_string(),
                "ClosureStates".to_string(),
                "ClosureStates".to_string(),
                "PowertrainSignals".to_string(),
                "PowertrainSignals".to_string(),
                "WheelSpeeds".to_string(),
            ],
            "{schema:?}: raw per-PDU I-SIGNAL-GROUP views"
        );
        let domain_groups: BTreeSet<String> = project
            .comm
            .groups
            .iter()
            .map(|group| group.name.clone())
            .collect();
        assert_eq!(
            raw_group_names.into_iter().collect::<BTreeSet<_>>(),
            domain_groups,
            "{schema:?}: logical groups after domain normalisation"
        );
        assert_eq!(project.comm.groups.len(), 5, "{schema:?}");

        // ECUs.
        let typed_ecus: BTreeSet<String> = system
            .ecu_instances()
            .filter_map(|ecu| ecu.name())
            .collect();
        let domain_ecus: BTreeSet<String> = project
            .comm
            .ecus
            .iter()
            .map(|ecu| ecu.name.clone())
            .collect();
        assert_eq!(typed_ecus, domain_ecus, "{schema:?}");

        // Units and base types.
        let typed_units: BTreeSet<(String, String)> = package_elements(&model, "/Matrix/Units")
            .into_iter()
            .map(|element| {
                let unit: Unit = element.try_into().expect("Unit");
                (
                    unit.name().expect("unit short name"),
                    unit.display_name().unwrap_or_default(),
                )
            })
            .collect();
        let domain_units: BTreeSet<(String, String)> = project
            .comm
            .units
            .iter()
            .map(|unit| (unit.short_name.clone(), unit.display_name.clone()))
            .collect();
        assert_eq!(typed_units, domain_units, "{schema:?}");

        let typed_base_types: BTreeSet<String> = package_elements(&model, "/Matrix/BaseTypes")
            .into_iter()
            .map(|element| {
                let base: SwBaseType = element.try_into().expect("SwBaseType");
                let name = base.name().expect("base type name");
                let expected_bits = match name.as_str() {
                    "boolean" | "uint8" => 8,
                    "sint16" | "uint16" => 16,
                    _ => panic!("{schema:?}: unexpected matrix base type {name}"),
                };
                assert_eq!(base.bit_length(), Some(expected_bits), "{schema:?}: {name}");
                name
            })
            .collect();
        let expected_base_types: BTreeSet<String> = project
            .comm
            .signals
            .iter()
            .filter_map(|signal| signal.base_type)
            .filter_map(|id| project.comm.base_type(id))
            .map(|base| base.name.clone())
            .collect();
        assert_eq!(typed_base_types, expected_base_types, "{schema:?}");

        // Compu methods: category counts and representative content.
        let methods: BTreeMap<String, CompuMethod> =
            package_elements(&model, "/Matrix/CompuMethods")
                .into_iter()
                .map(|element| {
                    let method: CompuMethod = element.try_into().expect("CompuMethod");
                    (method.name().expect("compu method name"), method)
                })
                .collect();
        assert_eq!(methods.len(), 31, "{schema:?}");
        let linear_count = methods
            .values()
            .filter(|method| method.category() == Some(CompuMethodCategory::Linear))
            .count();
        let text_table_count = methods
            .values()
            .filter(|method| method.category() == Some(CompuMethodCategory::TextTable))
            .count();
        assert_eq!(linear_count, 21, "{schema:?}");
        assert_eq!(text_table_count, 10, "{schema:?}");

        let temp_cm = methods
            .get("EngineTemperatureEncoding")
            .expect("EngineTemperatureEncoding");
        assert_eq!(temp_cm.category(), Some(CompuMethodCategory::Linear));
        assert_eq!(
            temp_cm
                .unit()
                .and_then(|unit| unit.display_name())
                .as_deref(),
            Some("degC")
        );
        match temp_cm
            .content()
            .expect("EngineTemperatureEncoding content")
        {
            CompuMethodContent::Linear(linear) => {
                assert!((linear.factor - 0.5).abs() < 1e-12);
                assert!((linear.offset + 40.0).abs() < 1e-12);
                assert!((linear.divisor - 1.0).abs() < 1e-12);
            }
            other => panic!("{schema:?}: EngineTemperatureEncoding must be LINEAR, got {other:?}"),
        }
        let gear_cm = methods
            .get("GearPositionEncoding")
            .expect("GearPositionEncoding");
        assert_eq!(gear_cm.category(), Some(CompuMethodCategory::TextTable));
        match gear_cm.content().expect("GearPositionEncoding content") {
            CompuMethodContent::TextTable(entries) => {
                let table: Vec<(i64, String)> = entries
                    .into_iter()
                    .map(|entry| (entry.value as i64, entry.text))
                    .collect();
                assert_eq!(
                    table,
                    vec![
                        (0, "Park".to_string()),
                        (1, "Reverse".to_string()),
                        (2, "Neutral".to_string()),
                        (3, "Drive".to_string()),
                    ]
                );
            }
            other => panic!("{schema:?}: GearPositionEncoding must be TEXTTABLE, got {other:?}"),
        }
    }
}
