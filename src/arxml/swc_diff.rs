//! Compare the generated model's ECU port map with the SWC ARXML that
//! System Composer / Simulink exports, so a port or binding that drifted on
//! the architecture side is visible next to the matrix.
//!
//! The model side is the export plan's ECU port map: the Send (Tx) / Receive
//! (Rx) interfaces and the Server (provides) / Client (requires) services each
//! selected ECU needs. The file side is the software components and their
//! ports. Ports are matched by direction and interface name; data elements
//! and operations are compared when the file also defines the interfaces.
//! Nothing is merged back: this is a read-only check like the interface drift.

use std::collections::{BTreeMap, BTreeSet};

use roxmltree::{Document, Node};
use serde::Serialize;

use crate::model::Project;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum PortStatus {
    Match,
    Changed,
    MissingInFile,
    OnlyInFile,
}

impl PortStatus {
    fn rank(self) -> u8 {
        match self {
            Self::Changed => 0,
            Self::MissingInFile => 1,
            Self::OnlyInFile => 2,
            Self::Match => 3,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub enum PortDirection {
    Tx,
    Rx,
    Server,
    Client,
}

impl PortDirection {
    fn label(self) -> &'static str {
        match self {
            Self::Tx => "Tx",
            Self::Rx => "Rx",
            Self::Server => "Server",
            Self::Client => "Client",
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct SwcPortDiff {
    pub ecu: String,
    pub direction: String,
    pub interface: String,
    pub status: PortStatus,
    pub detail: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct SwcDiff {
    pub file_name: String,
    /// Ports the export scope expects across the selected ECUs.
    pub model_ports: usize,
    /// Ports with a resolvable interface found in the file.
    pub file_ports: usize,
    pub matching: usize,
    pub changed: usize,
    /// Expected ports the file does not carry.
    pub missing: usize,
    /// File ports the export scope does not expect.
    pub extra: usize,
    /// Ports whose interface is defined neither in the file nor in the model,
    /// so their direction could not be decided. They are counted, not judged.
    pub unresolved: usize,
    pub entries: Vec<SwcPortDiff>,
}

/// One port of one component in the file.
#[derive(Clone, Debug)]
struct FilePort {
    direction: PortDirection,
    /// Data element or operation names, when the file defines the interface.
    members: Option<BTreeSet<String>>,
}

#[derive(Clone, Debug, Default)]
struct FileComponent {
    ports: BTreeMap<(PortDirection, String), FilePort>,
    /// Ports whose interface kind could not be decided, so they take no part
    /// in the comparison.
    unresolved: usize,
}

/// One port the export scope expects for one ECU.
#[derive(Clone, Debug)]
struct ExpectedPort {
    direction: PortDirection,
    interface: String,
    /// Data element or operation names from the generated model.
    members: BTreeSet<String>,
    noun: &'static str,
}

pub fn compare(text: &str, project: &Project, file_name: &str) -> Result<SwcDiff, String> {
    let document = Document::parse(text)
        .map_err(|error| format!("The component file is not valid XML: {error}"))?;
    let interfaces = interface_index(&document);
    let service_names: BTreeSet<String> = project
        .comm
        .someip_services
        .iter()
        .map(|service| service.name.clone())
        .collect();
    let sender_receiver_names: BTreeSet<String> = project
        .model
        .interfaces
        .iter()
        .map(|interface| interface.name.clone())
        .collect();
    let components = read_components(
        &document,
        &interfaces,
        &service_names,
        &sender_receiver_names,
    );
    if components.is_empty() {
        return Err(
            "The file has no APPLICATION-SW-COMPONENT-TYPE; choose the SWC ARXML that System Composer exported, not a matrix or interface file."
                .into(),
        );
    }

    let plan = crate::model::plan_export(project);
    let operations = service_operations(project);
    let mut entries = vec![];
    let mut model_ports = 0usize;
    let mut file_ports = 0usize;
    let mut unresolved = 0usize;
    for component in components.values() {
        file_ports += component.ports.len();
        unresolved += component.unresolved;
    }

    let mut matched_components: BTreeSet<String> = BTreeSet::new();
    for ecu in &plan.ecus {
        let expected = expected_ports(ecu, &operations);
        model_ports += expected.len();
        let component = components.get(&ecu.name).or_else(|| {
            components
                .iter()
                .find(|(name, _)| name.eq_ignore_ascii_case(&ecu.name))
                .map(|(_, component)| component)
        });
        let Some(component) = component else {
            for port in &expected {
                entries.push(SwcPortDiff {
                    ecu: ecu.name.clone(),
                    direction: port.direction.label().into(),
                    interface: port.interface.clone(),
                    status: PortStatus::MissingInFile,
                    detail: Some(format!("Component {} is not in the file.", ecu.name)),
                });
            }
            continue;
        };
        matched_components.insert(ecu.name.clone());
        for port in &expected {
            match component
                .ports
                .get(&(port.direction, port.interface.clone()))
            {
                Some(file_port) => {
                    let status = match &file_port.members {
                        Some(file_members) if file_members != &port.members => PortStatus::Changed,
                        _ => PortStatus::Match,
                    };
                    let detail = match &file_port.members {
                        Some(file_members) if file_members != &port.members => {
                            member_detail(&port.members, file_members, port.noun)
                        }
                        _ => None,
                    };
                    entries.push(SwcPortDiff {
                        ecu: ecu.name.clone(),
                        direction: port.direction.label().into(),
                        interface: port.interface.clone(),
                        status,
                        detail,
                    });
                }
                None => entries.push(SwcPortDiff {
                    ecu: ecu.name.clone(),
                    direction: port.direction.label().into(),
                    interface: port.interface.clone(),
                    status: PortStatus::MissingInFile,
                    detail: Some(format!(
                        "{} port {} is not on component {}.",
                        port.direction.label(),
                        port.interface,
                        ecu.name
                    )),
                }),
            }
        }
        for ((direction, interface), _) in &component.ports {
            let expected = expected
                .iter()
                .any(|port| port.direction == *direction && port.interface == *interface);
            if !expected {
                entries.push(SwcPortDiff {
                    ecu: ecu.name.clone(),
                    direction: direction.label().into(),
                    interface: interface.clone(),
                    status: PortStatus::OnlyInFile,
                    detail: Some(format!(
                        "The port is not part of the matrix export scope for {}.",
                        ecu.name
                    )),
                });
            }
        }
    }
    for name in components.keys() {
        if !matched_components.contains(name) {
            entries.push(SwcPortDiff {
                ecu: name.clone(),
                direction: "—".into(),
                interface: "—".into(),
                status: PortStatus::OnlyInFile,
                detail: Some("The component matches no ECU in the current export scope.".into()),
            });
        }
    }

    entries.sort_by(|left, right| {
        left.status
            .rank()
            .cmp(&right.status.rank())
            .then_with(|| left.ecu.cmp(&right.ecu))
            .then_with(|| left.direction.cmp(&right.direction))
            .then_with(|| left.interface.cmp(&right.interface))
    });
    let count = |wanted: PortStatus| {
        entries
            .iter()
            .filter(|entry| entry.status == wanted)
            .count()
    };
    Ok(SwcDiff {
        file_name: file_name.to_string(),
        model_ports,
        file_ports,
        matching: count(PortStatus::Match),
        changed: count(PortStatus::Changed),
        missing: count(PortStatus::MissingInFile),
        extra: count(PortStatus::OnlyInFile),
        unresolved,
        entries,
    })
}

fn expected_ports(
    ecu: &crate::model::ExportEcuPorts,
    operations: &BTreeMap<String, BTreeSet<String>>,
) -> Vec<ExpectedPort> {
    let mut out = sender_receiver_ports(&ecu.sent, PortDirection::Tx);
    out.extend(sender_receiver_ports(&ecu.received, PortDirection::Rx));
    out.extend(service_ports(
        &ecu.provided_services,
        PortDirection::Server,
        operations,
    ));
    out.extend(service_ports(
        &ecu.required_services,
        PortDirection::Client,
        operations,
    ));
    out
}

fn sender_receiver_ports(
    ports: &[crate::model::ExportPort],
    direction: PortDirection,
) -> Vec<ExpectedPort> {
    ports
        .iter()
        .map(|port| ExpectedPort {
            direction,
            interface: port.name.clone(),
            members: port.elements.iter().cloned().collect(),
            noun: "elements",
        })
        .collect()
}

fn service_ports(
    ports: &[crate::model::ExportServicePort],
    direction: PortDirection,
    operations: &BTreeMap<String, BTreeSet<String>>,
) -> Vec<ExpectedPort> {
    ports
        .iter()
        .map(|port| ExpectedPort {
            direction,
            interface: port.name.clone(),
            members: operations.get(&port.name).cloned().unwrap_or_default(),
            noun: "operations",
        })
        .collect()
}

/// Operation names per SOME/IP service, using the names the exporter writes:
/// methods keep their name, field accessors become `Get`/`Set` plus the field.
fn service_operations(project: &Project) -> BTreeMap<String, BTreeSet<String>> {
    project
        .comm
        .someip_services
        .iter()
        .map(|service| {
            let mut operations = BTreeSet::new();
            for method in &service.methods {
                operations.insert(method.name.clone());
            }
            for field in &service.fields {
                if field.getter_id.is_some() {
                    operations.insert(format!("Get{}", field.name));
                }
                if field.setter_id.is_some() {
                    operations.insert(format!("Set{}", field.name));
                }
            }
            (service.name.clone(), operations)
        })
        .collect()
}

fn member_detail(model: &BTreeSet<String>, file: &BTreeSet<String>, noun: &str) -> Option<String> {
    let missing: Vec<&String> = model.difference(file).collect();
    let extra: Vec<&String> = file.difference(model).collect();
    if missing.is_empty() && extra.is_empty() {
        return None;
    }
    let mut parts = vec![];
    if !missing.is_empty() {
        parts.push(format!("not in the file: {}", join(&missing)));
    }
    if !extra.is_empty() {
        parts.push(format!("only in the file: {}", join(&extra)));
    }
    Some(format!("{noun} {}", parts.join("; ")))
}

fn join(names: &[&String]) -> String {
    names
        .iter()
        .map(|name| name.as_str())
        .collect::<Vec<_>>()
        .join(", ")
}

/// ARXML path of every interface in the file, so a port's `PORT-INTERFACE-TREF`
/// can be resolved inside the same document.
fn interface_index(document: &Document<'_>) -> BTreeMap<String, String> {
    let mut index = BTreeMap::new();
    for node in document
        .descendants()
        .filter(|node| node.is_element() && is_interface(node.tag_name().name()))
    {
        if let Some(path) = path_of(node) {
            index.insert(path, node.tag_name().name().to_string());
        }
    }
    index
}

fn is_interface(tag: &str) -> bool {
    tag == "SENDER-RECEIVER-INTERFACE" || tag == "CLIENT-SERVER-INTERFACE"
}

fn read_components(
    document: &Document<'_>,
    interfaces: &BTreeMap<String, String>,
    service_names: &BTreeSet<String>,
    sender_receiver_names: &BTreeSet<String>,
) -> BTreeMap<String, FileComponent> {
    let mut components = BTreeMap::new();
    for node in document
        .descendants()
        .filter(|node| node.is_element() && is_component(node.tag_name().name()))
    {
        let Some(name) = direct_short_name(node) else {
            continue;
        };
        let component: &mut FileComponent = components.entry(name.clone()).or_default();
        for port in node
            .descendants()
            .filter(|port| port.is_element() && is_port(port.tag_name().name()))
        {
            let Some(_port_name) = direct_short_name(port) else {
                continue;
            };
            let Some(interface_ref) = port
                .children()
                .find(|child| {
                    child.is_element()
                        && (child.has_tag_name("PORT-INTERFACE-TREF")
                            || child.has_tag_name("SERVICE-INTERFACE-TREF"))
                })
                .and_then(|child| child.text())
                .map(str::trim)
                .map(str::to_string)
            else {
                continue;
            };
            let interface = last_segment(&interface_ref);
            let Some(kind) = interface_kind(
                &interface_ref,
                interfaces,
                service_names,
                sender_receiver_names,
            ) else {
                component.unresolved += 1;
                continue;
            };
            let direction = match (is_provide_port(port.tag_name().name()), kind) {
                (true, InterfaceKind::SenderReceiver) => PortDirection::Tx,
                (false, InterfaceKind::SenderReceiver) => PortDirection::Rx,
                (true, InterfaceKind::ClientServer) => PortDirection::Server,
                (false, InterfaceKind::ClientServer) => PortDirection::Client,
            };
            let members = interfaces
                .get(&interface_ref)
                .and_then(|tag| interface_members(document, &interface_ref, tag));
            component
                .ports
                .insert((direction, interface), FilePort { direction, members });
        }
    }
    components
}

fn is_component(tag: &str) -> bool {
    tag == "APPLICATION-SW-COMPONENT-TYPE" || tag == "SENSOR-ACTUATOR-SW-COMPONENT-TYPE"
}

fn is_port(tag: &str) -> bool {
    tag == "P-PORT-PROTOTYPE" || tag == "R-PORT-PROTOTYPE"
}

fn is_provide_port(tag: &str) -> bool {
    tag == "P-PORT-PROTOTYPE"
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum InterfaceKind {
    SenderReceiver,
    ClientServer,
}

fn interface_kind(
    reference: &str,
    interfaces: &BTreeMap<String, String>,
    service_names: &BTreeSet<String>,
    sender_receiver_names: &BTreeSet<String>,
) -> Option<InterfaceKind> {
    if let Some(tag) = interfaces.get(reference) {
        return match tag.as_str() {
            "SENDER-RECEIVER-INTERFACE" => Some(InterfaceKind::SenderReceiver),
            "CLIENT-SERVER-INTERFACE" => Some(InterfaceKind::ClientServer),
            _ => None,
        };
    }
    // A SWC file exported without its interfaces still names the interface in
    // the reference; the generated model says which kind that name is.
    let name = last_segment(reference);
    if service_names.contains(&name) {
        return Some(InterfaceKind::ClientServer);
    }
    if sender_receiver_names.contains(&name) {
        return Some(InterfaceKind::SenderReceiver);
    }
    None
}

/// Data element or operation names of the referenced interface, read from the
/// same file. `None` when the file does not define the interface.
fn interface_members(
    document: &Document<'_>,
    reference: &str,
    tag: &str,
) -> Option<BTreeSet<String>> {
    let node = document.descendants().find(|node| {
        node.is_element() && node.has_tag_name(tag) && path_of(*node).as_deref() == Some(reference)
    })?;
    let member_tag = if tag == "CLIENT-SERVER-INTERFACE" {
        "CLIENT-SERVER-OPERATION"
    } else {
        "VARIABLE-DATA-PROTOTYPE"
    };
    Some(
        node.descendants()
            .filter(|child| child.is_element() && child.has_tag_name(member_tag))
            .filter_map(direct_short_name)
            .collect(),
    )
}

fn path_of(node: Node<'_, '_>) -> Option<String> {
    let mut segments = vec![];
    for ancestor in node.ancestors() {
        if !ancestor.is_element() {
            continue;
        }
        if let Some(name) = direct_short_name(ancestor) {
            segments.push(name);
        }
    }
    segments.reverse();
    (!segments.is_empty()).then(|| format!("/{}", segments.join("/")))
}

fn direct_short_name(node: Node<'_, '_>) -> Option<String> {
    node.children()
        .find(|child| child.is_element() && child.has_tag_name("SHORT-NAME"))
        .and_then(|child| child.text())
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(str::to_string)
}

fn last_segment(path: &str) -> String {
    path.trim()
        .rsplit('/')
        .next()
        .unwrap_or(path)
        .trim()
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{export, mock, model};
    use std::fmt::Write as _;

    fn project() -> model::Project {
        let mut project = mock::sample(Some("VehiclePlatform_Communication.arxml".into()));
        model::apply_generation(&mut project);
        project
    }

    fn service_operations(project: &model::Project) -> BTreeMap<String, BTreeSet<String>> {
        super::service_operations(project)
    }

    /// Render a minimal SWC ARXML from the model's own port map, optionally
    /// mutated, so the file side is under the test's control.
    fn swc_file(project: &model::Project, mutate: impl FnOnce(&mut String)) -> String {
        let plan = model::plan_export(project);
        let operations = service_operations(project);
        let mut interfaces = String::new();
        let mut services = String::new();
        let mut components = String::new();
        for ecu in &plan.ecus {
            let mut ports = String::new();
            for port in &ecu.sent {
                let _ = write!(
                    ports,
                    "<P-PORT-PROTOTYPE><SHORT-NAME>{}Tx</SHORT-NAME><PORT-INTERFACE-TREF DEST=\"SENDER-RECEIVER-INTERFACE\">/Pkg/Interfaces/{}</PORT-INTERFACE-TREF></P-PORT-PROTOTYPE>",
                    port.name, port.name
                );
                let _ = write!(
                    interfaces,
                    "<SENDER-RECEIVER-INTERFACE><SHORT-NAME>{}</SHORT-NAME><DATA-ELEMENTS>{}</DATA-ELEMENTS></SENDER-RECEIVER-INTERFACE>",
                    port.name,
                    port.elements
                        .iter()
                        .map(|element| format!(
                            "<VARIABLE-DATA-PROTOTYPE><SHORT-NAME>{element}</SHORT-NAME></VARIABLE-DATA-PROTOTYPE>"
                        ))
                        .collect::<Vec<_>>()
                        .join("")
                );
            }
            for port in &ecu.received {
                let _ = write!(
                    ports,
                    "<R-PORT-PROTOTYPE><SHORT-NAME>{}Rx</SHORT-NAME><PORT-INTERFACE-TREF DEST=\"SENDER-RECEIVER-INTERFACE\">/Pkg/Interfaces/{}</PORT-INTERFACE-TREF></R-PORT-PROTOTYPE>",
                    port.name, port.name
                );
                let _ = write!(
                    interfaces,
                    "<SENDER-RECEIVER-INTERFACE><SHORT-NAME>{}</SHORT-NAME><DATA-ELEMENTS>{}</DATA-ELEMENTS></SENDER-RECEIVER-INTERFACE>",
                    port.name,
                    port.elements
                        .iter()
                        .map(|element| format!(
                            "<VARIABLE-DATA-PROTOTYPE><SHORT-NAME>{element}</SHORT-NAME></VARIABLE-DATA-PROTOTYPE>"
                        ))
                        .collect::<Vec<_>>()
                        .join("")
                );
            }
            for port in &ecu.provided_services {
                let _ = write!(
                    ports,
                    "<P-PORT-PROTOTYPE><SHORT-NAME>{}Server</SHORT-NAME><PORT-INTERFACE-TREF DEST=\"CLIENT-SERVER-INTERFACE\">/Pkg/Services/{}</PORT-INTERFACE-TREF></P-PORT-PROTOTYPE>",
                    port.name, port.name
                );
                let _ = write!(
                    services,
                    "<CLIENT-SERVER-INTERFACE><SHORT-NAME>{}</SHORT-NAME><OPERATIONS>{}</OPERATIONS></CLIENT-SERVER-INTERFACE>",
                    port.name,
                    operations
                        .get(&port.name)
                        .map(|ops| ops
                            .iter()
                            .map(|op| format!(
                                "<CLIENT-SERVER-OPERATION><SHORT-NAME>{op}</SHORT-NAME></CLIENT-SERVER-OPERATION>"
                            ))
                            .collect::<Vec<_>>()
                            .join(""))
                        .unwrap_or_default()
                );
            }
            for port in &ecu.required_services {
                let _ = write!(
                    ports,
                    "<R-PORT-PROTOTYPE><SHORT-NAME>{}Client</SHORT-NAME><PORT-INTERFACE-TREF DEST=\"CLIENT-SERVER-INTERFACE\">/Pkg/Services/{}</PORT-INTERFACE-TREF></R-PORT-PROTOTYPE>",
                    port.name, port.name
                );
                let _ = write!(
                    services,
                    "<CLIENT-SERVER-INTERFACE><SHORT-NAME>{}</SHORT-NAME><OPERATIONS>{}</OPERATIONS></CLIENT-SERVER-INTERFACE>",
                    port.name,
                    operations
                        .get(&port.name)
                        .map(|ops| ops
                            .iter()
                            .map(|op| format!(
                                "<CLIENT-SERVER-OPERATION><SHORT-NAME>{op}</SHORT-NAME></CLIENT-SERVER-OPERATION>"
                            ))
                            .collect::<Vec<_>>()
                            .join(""))
                        .unwrap_or_default()
                );
            }
            let _ = write!(
                components,
                "<APPLICATION-SW-COMPONENT-TYPE><SHORT-NAME>{}</SHORT-NAME><PORTS>{}</PORTS></APPLICATION-SW-COMPONENT-TYPE>",
                ecu.name, ports
            );
        }
        let mut text = format!(
            "<AUTOSAR xmlns=\"http://autosar.org/schema/r4.0\"><AR-PACKAGES><AR-PACKAGE><SHORT-NAME>Pkg</SHORT-NAME><AR-PACKAGES><AR-PACKAGE><SHORT-NAME>Interfaces</SHORT-NAME><ELEMENTS>{interfaces}</ELEMENTS></AR-PACKAGE><AR-PACKAGE><SHORT-NAME>Services</SHORT-NAME><ELEMENTS>{services}</ELEMENTS></AR-PACKAGE><AR-PACKAGE><SHORT-NAME>Components</SHORT-NAME><ELEMENTS>{components}</ELEMENTS></AR-PACKAGE></AR-PACKAGES></AR-PACKAGE></AR-PACKAGES></AUTOSAR>"
        );
        mutate(&mut text);
        text
    }

    #[test]
    fn a_swc_file_built_from_the_port_map_is_in_sync() {
        let project = project();
        let plan = model::plan_export(&project);
        let expected: usize = plan
            .ecus
            .iter()
            .map(|ecu| {
                ecu.sent.len()
                    + ecu.received.len()
                    + ecu.provided_services.len()
                    + ecu.required_services.len()
            })
            .sum();
        assert!(expected > 0, "the sample port map must not be empty");
        let text = swc_file(&project, |_| {});
        let diff = compare(&text, &project, "swc.arxml").expect("compare");
        assert_eq!(diff.model_ports, expected);
        assert_eq!(diff.file_ports, expected);
        assert_eq!(diff.matching, expected);
        assert_eq!(diff.changed, 0);
        assert_eq!(diff.missing, 0);
        assert_eq!(diff.extra, 0);
        assert_eq!(diff.unresolved, 0);
        assert!(
            diff.entries
                .iter()
                .all(|entry| entry.status == PortStatus::Match),
            "{:?}",
            diff.entries
        );
    }

    #[test]
    fn a_port_the_file_does_not_carry_is_missing_there() {
        let project = project();
        let plan = model::plan_export(&project);
        let victim = plan.ecus[0].sent[0].name.clone();
        let port = format!(
            "<P-PORT-PROTOTYPE><SHORT-NAME>{victim}Tx</SHORT-NAME><PORT-INTERFACE-TREF DEST=\"SENDER-RECEIVER-INTERFACE\">/Pkg/Interfaces/{victim}</PORT-INTERFACE-TREF></P-PORT-PROTOTYPE>"
        );
        let text = swc_file(&project, |text| {
            assert!(text.contains(&port), "the fixture must carry the port");
            *text = text.replace(&port, "");
        });
        let diff = compare(&text, &project, "swc.arxml").expect("compare");
        assert_eq!(diff.missing, 1, "{:?}", diff.entries);
        let entry = diff
            .entries
            .iter()
            .find(|entry| entry.status == PortStatus::MissingInFile)
            .expect("the missing port");
        assert_eq!(entry.direction, "Tx");
        assert_eq!(entry.interface, victim);
    }

    /// An element renamed inside an interface the file still defines is drift
    /// for every ECU port bound to that interface, not just one row.
    #[test]
    fn a_changed_element_list_is_reported_for_its_port() {
        let project = project();
        let plan = model::plan_export(&project);
        let victim = plan.ecus[0].sent[0].name.clone();
        let element = plan.ecus[0].sent[0].elements[0].clone();
        let text = swc_file(&project, |text| {
            *text = text.replace(
                &format!(
                    "<VARIABLE-DATA-PROTOTYPE><SHORT-NAME>{element}</SHORT-NAME></VARIABLE-DATA-PROTOTYPE>"
                ),
                &format!(
                    "<VARIABLE-DATA-PROTOTYPE><SHORT-NAME>{element}Old</SHORT-NAME></VARIABLE-DATA-PROTOTYPE>"
                ),
            );
        });
        let diff = compare(&text, &project, "swc.arxml").expect("compare");
        let changed: Vec<&SwcPortDiff> = diff
            .entries
            .iter()
            .filter(|entry| entry.status == PortStatus::Changed)
            .collect();
        assert!(!changed.is_empty(), "{:?}", diff.entries);
        assert!(
            changed
                .iter()
                .all(|entry| entry.interface == victim && entry.direction != "—"),
            "{:?}",
            changed
        );
        let detail = changed[0].detail.clone().unwrap_or_default();
        assert!(detail.contains(&element), "{detail}");
        assert!(detail.contains(&format!("{element}Old")), "{detail}");
    }

    #[test]
    fn a_port_outside_the_export_scope_is_only_in_the_file() {
        let project = project();
        let plan = model::plan_export(&project);
        // A port the first component does not already have, taken from another
        // ECU's send list so the name is real but out of scope.
        let first = &plan.ecus[0];
        let owned: BTreeSet<(PortDirection, String)> = first
            .sent
            .iter()
            .map(|port| (PortDirection::Tx, port.name.clone()))
            .chain(
                first
                    .received
                    .iter()
                    .map(|port| (PortDirection::Rx, port.name.clone())),
            )
            .collect();
        let stranger = plan
            .ecus
            .iter()
            .flat_map(|ecu| ecu.sent.iter().map(|port| port.name.clone()))
            .find(|name| !owned.contains(&(PortDirection::Tx, name.clone())))
            .expect("an interface another ECU sends");
        let text = swc_file(&project, |text| {
            let anchor = "</PORTS></APPLICATION-SW-COMPONENT-TYPE><APPLICATION-SW-COMPONENT-TYPE><SHORT-NAME>TransmissionControl</SHORT-NAME>";
            assert!(
                text.contains(anchor),
                "the fixture must carry the components"
            );
            *text = text.replace(
                anchor,
                &format!(
                    "<P-PORT-PROTOTYPE><SHORT-NAME>ExtraTx</SHORT-NAME><PORT-INTERFACE-TREF DEST=\"SENDER-RECEIVER-INTERFACE\">/Pkg/Interfaces/{stranger}</PORT-INTERFACE-TREF></P-PORT-PROTOTYPE>{anchor}"
                ),
            );
        });
        let diff = compare(&text, &project, "swc.arxml").expect("compare");
        let extra: Vec<&SwcPortDiff> = diff
            .entries
            .iter()
            .filter(|entry| entry.status == PortStatus::OnlyInFile)
            .collect();
        assert_eq!(extra.len(), 1, "{:?}", diff.entries);
        assert_eq!(extra[0].direction, "Tx");
        assert_eq!(extra[0].interface, stranger);
    }

    #[test]
    fn a_component_without_an_ecu_is_only_in_the_file() {
        let project = project();
        let text = swc_file(&project, |text| {
            *text = text.replace(
                "<SHORT-NAME>Components</SHORT-NAME><ELEMENTS>",
                "<SHORT-NAME>Components</SHORT-NAME><ELEMENTS><APPLICATION-SW-COMPONENT-TYPE><SHORT-NAME>NotAnEcu</SHORT-NAME><PORTS><P-PORT-PROTOTYPE><SHORT-NAME>Tx</SHORT-NAME><PORT-INTERFACE-TREF DEST=\"SENDER-RECEIVER-INTERFACE\">/Pkg/Interfaces/EngineStatus</PORT-INTERFACE-TREF></P-PORT-PROTOTYPE></PORTS></APPLICATION-SW-COMPONENT-TYPE>",
            );
        });
        let diff = compare(&text, &project, "swc.arxml").expect("compare");
        let entry = diff
            .entries
            .iter()
            .find(|entry| entry.ecu == "NotAnEcu")
            .expect("the unmatched component");
        assert_eq!(entry.status, PortStatus::OnlyInFile);
        assert!(
            entry
                .detail
                .clone()
                .unwrap_or_default()
                .contains("export scope")
        );
    }

    /// A SWC file exported without its interface definitions still compares by
    /// port and interface name, because the generated model knows the kind.
    #[test]
    fn interfaces_defined_outside_the_file_still_match_by_name() {
        let project = project();
        let text = swc_file(&project, |text| {
            let start = text.find("<ELEMENTS>").expect("interface elements");
            let end = text.find("</ELEMENTS>").expect("interface elements end");
            assert!(start < end);
            let open = "<ELEMENTS>".len();
            let stripped = format!("{}{}", &text[..start + open], &text[end..]);
            *text = stripped;
        });
        let diff = compare(&text, &project, "swc.arxml").expect("compare");
        assert_eq!(diff.missing, 0, "{:?}", diff.entries);
        assert_eq!(diff.extra, 0, "{:?}", diff.entries);
        assert!(diff.matching > 0);
        assert_eq!(diff.unresolved, 0);
    }

    #[test]
    fn a_file_without_components_is_refused() {
        let project = project();
        let error = compare("<AUTOSAR/>", &project, "matrix.arxml").unwrap_err();
        assert!(error.contains("APPLICATION-SW-COMPONENT-TYPE"), "{error}");
    }

    #[test]
    fn the_exported_interface_file_names_match_the_model_service_operations() {
        let project = project();
        let plan = model::plan_export(&project);
        let (text, report) = export::arxml(&project, &plan);
        assert!(!report.blocked(), "{}", report.headline());
        // The exporter and this check must agree on operation names, or the
        // Server/Client rows would always look changed.
        let file_ops = service_operations(&project);
        for service in &project.comm.someip_services {
            let Some(operations) = file_ops.get(&service.name) else {
                continue;
            };
            for operation in operations {
                assert!(
                    text.contains(&format!("<SHORT-NAME>{operation}</SHORT-NAME>")),
                    "the export must carry operation {operation}"
                );
            }
        }
    }
}
