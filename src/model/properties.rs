//! The inspector's grouped rows for one model object.

use super::query::AutosarModel;
use super::*;

// ---------------------------------------------------------------------------
// Properties, for the inspector
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Serialize)]
pub enum Value {
    Text(String),
    Bool(bool),
    Empty,
    /// Clickable reference to another object.
    Ref {
        label: String,
        target: Key,
    },
    /// A list of clickable references, one button per object.
    Refs(Vec<(String, Key)>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Field {
    None,
    ElementName(u32),
    ElementComment(u32),
    ElementType(u32),
    Description(Key),
}

#[derive(Clone, Debug, Serialize)]
pub struct Row {
    pub label: String,
    pub value: Value,
    pub editable: Field,
    pub tooltip: Option<String>,
}

impl Row {
    pub fn new(label: impl Into<String>, value: Value) -> Self {
        Self {
            label: label.into(),
            value,
            editable: Field::None,
            tooltip: None,
        }
    }

    pub fn field(mut self, field: Field) -> Self {
        self.editable = field;
        self
    }

    pub fn tip(mut self, text: impl Into<String>) -> Self {
        self.tooltip = Some(text.into());
        self
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct Group {
    pub title: &'static str,
    pub rows: Vec<Row>,
}

impl Group {
    pub fn new(title: &'static str, rows: Vec<Row>) -> Self {
        Self { title, rows }
    }
}

pub fn properties(project: &Project, key: Key) -> Vec<Group> {
    let mut groups = match key.kind {
        Kind::Signal => signal_properties(project, IsignalId(key.id)),
        Kind::Pdu => pdu_properties(project, PduId(key.id)),
        Kind::Frame => frame_properties(project, FrameId(key.id)),
        Kind::Ecu => ecu_properties(project, EcuId(key.id)),
        Kind::Network => network_properties(project, NetworkId(key.id)),
        Kind::SignalGroup => group_properties(project, SignalGroupId(key.id)),
        Kind::Interface => interface_properties(project, InterfaceId(key.id)),
        Kind::DataElement => element_properties(project, DataElementId(key.id)),
        Kind::DataType => type_properties(project, DataTypeId(key.id)),
        Kind::BaseType => base_type_properties(project, BaseTypeId(key.id)),
        Kind::Unit => unit_properties(project, UnitId(key.id)),
        Kind::CompuMethod => compu_method_properties(project, CompuMethodId(key.id)),
        Kind::Rule => rules_properties(project),
        Kind::DictionaryType
        | Kind::DictionaryInterface
        | Kind::DictionaryUnit
        | Kind::DictionaryCompuMethod
        | Kind::DictionaryConstraint
        | Kind::DictionaryConstant
        | Kind::DictionaryParameter
        | Kind::DictionaryMappingSet
        | Kind::SoftwareComponent
        | Kind::SoftwarePort => dictionary_or_software_properties(project, key),
    };
    if description_kind(key.kind) {
        groups.insert(
            0,
            Group::new(
                "Description",
                vec![
                    Row::new(
                        "AUTOSAR DESC",
                        Value::Text(project.description(key).unwrap_or("").to_string()),
                    )
                    .field(Field::Description(key))
                    .tip("Human-readable explanation written as DESC/L-2 in ARXML. It is not the LONG-NAME."),
                ],
            ),
        );
    }
    if let Some(group) = why_group(project, key) {
        groups.push(group);
    }
    groups
}

fn description_kind(kind: Kind) -> bool {
    matches!(
        kind,
        Kind::Ecu
            | Kind::Network
            | Kind::Frame
            | Kind::Pdu
            | Kind::Signal
            | Kind::SignalGroup
            | Kind::Interface
            | Kind::DataElement
            | Kind::DataType
            | Kind::DictionaryType
            | Kind::DictionaryInterface
            | Kind::DictionaryUnit
            | Kind::DictionaryCompuMethod
            | Kind::DictionaryConstraint
            | Kind::DictionaryConstant
            | Kind::DictionaryParameter
            | Kind::DictionaryMappingSet
            | Kind::SoftwareComponent
            | Kind::SoftwarePort
    )
}

/// Inspector rows for the independent dictionary and software domains.
fn dictionary_or_software_properties(project: &Project, key: Key) -> Vec<Group> {
    let dictionary = &project.domains.dictionary;
    let software = &project.domains.software;
    match key.kind {
        Kind::DictionaryType => {
            let Some(data_type) = dictionary.data_type(key.id) else {
                return vec![];
            };
            let mut rows = vec![
                Row::new("Name", Value::Text(data_type.name.clone())),
                Row::new("Package", Value::Text(data_type.package.clone())),
                Row::new("Role", Value::Text(data_type.role.label().into())),
                Row::new("Category", Value::Text(data_type.category.label().into())),
                Row::new(
                    "Ownership",
                    Value::Text(format!(
                        "{} ({})",
                        match data_type.metadata.ownership.kind {
                            crate::model::ownership::OwnershipKind::Manual => "Manual",
                            crate::model::ownership::OwnershipKind::Generated => "Generated",
                            crate::model::ownership::OwnershipKind::Imported => "Imported",
                            crate::model::ownership::OwnershipKind::ExternalSync => "ExternalSync",
                        },
                        data_type.metadata.stable_id.as_str()
                    )),
                ),
            ];
            if !data_type.base_type.is_empty() {
                rows.push(Row::new(
                    "Base type",
                    Value::Text(data_type.base_type.clone()),
                ));
            }
            if !data_type.enum_values.is_empty() {
                rows.push(Row::new(
                    "Enum values",
                    Value::Text(
                        data_type
                            .enum_values
                            .iter()
                            .map(|entry| format!("{}={}", entry.value, entry.name))
                            .collect::<Vec<_>>()
                            .join(", "),
                    ),
                ));
            }
            if let Some(factor) = data_type.factor {
                rows.push(Row::new("Factor", Value::Text(factor.to_string())));
            }
            if let Some(offset) = data_type.offset {
                rows.push(Row::new("Offset", Value::Text(offset.to_string())));
            }
            if let Some(unit) = data_type.unit.and_then(|id| dictionary.unit(id)) {
                rows.push(Row::new("Unit", Value::Text(unit.display_name.clone())));
            }
            if let Some(element) = &data_type.element_type {
                rows.push(Row::new(
                    "Element type",
                    Value::Text(dictionary.type_ref_label(element)),
                ));
                rows.push(Row::new(
                    "Length",
                    Value::Text(data_type.length.unwrap_or(0).to_string()),
                ));
            }
            if !data_type.fields.is_empty() {
                rows.push(Row::new(
                    "Fields",
                    Value::Text(
                        data_type
                            .fields
                            .iter()
                            .map(|field| {
                                format!("{}: {}", field.name, dictionary.type_ref_label(&field.ty))
                            })
                            .collect::<Vec<_>>()
                            .join(", "),
                    ),
                ));
            }
            vec![Group::new("Dictionary Data Type", rows)]
        }
        Kind::DictionaryInterface => {
            let Some(interface) = dictionary.interface(key.id) else {
                return vec![];
            };
            let mut rows = vec![
                Row::new("Name", Value::Text(interface.name.clone())),
                Row::new("Package", Value::Text(interface.package.clone())),
                Row::new("Kind", Value::Text(interface.kind.label().into())),
            ];
            if !interface.elements.is_empty() {
                rows.push(Row::new(
                    "Elements",
                    Value::Text(
                        interface
                            .elements
                            .iter()
                            .map(|element| {
                                let ty = element
                                    .ty
                                    .as_ref()
                                    .map(|reference| dictionary.type_ref_label(reference))
                                    .unwrap_or_else(|| "—".into());
                                format!("{}: {ty}", element.name)
                            })
                            .collect::<Vec<_>>()
                            .join(", "),
                    ),
                ));
            }
            if !interface.operations.is_empty() {
                rows.push(Row::new(
                    "Operations",
                    Value::Text(
                        interface
                            .operations
                            .iter()
                            .map(|operation| {
                                let args = operation
                                    .arguments
                                    .iter()
                                    .map(|arg| {
                                        let ty = arg
                                            .ty
                                            .as_ref()
                                            .map(|reference| dictionary.type_ref_label(reference))
                                            .unwrap_or_else(|| "—".into());
                                        format!("{} {}: {ty}", arg.name, arg.direction.label())
                                    })
                                    .collect::<Vec<_>>()
                                    .join(", ");
                                format!("{}({args})", operation.name)
                            })
                            .collect::<Vec<_>>()
                            .join("; "),
                    ),
                ));
            }
            vec![Group::new("Dictionary Interface", rows)]
        }
        Kind::DictionaryUnit => {
            let Some(unit) = dictionary.unit(key.id) else {
                return vec![];
            };
            vec![Group::new(
                "Dictionary Unit",
                vec![
                    Row::new("Short name", Value::Text(unit.name.clone())),
                    Row::new("Display name", Value::Text(unit.display_name.clone())),
                    Row::new(
                        "Factor SI to unit",
                        Value::Text(unit.factor_si_to_unit.to_string()),
                    ),
                    Row::new(
                        "Offset SI to unit",
                        Value::Text(unit.offset_si_to_unit.to_string()),
                    ),
                ],
            )]
        }
        Kind::DictionaryCompuMethod => {
            let Some(method) = dictionary.compu_method(key.id) else {
                return vec![];
            };
            vec![Group::new(
                "Dictionary CompuMethod",
                vec![
                    Row::new("Name", Value::Text(method.name.clone())),
                    Row::new("Category", Value::Text(method.category.label().into())),
                    Row::new("Factor", Value::Text(method.factor.to_string())),
                    Row::new("Offset", Value::Text(method.offset.to_string())),
                ],
            )]
        }
        Kind::DictionaryConstraint => {
            let Some(constraint) = dictionary.constraint(key.id) else {
                return vec![];
            };
            vec![Group::new(
                "Data Constraint",
                vec![
                    Row::new("Name", Value::Text(constraint.name.clone())),
                    Row::new(
                        "Minimum",
                        constraint
                            .min
                            .map(|value| Value::Text(value.to_string()))
                            .unwrap_or(Value::Empty),
                    ),
                    Row::new(
                        "Maximum",
                        constraint
                            .max
                            .map(|value| Value::Text(value.to_string()))
                            .unwrap_or(Value::Empty),
                    ),
                ],
            )]
        }
        Kind::DictionaryConstant => {
            let Some(constant) = dictionary.constant(key.id) else {
                return vec![];
            };
            vec![Group::new(
                "Constant Specification",
                vec![
                    Row::new("Name", Value::Text(constant.name.clone())),
                    Row::new("Value", Value::Text(constant.value.clone())),
                ],
            )]
        }
        Kind::DictionaryParameter => {
            let Some(parameter) = dictionary.parameter(key.id) else {
                return vec![];
            };
            vec![Group::new(
                "Dictionary Parameter",
                vec![
                    Row::new("Name", Value::Text(parameter.name.clone())),
                    Row::new(
                        "Init value",
                        parameter
                            .init_value
                            .clone()
                            .map(Value::Text)
                            .unwrap_or(Value::Empty),
                    ),
                ],
            )]
        }
        Kind::DictionaryMappingSet => {
            let Some(set) = dictionary.mapping_set(key.id) else {
                return vec![];
            };
            vec![Group::new(
                "Data Type Mapping Set",
                vec![
                    Row::new("Name", Value::Text(set.name.clone())),
                    Row::new("Package", Value::Text(set.package.clone())),
                    Row::new("Mappings", Value::Text(set.maps.len().to_string())),
                ],
            )]
        }
        Kind::SoftwareComponent => {
            let Some(component) = software.component(key.id) else {
                return vec![];
            };
            vec![Group::new(
                "Software Component",
                vec![
                    Row::new("Name", Value::Text(component.name.clone())),
                    Row::new("Package", Value::Text(component.package.clone())),
                    Row::new("Kind", Value::Text(component.kind.label().into())),
                    Row::new(
                        "Ports",
                        Value::Text(software.ports_of(component.id).len().to_string()),
                    ),
                ],
            )]
        }
        Kind::SoftwarePort => {
            let Some(port) = software.port(key.id) else {
                return vec![];
            };
            let component = software
                .component(port.component().unwrap_or(crate::model::SwcComponentId(0)))
                .map(|component| component.name.clone())
                .unwrap_or_else(|| format!("#{}", port.owner.label()));
            let interface = port
                .interface
                .and_then(|id| dictionary.interface(id))
                .map(|interface| interface.name.clone())
                .unwrap_or_else(|| "—".into());
            vec![Group::new(
                "Software Port",
                vec![
                    Row::new("Name", Value::Text(port.name.clone())),
                    Row::new("Component", Value::Text(component)),
                    Row::new("Direction", Value::Text(port.direction.label().into())),
                    Row::new("Interface", Value::Text(interface)),
                    Row::new("Queued", Value::Bool(port.com_spec.is_queued)),
                    Row::new(
                        "Init value",
                        port.com_spec
                            .init_value
                            .map(|value| Value::Text(value.to_string()))
                            .unwrap_or(Value::Empty),
                    ),
                ],
            )]
        }
        _ => vec![],
    }
}

/// Everything the generation report and the diagnostics say about one object.
fn why_group(project: &Project, key: Key) -> Option<Group> {
    let notes = notes_for(project, key);
    if notes.is_empty() {
        return None;
    }
    let rows = notes
        .iter()
        .map(|diagnostic| {
            let mut text = diagnostic
                .message
                .trim_start_matches(&format!("{}: ", project.describe(key).unwrap_or_default()))
                .to_string();
            if let Some(action) = &diagnostic.suggested_action {
                text.push_str(&format!("  ->  {action}"));
            }
            Row::new(
                format!("{} {}", diagnostic.severity.label(), diagnostic.code),
                Value::Text(text),
            )
        })
        .collect();
    Some(Group::new("Why This Needs Attention", rows))
}

/// Where this object came from: the file and ARXML path when a real matrix was
/// read, and an explicit label when it is the built-in sample.
fn source_path(project: &Project, key: Key, name: &str) -> Value {
    if let Some((file, path)) = project.provenance.get(&key) {
        return Value::Text(format!("{file}  {path}"));
    }
    match &project.source_file {
        Some(file) if !project.mock => Value::Text(file.clone()),
        _ => Value::Text(format!("{name} (mock sample)")),
    }
}

/// The `Values` row text: the first three pairs, with the whole table in the tip.
fn text_table_row(values: &[(i64, String)]) -> (String, String) {
    let all: Vec<String> = values
        .iter()
        .map(|(value, text)| format!("{value} = {text}"))
        .collect();
    let shown = if all.len() > 3 {
        format!(
            "{} · +{} more",
            all.iter().take(3).cloned().collect::<Vec<_>>().join(" · "),
            all.len() - 3
        )
    } else {
        all.join(" · ")
    };
    (shown, all.join(" · "))
}

fn values_row(values: &[(i64, String)]) -> Option<Row> {
    if values.is_empty() {
        return None;
    }
    let (shown, tip) = text_table_row(values);
    Some(Row::new("Values", Value::Text(shown)).tip(tip))
}

/// A list of references, or `Empty` when there is nothing to point at.
fn refs_value(refs: Vec<(String, Key)>) -> Value {
    if refs.is_empty() {
        Value::Empty
    } else {
        Value::Refs(refs)
    }
}

fn ecu_refs(project: &Project, ids: &[EcuId]) -> Value {
    refs_value(
        ids.iter()
            .filter_map(|id| project.comm.ecu(*id))
            .map(|ecu| (ecu.name.clone(), Key::new(Kind::Ecu, ecu.id)))
            .collect(),
    )
}

fn unit_ref(project: &Project, display: Option<&str>) -> Value {
    let Some(display) = display else {
        return Value::Empty;
    };
    match project
        .comm
        .units
        .iter()
        .find(|unit| unit.display_name == display)
    {
        Some(unit) => Value::Ref {
            label: display.to_string(),
            target: Key::new(Kind::Unit, unit.id),
        },
        None => Value::Text(display.to_string()),
    }
}

fn signal_properties(project: &Project, id: IsignalId) -> Vec<Group> {
    let Some(signal) = project.comm.signal(id) else {
        return vec![];
    };
    let mapping = project.comm.isignal_pdu_mapping(id);
    let pdu = mapping.and_then(|mapping| project.comm.pdu(mapping.pdu));
    let frame = mapping
        .and_then(|mapping| project.comm.carrying_frame(mapping.pdu))
        .and_then(|f| project.comm.frame(f));

    let general = Group::new(
        "General",
        vec![
            Row::new("Name", Value::Text(signal.name.clone())),
            Row::new(
                "PDU",
                pdu.map(|p| Value::Ref {
                    label: p.name.clone(),
                    target: Key::new(Kind::Pdu, p.id),
                })
                .unwrap_or(Value::Empty),
            ),
            Row::new(
                "Frame",
                frame
                    .map(|f| Value::Ref {
                        label: f.name.clone(),
                        target: Key::new(Kind::Frame, f.id),
                    })
                    .unwrap_or(Value::Empty),
            ),
            Row::new(
                "Source",
                source_path(project, Key::new(Kind::Signal, id), &signal.name),
            ),
            Row::new(
                "System signal",
                project
                    .comm
                    .system_signal_of(id)
                    .map(|system| Value::Text(system.name.clone()))
                    .unwrap_or(Value::Empty),
            ),
            Row::new(
                "Base type",
                signal
                    .base_type
                    .and_then(|id| project.comm.base_type(id))
                    .map(|base| Value::Ref {
                        label: base.name.clone(),
                        target: Key::new(Kind::BaseType, base.id),
                    })
                    .unwrap_or(Value::Empty),
            ),
        ],
    );

    let location = Group::new(
        "Location / Mapping",
        vec![
            Row::new(
                "Start bit",
                Value::Text(
                    mapping
                        .map(|mapping| mapping.start_bit.to_string())
                        .unwrap_or_default(),
                ),
            ),
            Row::new(
                "Initial value (raw)",
                signal
                    .init_value
                    .map(|value| Value::Text(num(value)))
                    .unwrap_or(Value::Empty),
            ),
            Row::new(
                "Update bit",
                mapping
                    .and_then(|mapping| mapping.update_bit)
                    .map(|bit| Value::Text(bit.to_string()))
                    .unwrap_or(Value::Empty),
            ),
            Row::new("Length", Value::Text(format!("{} bit", signal.length))),
            Row::new(
                "Senders",
                ecu_refs(project, &project.comm.signal_senders(id)),
            ),
            Row::new(
                "Receivers",
                ecu_refs(project, &project.comm.signal_receivers(id)),
            )
            .tip("A Signal is an ISignal; its receivers come from its PDU."),
            Row::new(
                "Mapping",
                Value::Text(signal_map_status(project, id.get()).label().into()),
            ),
            Row::new(
                "Data element",
                project
                    .model
                    .elements
                    .iter()
                    .find(|e| e.source_signal == Some(id))
                    .map(|e| Value::Ref {
                        label: e.name.clone(),
                        target: Key::new(Kind::DataElement, e.id),
                    })
                    .unwrap_or(Value::Empty),
            ),
        ],
    );

    let mut encoding_rows = vec![
        Row::new(
            "Byte order",
            Value::Text(
                mapping
                    .map(|mapping| mapping.byte_order.label().into())
                    .unwrap_or_default(),
            ),
        ),
        Row::new("Signed", Value::Bool(signal.signed)),
        Row::new("Factor", Value::Text(num(signal.factor))),
        Row::new("Offset", Value::Text(num(signal.offset))),
        Row::new(
            "Range",
            match (signal.min, signal.max) {
                (None, None) => Value::Text("not specified".into()),
                (min, max) => Value::Text(format!(
                    "{}{} … {}{}",
                    if min.is_none() || signal.min_open {
                        "("
                    } else {
                        "["
                    },
                    min.map(num).unwrap_or_else(|| "-INF".into()),
                    max.map(num).unwrap_or_else(|| "INF".into()),
                    if max.is_none() || signal.max_open {
                        ")"
                    } else {
                        "]"
                    }
                )),
            },
        ),
        Row::new("Unit", unit_ref(project, signal.unit.as_deref())),
        Row::new(
            "Compu method",
            signal
                .compu_method
                .and_then(|id| {
                    project
                        .comm
                        .compu_methods
                        .iter()
                        .find(|method| method.id == id)
                })
                .map(|method| Value::Ref {
                    label: method.name.clone(),
                    target: Key::new(Kind::CompuMethod, method.id),
                })
                .unwrap_or(Value::Empty),
        ),
    ];
    if let Some(row) = values_row(&signal.values) {
        encoding_rows.push(row);
    }
    let encoding = Group::new("Physical / Encoding", encoding_rows);

    let mut generated = vec![Row::new(
        "Status",
        Value::Text(signal_map_status(project, id.get()).label().into()),
    )];
    if signal.duplicate_of.is_some() {
        generated.push(Row::new(
            "Duplicate of",
            Value::Text("same signal name appears twice in the matrix".into()),
        ));
    }

    vec![
        general,
        location,
        encoding,
        Group::new("Generated Mapping", generated),
    ]
}

fn num(value: f64) -> String {
    if value == value.trunc() && value.abs() < 1e15 {
        format!("{}", value as i64)
    } else {
        format!("{value}")
    }
}

fn pdu_properties(project: &Project, id: PduId) -> Vec<Group> {
    let Some(pdu) = project.comm.pdu(id) else {
        return vec![];
    };
    let frame = project
        .comm
        .carrying_frame(id)
        .and_then(|f| project.comm.frame(f));
    let container = project
        .comm
        .pdu_container(id)
        .and_then(|c| project.comm.pdu(c));
    let mut mapping = vec![
        Row::new(
            "Kind",
            Value::Text(match pdu.kind {
                PduKind::Signal => "Signal PDU".into(),
                PduKind::Container => "Container PDU".into(),
                PduKind::Multiplexed => "Multiplexed PDU".into(),
                PduKind::Secured => "Secured PDU".into(),
            }),
        ),
        Row::new(
            "Frame",
            frame
                .map(|f| Value::Ref {
                    label: f.name.clone(),
                    target: Key::new(Kind::Frame, f.id),
                })
                .unwrap_or(Value::Empty),
        ),
    ];
    if let Some(container) = container {
        mapping.push(Row::new(
            "Contained in",
            Value::Ref {
                label: container.name.clone(),
                target: Key::new(Kind::Pdu, container.id),
            },
        ));
    }
    if let Some(parent) = project
        .comm
        .multiplexed_parent(id)
        .and_then(|parent| project.comm.pdu(parent))
    {
        mapping.push(Row::new(
            "Multiplexed part of",
            Value::Ref {
                label: parent.name.clone(),
                target: Key::new(Kind::Pdu, parent.id),
            },
        ));
    }
    if let Some(secured) = project
        .comm
        .secured_parent(id)
        .and_then(|secured| project.comm.pdu(secured))
    {
        mapping.push(Row::new(
            "Secured payload of",
            Value::Ref {
                label: secured.name.clone(),
                target: Key::new(Kind::Pdu, secured.id),
            },
        ));
    }
    if pdu.kind == PduKind::Secured
        && let Some(payload) = project
            .comm
            .secured_payload(id)
            .and_then(|payload| project.comm.pdu(payload))
    {
        mapping.push(Row::new(
            "Payload",
            Value::Ref {
                label: payload.name.clone(),
                target: Key::new(Kind::Pdu, payload.id),
            },
        ));
    }
    if pdu.kind == PduKind::Container {
        mapping.push(Row::new(
            "Header type",
            Value::Text(match pdu.header_type {
                ContainerHeaderType::Short => "Short header".into(),
                ContainerHeaderType::Long => "Long header".into(),
                ContainerHeaderType::None => "No header".into(),
            }),
        ));
    }
    if pdu.kind == PduKind::Multiplexed
        && let Some(selector) = &pdu.selector
    {
        mapping.push(Row::new(
            "Selector",
            Value::Text(format!(
                "bits {}..{} / {}",
                selector.start_bit,
                selector.start_bit + selector.length,
                selector.byte_order.label()
            )),
        ));
        mapping.push(Row::new(
            "Selector signal",
            selector
                .signal
                .and_then(|id| project.comm.signal(id))
                .map(|signal| Value::Ref {
                    label: signal.name.clone(),
                    target: Key::new(Kind::Signal, signal.id),
                })
                .unwrap_or(Value::Empty),
        ));
    }
    mapping.extend([
        Row::new(
            "Signals",
            Value::Text(project.comm.pdu_signal_ids(id).len().to_string()),
        ),
        Row::new(
            "Source",
            source_path(project, Key::new(Kind::Pdu, id), &pdu.name),
        ),
    ]);

    let mut groups = vec![
        Group::new(
            "General",
            vec![
                Row::new("Name", Value::Text(pdu.name.clone())),
                Row::new("Length", Value::Text(format!("{} bytes", pdu.length))),
                Row::new("Senders", ecu_refs(project, &project.comm.pdu_senders(id))),
                Row::new(
                    "Receivers",
                    ecu_refs(project, &project.comm.pdu_receivers(id)),
                ),
            ],
        ),
        Group::new("Mapping", mapping),
    ];

    if pdu.kind == PduKind::Container {
        groups.push(Group::new(
            "Contained PDUs",
            project
                .comm
                .container_pdus(id)
                .into_iter()
                .map(|child| {
                    Row::new(
                        "",
                        Value::Ref {
                            label: child.name.clone(),
                            target: Key::new(Kind::Pdu, child.id),
                        },
                    )
                })
                .collect(),
        ));
    }
    if pdu.kind == PduKind::Multiplexed {
        groups.push(Group::new(
            "Multiplexed parts",
            project
                .comm
                .multiplexed_parts(id)
                .into_iter()
                .filter_map(|part| {
                    project.comm.pdu(part.part).map(|child| {
                        let label = match part.selector_code {
                            Some(code) => format!(
                                "{} · m{code}{}",
                                child.name,
                                if part.initial { " · initial" } else { "" }
                            ),
                            None => format!("{} · static", child.name),
                        };
                        Row::new(
                            "",
                            Value::Ref {
                                label,
                                target: Key::new(Kind::Pdu, child.id),
                            },
                        )
                    })
                })
                .collect(),
        ));
    }
    if pdu.kind == PduKind::Secured {
        if let Some(secured) = &pdu.secured {
            let text = |value: Option<u64>| {
                value
                    .map(|value| Value::Text(value.to_string()))
                    .unwrap_or(Value::Empty)
            };
            let mut rows = vec![
                Row::new(
                    "Form",
                    Value::Text(if secured.use_as_cryptographic_ipdu {
                        "Separate authenticator message".into()
                    } else {
                        "Payload and authenticator in one message".into()
                    }),
                ),
                Row::new(
                    "Secured header",
                    Value::Text(match secured.use_secured_pdu_header {
                        crate::model::SecuredPduHeader::NoHeader => "No header".into(),
                        crate::model::SecuredPduHeader::Header08 => "8-bit header".into(),
                        crate::model::SecuredPduHeader::Header16 => "16-bit header".into(),
                        crate::model::SecuredPduHeader::Header32 => "32-bit header".into(),
                    }),
                ),
                Row::new(
                    "Dynamic runtime length",
                    Value::Text(if secured.dynamic_runtime_length_handling {
                        "Yes".into()
                    } else {
                        "No".into()
                    }),
                ),
                Row::new("Data ID", text(secured.data_id)),
                Row::new("Freshness value ID", text(secured.freshness_value_id)),
            ];
            if let Some(props) = secured
                .authentication_props
                .and_then(|props| project.comm.secure_authentication(props))
            {
                rows.push(Row::new(
                    "Authentication props",
                    Value::Text(match props.auth_info_tx_length {
                        Some(length) => format!("{} · {} bytes", props.name, length),
                        None => props.name.clone(),
                    }),
                ));
            }
            if let Some(props) = secured
                .freshness_props
                .and_then(|props| project.comm.secure_freshness(props))
            {
                rows.push(Row::new(
                    "Freshness props",
                    Value::Text(match props.freshness_value_length {
                        Some(length) => format!("{} · {} bits", props.name, length),
                        None => props.name.clone(),
                    }),
                ));
            }
            groups.push(Group::new("Security", rows));
        }
    }
    groups.push(Group::new(
        "Signals",
        project
            .comm
            .pdu_signal_ids(id)
            .iter()
            .filter_map(|id| project.comm.signal(*id))
            .map(|signal| {
                Row::new(
                    "",
                    Value::Ref {
                        label: signal.name.clone(),
                        target: Key::new(Kind::Signal, signal.id),
                    },
                )
            })
            .collect(),
    ));
    groups
}

fn frame_properties(project: &Project, id: FrameId) -> Vec<Group> {
    let Some(frame) = project.comm.frame(id) else {
        return vec![];
    };
    let mut general = vec![Row::new("Name", Value::Text(frame.name.clone()))];
    let ethernet_type = frame
        .ethernet
        .as_ref()
        .map(|ethernet| ethernet.frame_type.clone())
        .or_else(|| {
            project
                .comm
                .network(frame.network)
                .filter(|network| network.medium.eq_ignore_ascii_case("Ethernet"))
                .map(|_| "IEEE802.3".to_string())
        });
    if let Some(frame_type) = ethernet_type {
        general.push(Row::new(
            "Ethernet frame kind",
            Value::Text(if frame_type.is_empty() {
                "IEEE802.3".into()
            } else {
                frame_type.clone()
            }),
        ));
        if frame_type == "IEEE1722"
            && let Some(ethernet) = &frame.ethernet
        {
            general.push(Row::new(
                "Relative presentation time",
                ethernet
                    .relative_representation_time
                    .map(|value| Value::Text(format!("{value} s")))
                    .unwrap_or(Value::Empty),
            ));
            general.push(Row::new(
                "Stream identifier",
                ethernet
                    .stream_identifier
                    .map(|value| Value::Text(value.to_string()))
                    .unwrap_or(Value::Empty),
            ));
            general.push(Row::new(
                "Sub-type",
                ethernet
                    .sub_type
                    .map(|value| Value::Text(value.to_string()))
                    .unwrap_or(Value::Empty),
            ));
            general.push(Row::new(
                "IEEE 1722 version",
                ethernet
                    .version
                    .map(|value| Value::Text(value.to_string()))
                    .unwrap_or(Value::Empty),
            ));
        }
    } else {
        general.push(Row::new(
            "CAN-ID",
            Value::Text(format!("0x{:X}", frame.can_id)),
        ));
        general.push(Row::new(
            "Addressing mode",
            Value::Text(if frame.extended {
                "Extended (29-bit)".into()
            } else {
                "Standard (11-bit)".into()
            }),
        ));
        general.push(Row::new(
            "CAN FD",
            Value::Text(if frame.can_fd { "yes (frame)" } else { "no" }.into()),
        ));
    }
    general.push(Row::new(
        "Senders",
        ecu_refs(project, &project.comm.frame_senders(id)),
    ));
    general.push(Row::new(
        "Receivers",
        ecu_refs(project, &project.comm.frame_receivers(id)),
    ));
    general.extend([
        Row::new("Length", Value::Text(format!("{} bytes", frame.length))),
        Row::new(
            "Cycle",
            frame
                .cycle_ms
                .map(|c| Value::Text(format!("{c} ms")))
                .unwrap_or(Value::Empty),
        ),
        Row::new(
            "Network",
            project
                .comm
                .network(frame.network)
                .map(|n| Value::Ref {
                    label: n.name.clone(),
                    target: Key::new(Kind::Network, n.id),
                })
                .unwrap_or(Value::Empty),
        ),
        Row::new(
            "PDU",
            project
                .comm
                .frame_pdu_id(id)
                .and_then(|pdu| project.comm.pdu(pdu))
                .map(|p| Value::Ref {
                    label: p.name.clone(),
                    target: Key::new(Kind::Pdu, p.id),
                })
                .unwrap_or(Value::Empty),
        ),
        Row::new(
            "PDU start",
            project
                .comm
                .frame_pdu_mapping(id)
                .map(|mapping| Value::Text(format!("{} bit", mapping.start_position)))
                .unwrap_or(Value::Empty),
        ),
        Row::new(
            "PDU byte order",
            project
                .comm
                .frame_pdu_mapping(id)
                .map(|mapping| Value::Text(mapping.byte_order.label().into()))
                .unwrap_or(Value::Empty),
        ),
    ]);
    vec![Group::new("General", general)]
}

fn ecu_properties(project: &Project, id: EcuId) -> Vec<Group> {
    let Some(ecu) = project.comm.ecu(id) else {
        return vec![];
    };
    let sent = project
        .comm
        .pdus
        .iter()
        .filter(|p| project.comm.pdu_relation_senders(p.id).contains(&id))
        .count();
    let received = project
        .comm
        .pdus
        .iter()
        .filter(|p| project.comm.pdu_relation_receivers(p.id).contains(&id))
        .count();
    let on_ethernet = project.comm.networks_of_ecu(ecu.id).iter().any(|id| {
        project
            .comm
            .network(*id)
            .is_some_and(|network| network.medium.eq_ignore_ascii_case("Ethernet"))
    });
    let mut rows = vec![
        Row::new("Name", Value::Text(ecu.name.clone())),
        Row::new(
            "Networks",
            refs_value(
                project
                    .comm
                    .networks_of_ecu(ecu.id)
                    .iter()
                    .filter_map(|id| project.comm.network(*id))
                    .map(|network| (network.name.clone(), Key::new(Kind::Network, network.id)))
                    .collect(),
            ),
        ),
        Row::new("Sent PDUs", Value::Text(sent.to_string())),
        Row::new("Received PDUs", Value::Text(received.to_string())),
        Row::new("In export", Value::Bool(project.export_ecus.contains(&id))),
    ];
    if let Some(mac) = &ecu.ethernet_mac {
        rows.push(Row::new("Ethernet MAC", Value::Text(mac.clone())));
    } else if on_ethernet {
        rows.push(
            Row::new("Ethernet MAC", Value::Empty)
                .tip("Set a unicast MAC address in the ECU editor."),
        );
    }
    let query = AutosarModel::build(&project.comm, &project.model);
    let signals = query.get_signals_by_ecu(id);
    let sent = signals
        .iter()
        .filter(|signal| {
            matches!(
                signal.direction,
                super::query::SignalDirection::Sender | super::query::SignalDirection::Both
            )
        })
        .count();
    let received = signals
        .iter()
        .filter(|signal| {
            matches!(
                signal.direction,
                super::query::SignalDirection::Receiver | super::query::SignalDirection::Both
            )
        })
        .count();
    rows.push(Row::new("Signals sent", Value::Text(sent.to_string())));
    rows.push(Row::new(
        "Signals received",
        Value::Text(received.to_string()),
    ));
    vec![Group::new("General", rows)]
}

fn network_properties(project: &Project, id: NetworkId) -> Vec<Group> {
    let Some(network) = project.comm.network(id) else {
        return vec![];
    };
    let mut rows = vec![
        Row::new("Name", Value::Text(network.name.clone())),
        Row::new("Medium", Value::Text(network.medium.clone())),
    ];
    if network.medium.eq_ignore_ascii_case("CAN") {
        if let Some(rate) = cluster_rate(&network.cluster) {
            rows.push(Row::new("Nominal bit rate", Value::Text(bit_rate(rate))));
        }
        rows.push(Row::new("Supports CAN FD", Value::Bool(network.can_fd)));
        if network.can_fd {
            rows.push(Row::new(
                "Data bit rate",
                network
                    .data_rate
                    .map(|rate| Value::Text(bit_rate(rate)))
                    .unwrap_or(Value::Empty),
            ));
        }
    } else {
        if let Some(rate) = cluster_rate(&network.cluster) {
            rows.push(Row::new("Link speed", Value::Text(bit_rate(rate))));
        }
        rows.push(Row::new(
            "VLANs",
            Value::Text(if network.vlans.is_empty() {
                "Untagged".into()
            } else {
                network
                    .vlans
                    .iter()
                    .map(u16::to_string)
                    .collect::<Vec<_>>()
                    .join(", ")
            }),
        ));
        rows.push(Row::new(
            "Physical layer",
            network
                .physical_layer
                .map(|layer| Value::Text(layer.label().into()))
                .unwrap_or(Value::Empty),
        ));
    }
    rows.push(Row::new(
        "ECUs",
        ecu_refs(project, &project.comm.ecus_of_network(id)),
    ));
    let query = AutosarModel::build(&project.comm, &project.model);
    let signals = query.get_physical_signals_by_network(id);
    let typed = signals
        .iter()
        .filter(|signal| signal.application_type.is_some())
        .count();
    rows.push(Row::new("Signals", Value::Text(signals.len().to_string())));
    rows.push(Row::new(
        "Signals with a data type",
        Value::Text(typed.to_string()),
    ));
    vec![Group::new("General", rows)]
}

fn cluster_rate(cluster: &str) -> Option<u64> {
    let mut words = cluster.split_whitespace();
    while let Some(word) = words.next() {
        if let Ok(rate) = word.trim_matches(',').parse::<u64>()
            && words.next().is_some_and(|unit| unit == "bit/s")
        {
            return Some(rate);
        }
    }
    None
}

fn bit_rate(rate: u64) -> String {
    if rate >= 1_000_000 {
        format!("{} Mbit/s", trim_number(rate as f64 / 1_000_000.0))
    } else if rate >= 1_000 {
        format!("{} kbit/s", trim_number(rate as f64 / 1_000.0))
    } else {
        format!("{rate} bit/s")
    }
}

fn group_properties(project: &Project, id: SignalGroupId) -> Vec<Group> {
    let Some(group) = project.comm.group(id) else {
        return vec![];
    };
    vec![
        Group::new(
            "General",
            vec![
                Row::new("Name", Value::Text(group.name.clone())),
                Row::new(
                    "Signals",
                    Value::Text(project.comm.group_members(group.id).len().to_string()),
                ),
                Row::new("Senders", {
                    let refs: Vec<(String, Key)> = project
                        .comm
                        .group_relation_senders(group.id)
                        .iter()
                        .filter_map(|id| project.comm.ecu(*id))
                        .map(|ecu| (ecu.name.clone(), Key::new(Kind::Ecu, ecu.id)))
                        .collect();
                    if refs.is_empty() {
                        Value::Empty
                    } else {
                        Value::Refs(refs)
                    }
                }),
                Row::new(
                    "Source",
                    source_path(project, Key::new(Kind::SignalGroup, id), &group.name),
                ),
            ],
        ),
        Group::new(
            "Members",
            project
                .comm
                .group_members(group.id)
                .into_iter()
                .filter_map(|id| project.comm.signal(id))
                .map(|signal| {
                    Row::new(
                        "",
                        Value::Ref {
                            label: signal.name.clone(),
                            target: Key::new(Kind::Signal, signal.id),
                        },
                    )
                })
                .collect(),
        ),
    ]
}

fn interface_properties(project: &Project, id: InterfaceId) -> Vec<Group> {
    let Some(interface) = project.model.interface(id) else {
        return vec![];
    };
    vec![
        Group::new(
            "General",
            vec![
                Row::new("Name", Value::Text(interface.name.clone())),
                Row::new("Kind", Value::Text("Sender-Receiver".into())),
                Row::new(
                    "Data elements",
                    Value::Text(interface.elements.len().to_string()),
                ),
            ],
        ),
        Group::new(
            "Package",
            vec![Row::new("Path", Value::Text(interface.package.clone()))],
        ),
        Group::new(
            "Generation",
            vec![Row::new("Rule", Value::Text(interface.source.clone()))],
        ),
        Group::new(
            "Validation",
            vec![Row::new(
                "Status",
                Value::Text(interface_status(project, interface).label().into()),
            )],
        ),
        Group::new(
            "Data Elements",
            interface
                .elements
                .iter()
                .filter_map(|e| project.model.element(*e))
                .map(|e| {
                    Row::new(
                        "",
                        Value::Ref {
                            label: e.name.clone(),
                            target: Key::new(Kind::DataElement, e.id),
                        },
                    )
                })
                .collect(),
        ),
    ]
}

fn element_properties(project: &Project, id: DataElementId) -> Vec<Group> {
    let Some(element) = project.model.element(id) else {
        return vec![];
    };
    let (status, issue) = element_status(project, element);
    let comment = element
        .note
        .clone()
        .unwrap_or_else(|| "Created by the mapping rules.".into());

    vec![
        Group::new(
            "General",
            vec![
                Row::new("Name", Value::Text(element.name.clone()))
                    .field(Field::ElementName(id.get()))
                    .tip("Renaming keeps the link to the source signal."),
                Row::new("Access mode", Value::Text(element.access.clone())),
            ],
        ),
        Group::new(
            "Interface",
            vec![Row::new(
                "Owner",
                project
                    .model
                    .interface(element.interface_id)
                    .map(|i| Value::Ref {
                        label: i.name.clone(),
                        target: Key::new(Kind::Interface, i.id),
                    })
                    .unwrap_or(Value::Empty),
            )],
        ),
        Group::new(
            "Data Type",
            vec![
                Row::new(
                    "Type",
                    element
                        .data_type
                        .and_then(|t| project.model.data_type(t))
                        .map(|t| Value::Ref {
                            label: t.name.clone(),
                            target: Key::new(Kind::DataType, t.id),
                        })
                        .unwrap_or(Value::Empty),
                )
                .field(Field::ElementType(id.get()))
                .tip("Choose among the data types already in the model."),
                Row::new(
                    "Needs review",
                    Value::Bool(
                        element
                            .data_type
                            .and_then(|t| project.model.data_type(t))
                            .is_some_and(|t| t.needs_review),
                    ),
                ),
            ],
        ),
        Group::new(
            "Source Traceability",
            vec![Row::new(
                "Signal",
                element
                    .source_signal
                    .and_then(|s| project.comm.signal(s))
                    .map(|s| Value::Ref {
                        label: s.name.clone(),
                        target: Key::new(Kind::Signal, s.id),
                    })
                    .unwrap_or(Value::Empty),
            )],
        ),
        Group::new(
            "Generation Status",
            vec![
                Row::new("Status", Value::Text(status.label().into())),
                Row::new("Note", Value::Text(comment)).field(Field::ElementComment(id.get())),
            ],
        ),
        Group::new(
            "Validation",
            vec![Row::new("Result", Value::Text(issue.label().into()))],
        ),
    ]
}

fn type_properties(project: &Project, id: DataTypeId) -> Vec<Group> {
    let Some(data_type) = project.model.data_type(id) else {
        return vec![];
    };
    let used_by: Vec<&DataElement> = project
        .model
        .elements
        .iter()
        .filter(|e| e.data_type == Some(id))
        .collect();
    let mut general = vec![
        Row::new("Name", Value::Text(data_type.name.clone())),
        Row::new("Category", Value::Text(data_type.category.label().into())),
        Row::new("Base type", Value::Text(data_type.impl_type.clone())),
        Row::new("Size", Value::Text(format!("{} bit", data_type.size_bits))),
        Row::new("Unit", unit_ref(project, data_type.unit.as_deref())),
        Row::new(
            "Compu method",
            data_type
                .compu_method
                .and_then(|id| {
                    project
                        .comm
                        .compu_methods
                        .iter()
                        .find(|method| method.id == id)
                })
                .map(|method| Value::Ref {
                    label: method.name.clone(),
                    target: Key::new(Kind::CompuMethod, method.id),
                })
                .unwrap_or(Value::Empty),
        ),
        Row::new(
            "Scaling",
            match (data_type.factor, data_type.offset) {
                (None, None) => Value::Text("raw value, no scaling".into()),
                (factor, offset) => Value::Text(format!(
                    "factor {}, offset {}",
                    trim_number(factor.unwrap_or(1.0)),
                    trim_number(offset.unwrap_or(0.0))
                )),
            },
        ),
        Row::new(
            "Written as",
            Value::Text(data_type.export_form().label().into()),
        )
        .tip("Only an application type needs a DATA-TYPE-MAP in the exported file."),
    ];
    if let Some(row) = values_row(&data_type.values) {
        general.push(row);
    }
    let mut derived_ids: Vec<IsignalId> = vec![];
    for element in &used_by {
        if let Some(signal) = element.source_signal
            && !derived_ids.contains(&signal)
        {
            derived_ids.push(signal);
        }
    }
    let derived = Group::new(
        "Derived From",
        derived_ids
            .iter()
            .filter_map(|id| project.comm.signal(*id))
            .map(|signal| {
                Row::new(
                    "",
                    Value::Ref {
                        label: signal.name.clone(),
                        target: Key::new(Kind::Signal, signal.id),
                    },
                )
            })
            .collect(),
    );
    let mut groups = vec![Group::new("General", general)];
    if !derived_ids.is_empty() {
        groups.push(derived);
    }
    groups.push(Group::new("Validation", {
        let mut rows = vec![
            Row::new(
                "Status",
                Value::Text(if data_type.needs_review {
                    Issue::Warning.label().into()
                } else {
                    Issue::Ok.label().into()
                }),
            ),
            Row::new(
                "Used by",
                if used_by.is_empty() {
                    Value::Text("none".into())
                } else {
                    Value::Refs(
                        used_by
                            .iter()
                            .map(|element| {
                                (
                                    element.name.clone(),
                                    Key::new(Kind::DataElement, element.id),
                                )
                            })
                            .collect(),
                    )
                },
            ),
        ];
        if project
            .confirmed_types
            .iter()
            .any(|name| *name == data_type.name)
        {
            rows.push(
                Row::new("Confirmed by you", Value::Bool(true))
                    .tip("Generation keeps this flag cleared; clear it from the row menu."),
            );
        }
        rows
    }));
    groups
}

fn base_type_properties(project: &Project, id: BaseTypeId) -> Vec<Group> {
    let Some(base) = project.comm.base_type(id) else {
        return vec![];
    };
    let used_by: Vec<(String, Key)> = project
        .comm
        .signals
        .iter()
        .filter(|signal| signal.base_type == Some(id))
        .map(|signal| (signal.name.clone(), Key::new(Kind::Signal, signal.id)))
        .collect();
    vec![Group::new(
        "General",
        vec![
            Row::new("Short name", Value::Text(base.name.clone())),
            Row::new("Size", Value::Text(format!("{} bits", base.size))),
            Row::new("Encoding", Value::Text(base.encoding.clone())),
            Row::new(
                "Platform type",
                base.platform_name()
                    .map(Value::Text)
                    .unwrap_or(Value::Empty),
            ),
            Row::new(
                "Used by",
                if used_by.is_empty() {
                    Value::Text("none".into())
                } else {
                    Value::Refs(used_by)
                },
            ),
        ],
    )]
}

fn unit_properties(project: &Project, id: UnitId) -> Vec<Group> {
    let Some(unit) = project.comm.units.iter().find(|unit| unit.id == id) else {
        return vec![];
    };
    let used_by: Vec<(String, Key)> = project
        .comm
        .compu_methods
        .iter()
        .filter(|method| method.unit == Some(id))
        .map(|method| (method.name.clone(), Key::new(Kind::CompuMethod, method.id)))
        .collect();
    vec![Group::new(
        "General",
        vec![
            Row::new("Short name", Value::Text(unit.short_name.clone())),
            Row::new("Long name", Value::Text(unit.long_name.clone())),
            Row::new("Display name", Value::Text(unit.display_name.clone())),
            Row::new(
                "Factor SI → unit",
                Value::Text(trim_number(unit.factor_si_to_unit)),
            ),
            Row::new(
                "Offset SI → unit",
                Value::Text(trim_number(unit.offset_si_to_unit)),
            ),
            Row::new(
                "Used by",
                if used_by.is_empty() {
                    Value::Text("none".into())
                } else {
                    Value::Refs(used_by)
                },
            ),
        ],
    )]
}

fn compu_method_properties(project: &Project, id: CompuMethodId) -> Vec<Group> {
    let Some(method) = project
        .comm
        .compu_methods
        .iter()
        .find(|method| method.id == id)
    else {
        return vec![];
    };
    let mut general = vec![
        Row::new("Name", Value::Text(method.name.clone())),
        Row::new("Category", Value::Text(method.category.label().into())),
        Row::new(
            "Unit",
            method
                .unit
                .and_then(|unit| project.comm.units.iter().find(|item| item.id == unit))
                .map(|unit| Value::Ref {
                    label: unit.display_name.clone(),
                    target: Key::new(Kind::Unit, unit.id),
                })
                .unwrap_or(Value::Empty),
        ),
        Row::new("Factor", Value::Text(trim_number(method.factor))),
        Row::new("Offset", Value::Text(trim_number(method.offset))),
    ];
    if let Some(row) = values_row(&method.values) {
        general.push(row);
    }
    general.push(Row::new("Used by", {
        let used: Vec<(String, Key)> = project
            .comm
            .signals
            .iter()
            .filter(|signal| signal.compu_method == Some(id))
            .map(|signal| (signal.name.clone(), Key::new(Kind::Signal, signal.id)))
            .collect();
        if used.is_empty() {
            Value::Text("none".into())
        } else {
            Value::Refs(used)
        }
    }));
    vec![Group::new("General", general)]
}

fn rules_properties(project: &Project) -> Vec<Group> {
    let rules = &project.rules;
    let excluded: Vec<(String, Key)> = rules
        .excluded_pdus
        .iter()
        .filter_map(|id| project.comm.pdu(*id))
        .map(|pdu| (pdu.name.clone(), Key::new(Kind::Pdu, pdu.id)))
        .collect();
    vec![
        Group::new(
            "Grouping",
            vec![
                Row::new("Strategy", Value::Text(describe_grouping(rules.grouping))),
                Row::new(
                    "Interface prefix",
                    Value::Text(rules.interface_prefix.clone()),
                ),
                Row::new("Package", Value::Text(rules.package.clone())),
            ],
        ),
        Group::new(
            "Naming",
            vec![Row::new(
                "Data element name",
                Value::Text(describe_naming(rules.naming)),
            )],
        ),
        Group::new(
            "Type mapping",
            vec![
                Row::new(
                    "Strategy",
                    Value::Text(describe_type_mapping(rules.type_mapping)),
                ),
                Row::new(
                    "Skip duplicate signals",
                    Value::Bool(rules.skip_duplicate_signals),
                ),
                Row::new(
                    "Preserve signal width",
                    Value::Bool(rules.preserve_signal_width),
                ),
            ],
        ),
        Group::new(
            "Signal selection",
            vec![Row::new(
                "Excluded PDUs",
                if excluded.is_empty() {
                    Value::Text("none — every PDU is used".into())
                } else {
                    Value::Refs(excluded)
                },
            )],
        ),
    ]
}
