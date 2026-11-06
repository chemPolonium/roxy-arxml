//! The matrix form: create an object, then apply the validated field edits.

use super::*;
use crate::model::{
    ContainerHeaderType, EcuId, EthernetPhysicalLayer, FlexRayChannels, FlexRayCluster,
    FlexRayFrame, FrameId, FramePduMapping, FramePduMappingId, IsignalId, PduId, PduKind, Phase,
    SecuredPdu, SecuredPduHeader, SystemSignal, SystemSignalId, signal_range_diagnostics,
    signal_range_issues,
};
use std::collections::HashSet;

#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct ContainedPduEdit {
    pub pdu: u32,
    #[serde(default)]
    pub header_id: u32,
    #[serde(default)]
    pub offset: u32,
}

#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct FramePduEdit {
    pub pdu: u32,
    #[serde(default)]
    pub start_position: u32,
    #[serde(default)]
    pub byte_order: Option<ByteOrder>,
}

#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct MultiplexedPartEdit {
    pub pdu: u32,
    #[serde(default)]
    pub selector_code: Option<u32>,
    #[serde(default)]
    pub initial: bool,
}

/// The editable properties of a SecuredIPdu. The remaining
/// SECURE-COMMUNICATION-PROPS fields are carried through untouched.
#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct SecuredPduEdit {
    pub payload: u32,
    #[serde(default)]
    pub use_as_cryptographic_ipdu: bool,
    #[serde(default)]
    pub use_secured_pdu_header: SecuredPduHeader,
    #[serde(default)]
    pub dynamic_runtime_length_handling: bool,
    #[serde(default)]
    pub data_id: Option<u64>,
    #[serde(default)]
    pub freshness_value_id: Option<u64>,
}

/// Coupling-port VLAN state of one ECU on one Ethernet network.
#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct EcuVlanConfigEdit {
    pub network: u32,
    #[serde(default)]
    pub vlans: Vec<u16>,
    #[serde(default)]
    pub default_vlan: Option<u16>,
}

/// The fields the matrix form can change. Only the ones the edited kind uses are set,
/// so one form serves every kind and the model decides what a field means.
#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct MatrixEdit {
    pub name: Option<String>,
    pub pdu: Option<u32>,
    pub start_bit: Option<u32>,
    pub length: Option<u32>,
    pub signed: Option<bool>,
    pub byte_order: Option<ByteOrder>,
    pub factor: Option<f64>,
    pub offset: Option<f64>,
    /// `Some(None)` clears the physical range; `None` leaves it alone.
    #[serde(default, deserialize_with = "double_option")]
    pub min: Option<Option<f64>>,
    #[serde(default, deserialize_with = "double_option")]
    pub max: Option<Option<f64>>,
    /// Whether the stated bound is open. `None` keeps the current flag.
    pub min_open: Option<bool>,
    pub max_open: Option<bool>,
    /// The full enum table; `None` leaves it alone, `Some(vec![])` clears it.
    pub values: Option<Vec<(i64, String)>>,
    /// The catalog entry this signal should use. The fields above remain the
    /// editable cache; the server links the entry after applying them.
    pub compu_method: Option<u32>,
    /// `Some(None)` clears the base type; `None` leaves it alone.
    #[serde(default, deserialize_with = "double_option")]
    pub base_type: Option<Option<u32>>,
    /// `Some(None)` clears the unit; `None` leaves it alone.
    #[serde(default, deserialize_with = "double_option")]
    pub unit: Option<Option<String>>,
    /// The raw `I-SIGNAL/INIT-VALUE`; `Some(None)` clears it.
    #[serde(default, deserialize_with = "double_option")]
    pub init_value: Option<Option<f64>>,
    /// `I-SIGNAL-TO-I-PDU-MAPPING/UPDATE-INDICATION-BIT-POSITION`;
    /// `Some(None)` clears it.
    #[serde(default, deserialize_with = "double_option")]
    pub update_bit: Option<Option<u32>>,
    /// The SYSTEM-SIGNAL this I-Signal instantiates; shared names are fan-out.
    #[serde(default, deserialize_with = "double_option")]
    pub system_signal: Option<Option<String>>,
    /// `PDU-TO-FRAME-MAPPING/START-POSITION`, in bits.
    pub pdu_start_position: Option<u32>,
    /// `PDU-TO-FRAME-MAPPING/PACKING-BYTE-ORDER`.
    pub pdu_byte_order: Option<ByteOrder>,
    /// `Some(None)` detaches the PDU from its frame.
    #[serde(default, deserialize_with = "double_option")]
    pub frame: Option<Option<u32>>,
    pub sender: Option<u32>,
    /// Multi-sender selection. For a PDU this must be a subset of the frame's
    /// senders; for a signal it must be a subset of its PDU's senders.
    pub senders: Option<Vec<u32>>,
    /// The complete receiver list for a PDU. `None` leaves it alone.
    pub receivers: Option<Vec<u32>>,
    /// A PDU's kind. `None` leaves it alone.
    pub pdu_kind: Option<PduKind>,
    /// The header type of a ContainerIPdu.
    pub header_type: Option<ContainerHeaderType>,
    /// The contained signal PDUs of a ContainerIPdu.
    pub contained: Option<Vec<ContainedPduEdit>>,
    /// Selector start, length and byte order of a MultiplexedIPdu.
    pub selector_start: Option<u32>,
    pub selector_length: Option<u32>,
    pub selector_byte_order: Option<ByteOrder>,
    /// `Some(None)` clears the selector signal.
    #[serde(default, deserialize_with = "double_option")]
    pub selector_signal: Option<Option<u32>>,
    /// The static and dynamic child PDUs of a MultiplexedIPdu.
    pub multiplexed_parts: Option<Vec<MultiplexedPartEdit>>,
    /// SecuredIPdu properties and payload.
    pub secured: Option<SecuredPduEdit>,
    /// The complete member list for a signal group. `None` leaves it alone.
    pub signals: Option<Vec<u32>>,
    pub network: Option<u32>,
    /// The complete ECU membership for a network. `None` leaves it alone.
    pub ecus: Option<Vec<u32>>,
    /// The complete network membership for an ECU. `None` leaves it alone.
    pub networks: Option<Vec<u32>>,
    /// Coupling-port VLAN memberships and default VLAN, per Ethernet network.
    /// Omitted networks keep their current/default configuration.
    pub vlan_configs: Option<Vec<EcuVlanConfigEdit>>,
    pub can_id: Option<u32>,
    pub extended: Option<bool>,
    /// `Some(None)` detaches the frame from its PDU; `None` leaves it alone.
    #[serde(default, deserialize_with = "double_option")]
    pub frame_pdu: Option<Option<u32>>,
    /// Complete PDU mapping list for a FlexRay frame. `None` leaves it alone;
    /// an empty list clears every mapping.
    #[serde(default)]
    pub frame_pdus: Option<Vec<FramePduEdit>>,
    /// `Some(None)` clears the cycle time.
    #[serde(default, deserialize_with = "double_option")]
    pub cycle_ms: Option<Option<u32>>,
    pub cluster: Option<String>,
    pub medium: Option<String>,
    /// CAN FD support is a property of a CAN network, not a separate medium.
    pub can_fd: Option<bool>,
    /// `Some(None)` clears the data-phase rate when CAN FD is turned off.
    #[serde(default, deserialize_with = "double_option")]
    pub data_rate: Option<Option<u64>>,
    /// The complete VLAN list of an Ethernet network. An empty list is untagged.
    pub vlans: Option<Vec<u16>>,
    /// `Some(None)` leaves the PHY unspecified.
    #[serde(default, deserialize_with = "double_option")]
    pub physical_layer: Option<Option<EthernetPhysicalLayer>>,
    /// The VLAN of an Ethernet frame's triggering; `Some(None)` makes it untagged.
    #[serde(default, deserialize_with = "double_option")]
    pub frame_vlan: Option<Option<u16>>,
    /// `Some(None)` clears the ECU's Ethernet MAC address.
    #[serde(default, deserialize_with = "double_option")]
    pub ethernet_mac: Option<Option<String>>,
    /// Complete FlexRay cluster settings, used when the network medium is FlexRay.
    #[serde(default)]
    pub flexray_cluster: Option<FlexRayCluster>,
    /// FlexRay schedule for this frame; ignored for CAN/Ethernet frames.
    #[serde(default)]
    pub flexray_frame: Option<FlexRayFrame>,
}

/// JSON has no "missing" value, so `Option<Option<T>>` would collapse both the
/// absent field and an explicit `null` to `None`. This keeps an explicit `null`
/// as `Some(None)`, which is how the form clears a unit, frame or cycle time.
fn double_option<'de, D, T>(deserializer: D) -> Result<Option<Option<T>>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: serde::Deserialize<'de>,
{
    <Option<T> as serde::Deserialize>::deserialize(deserializer).map(Some)
}

/// Create an object from the form and apply the rest of the fields. The object exists
/// only when every value is acceptable: a half-written one would be harder to undo
/// than a refused one is to retype.
pub fn create(project: &mut Project, kind: Kind, edit: &MatrixEdit) -> Result<u32, String> {
    let was_edited = project.matrix_edited;
    let name = edit.name.clone().unwrap_or_default();
    let id = match kind {
        Kind::Ecu => add_ecu(project, &name),
        Kind::Network => add_network(project, &name),
        Kind::Frame => add_frame(project, &name, edit.network.unwrap_or(u32::MAX)),
        Kind::Pdu => add_pdu(project, &name),
        Kind::Signal => match edit.pdu {
            Some(pdu) => add_signal(
                project,
                &name,
                pdu,
                edit.start_bit.unwrap_or(0),
                edit.length.unwrap_or(8),
            ),
            None => return Err("A signal needs a PDU to sit in.".into()),
        },
        Kind::SignalGroup => add_group(project, &name),
        _ => return Err("That kind is not part of the communication matrix.".into()),
    }
    .ok_or_else(|| {
        if name.trim().is_empty() {
            format!("A {} needs a name.", label(kind))
        } else {
            format!(
                "{} is already used by another {}.",
                name.trim(),
                label(kind)
            )
        }
    })?;
    let key = Key::new(kind, id);
    if let Err(error) = apply_edit(project, key, edit) {
        // The form is all-or-nothing: undo the half-made object and the edited flag.
        delete(project, key);
        project.matrix_edited = was_edited;
        return Err(error);
    }
    Ok(id)
}

/// Change the fields the form offered. Every value is checked against the matrix as it
/// is now; the error text names the field so the form can say why it refused.
pub fn apply_edit(project: &mut Project, key: Key, edit: &MatrixEdit) -> Result<(), String> {
    match key.kind {
        Kind::Signal => edit_signal(project, key, edit),
        Kind::Pdu => edit_pdu(project, key, edit),
        Kind::Frame => edit_frame(project, key, edit),
        Kind::Network => edit_network(project, key, edit),
        Kind::Ecu => {
            if let Some(name) = &edit.name {
                rename_or_refuse(project, key, name)?;
            }
            if let Some(networks) = &edit.networks {
                let mut ids: Vec<NetworkId> = networks.iter().map(|id| NetworkId(*id)).collect();
                ids.sort();
                ids.dedup();
                if ids.iter().any(|id| project.comm.network(*id).is_none()) {
                    return Err("A network is not in the matrix.".into());
                }
                project.comm.replace_ecu_networks(EcuId(key.id), &ids);
            }
            if let Some(configs) = &edit.vlan_configs {
                let ecu = EcuId(key.id);
                let connected = project.comm.networks_of_ecu(ecu);
                let mut seen: HashSet<NetworkId> = HashSet::new();
                let mut pending = vec![];
                for config in configs {
                    let network_id = NetworkId(config.network);
                    if !seen.insert(network_id) {
                        return Err("The same network is configured twice.".into());
                    }
                    let Some(network) = project.comm.network(network_id) else {
                        return Err(
                            "A VLAN configuration names a network that is not in the matrix."
                                .into(),
                        );
                    };
                    if !network.medium.eq_ignore_ascii_case("Ethernet") {
                        return Err(format!(
                            "{} is not an Ethernet network, so it cannot carry VLAN memberships.",
                            network.name
                        ));
                    }
                    if !connected.contains(&network_id) {
                        return Err(format!(
                            "The ECU is not attached to {}, so it cannot carry its VLAN memberships.",
                            network.name
                        ));
                    }
                    let mut vlans = config.vlans.clone();
                    vlans.sort_unstable();
                    vlans.dedup();
                    if let Some(vlan) = vlans.iter().find(|vlan| **vlan > 4095) {
                        return Err(format!("VLAN {vlan} must be between 0 and 4095."));
                    }
                    if let Some(vlan) = vlans.iter().find(|vlan| !network.vlans.contains(vlan)) {
                        return Err(format!(
                            "VLAN {vlan} is not configured on network {}.",
                            network.name
                        ));
                    }
                    if let Some(default) = config.default_vlan
                        && !vlans.contains(&default)
                    {
                        return Err(
                            "The default VLAN must also be one of the selected memberships.".into(),
                        );
                    }
                    pending.push((network_id, vlans, config.default_vlan));
                }
                for (network, vlans, default) in pending {
                    project.comm.set_ecu_vlans(ecu, network, &vlans);
                    project.comm.set_default_vlan(ecu, network, default);
                }
            }
            if let Some(value) = &edit.ethernet_mac {
                let mac = match value
                    .as_deref()
                    .map(str::trim)
                    .filter(|text| !text.is_empty())
                {
                    Some(raw) => Some(crate::model::normalize_mac(raw)?),
                    None => None,
                };
                if let Some(mac) = &mac {
                    if project.comm.ecus.iter().any(|other| {
                        other.id != key.id && other.ethernet_mac.as_deref() == Some(mac.as_str())
                    }) {
                        return Err(format!(
                            "Ethernet MAC {mac} is already used by another ECU."
                        ));
                    }
                    let on_ethernet =
                        project
                            .comm
                            .networks_of_ecu(EcuId(key.id))
                            .iter()
                            .any(|id| {
                                project.comm.network(*id).is_some_and(|network| {
                                    network.medium.eq_ignore_ascii_case("Ethernet")
                                })
                            });
                    if !on_ethernet {
                        return Err(
                            "An Ethernet MAC requires the ECU to be on an Ethernet network.".into(),
                        );
                    }
                }
                if let Some(ecu) = project.comm.ecu_mut(key.id) {
                    ecu.ethernet_mac = mac;
                }
            }
            Ok(())
        }
        Kind::SignalGroup => {
            let members = match &edit.signals {
                Some(ids) => {
                    if ids.iter().any(|id| project.comm.signal(*id).is_none()) {
                        return Err("A group member is not a signal in the matrix.".into());
                    }
                    let mut ids: Vec<IsignalId> = ids.iter().map(|id| IsignalId(*id)).collect();
                    ids.sort();
                    ids.dedup();
                    Some(ids)
                }
                None => None,
            };
            if let Some(name) = &edit.name {
                rename_or_refuse(project, key, name)?;
            }
            let current_members = project.comm.group_members(SignalGroupId(key.id));
            let effective_members = members.as_deref().unwrap_or(&current_members);
            let allowed: Vec<EcuId> = effective_members
                .iter()
                .filter_map(|id| project.comm.pdu_of(*id))
                .filter_map(|pdu| project.comm.pdu(pdu))
                .flat_map(|pdu| project.comm.pdu_senders(pdu.id))
                .collect();
            let group_senders = edit
                .senders
                .as_ref()
                .map(|senders| {
                    let senders: Vec<EcuId> = senders.iter().map(|id| EcuId(*id)).collect();
                    validate_senders(project, &senders, Some(&allowed))
                })
                .transpose()?;
            if let Some(members) = members {
                project
                    .comm
                    .replace_group_members(SignalGroupId(key.id), &members);
                let member_ids: Vec<IsignalId> = project
                    .comm
                    .signals
                    .iter()
                    .filter(|signal| members.contains(&signal.id))
                    .map(|signal| signal.id)
                    .collect();
                for signal_id in member_ids {
                    project.comm.replace_signal_senders(signal_id, &[]);
                }
                project.matrix_edited = true;
                project.touch();
            }
            if let Some(senders) = group_senders {
                project
                    .comm
                    .replace_group_senders(SignalGroupId(key.id), &senders);
                let members = project.comm.group_members(SignalGroupId(key.id));
                let member_ids: Vec<IsignalId> = project
                    .comm
                    .signals
                    .iter()
                    .filter(|signal| members.contains(&signal.id))
                    .map(|signal| signal.id)
                    .collect();
                for signal_id in member_ids {
                    project.comm.replace_signal_senders(signal_id, &[]);
                }
                project.matrix_edited = true;
                project.touch();
            }
            Ok(())
        }
        _ => Err("That kind is not part of the communication matrix.".into()),
    }
}

fn rename_or_refuse(project: &mut Project, key: Key, name: &str) -> Result<(), String> {
    if name.trim().is_empty() {
        return Err(format!("A {} needs a name.", label(key.kind)));
    }
    if name_taken(&project.comm, key.kind, name, key.id) {
        return Err(format!(
            "{} is already used by another {}.",
            name.trim(),
            label(key.kind)
        ));
    }
    rename(project, key, name);
    Ok(())
}

fn validate_senders(
    project: &Project,
    senders: &[EcuId],
    allowed: Option<&[EcuId]>,
) -> Result<Vec<EcuId>, String> {
    let mut senders: Vec<EcuId> = senders.to_vec();
    senders.sort();
    senders.dedup();
    for sender in &senders {
        if project.comm.ecu(*sender).is_none() {
            return Err("A sending ECU is not in the matrix.".into());
        }
        if let Some(allowed) = allowed
            && !allowed.contains(sender)
        {
            return Err("A sender outside the selected parent scope is not allowed.".into());
        }
    }
    Ok(senders)
}

fn normalize_values(values: &[(i64, String)]) -> Result<Vec<(i64, String)>, String> {
    let mut seen = BTreeSet::new();
    let mut out = Vec::with_capacity(values.len());
    for (value, text) in values {
        if !seen.insert(*value) {
            return Err(format!("Enumeration value {value} is used more than once."));
        }
        let text = text.trim();
        if text.is_empty() {
            return Err(format!("Enumeration value {value} needs a label."));
        }
        out.push((*value, text.to_string()));
    }
    out.sort_by_key(|(value, _)| *value);
    Ok(out)
}

/// An ISignal maps to exactly one PDU. Its bit range must fit that PDU and may
/// not overlap another signal (AUTOSAR constr_3009 and constr_3010).
fn signal_layout_error(
    project: &Project,
    pdu_id: PduId,
    signal_id: Option<IsignalId>,
    signal_name: &str,
    start_bit: u32,
    length: u32,
) -> Option<String> {
    let Some(pdu) = project.comm.pdu(pdu_id) else {
        return Some("That PDU is not in the matrix.".into());
    };
    let end = u64::from(start_bit) + u64::from(length);
    let pdu_bits = u64::from(pdu.length) * 8;
    if end > pdu_bits {
        return Some(format!(
            "Bits {}..{} do not fit PDU {}, which is {} byte(s) long.",
            start_bit, end, pdu.name, pdu.length
        ));
    }
    for mapping in project
        .comm
        .isignal_pdu_mappings
        .iter()
        .filter(|mapping| mapping.pdu == pdu_id && Some(mapping.isignal) != signal_id)
    {
        let Some(other) = project.comm.signal(mapping.isignal) else {
            continue;
        };
        let other_start = u64::from(mapping.start_bit);
        let other_end = other_start + u64::from(other.length);
        if u64::from(start_bit) < other_end && other_start < end {
            return Some(format!(
                "Bits {}..{} of {} overlap {} at bits {}..{} in PDU {}.",
                start_bit, end, signal_name, other.name, mapping.start_bit, other_end, pdu.name
            ));
        }
    }
    None
}

/// Bytes a ContainerIPdu needs for its headers and contained PDUs. Dynamic
/// short/long headers are laid out back to back; a no-header container uses
/// fixed offsets, so the largest end wins.
fn container_used(
    comm: &Comm,
    header_type: ContainerHeaderType,
    contained: &[ContainedPduEdit],
) -> u64 {
    let header = u64::from(header_type.header_size());
    match header_type {
        ContainerHeaderType::None => contained
            .iter()
            .filter_map(|mapping| {
                comm.pdu(mapping.pdu)
                    .map(|child| u64::from(mapping.offset) + u64::from(child.length))
            })
            .max()
            .unwrap_or_default(),
        ContainerHeaderType::Short | ContainerHeaderType::Long => contained
            .iter()
            .filter_map(|mapping| comm.pdu(mapping.pdu))
            .map(|child| header + u64::from(child.length))
            .sum(),
    }
}

/// Recheck one signal's stated range after an edit. A matrix may carry a range
/// that does not fit its scaling or bit width; that is a fact to review, not a
/// reason to refuse the edit, so the problem replaces any stale report for the
/// same signal instead of blocking the save.
fn refresh_signal_range_diagnostics(project: &mut Project, signal_id: IsignalId) {
    let key = Key::new(Kind::Signal, signal_id.get());
    project
        .diagnostics
        .retain(|diagnostic| !(diagnostic.code == "RXA-1149" && diagnostic.object == Some(key)));
    let Some(signal) = project.comm.signal(signal_id).cloned() else {
        return;
    };
    let issues = signal_range_issues(&project.comm, &signal);
    project.diagnostics.extend(signal_range_diagnostics(
        &signal,
        &issues,
        Phase::Validation,
    ));
}

fn edit_signal(project: &mut Project, key: Key, edit: &MatrixEdit) -> Result<(), String> {
    let Some(signal) = project.comm.signal(key.id).cloned() else {
        return Err("That signal is no longer in the matrix.".into());
    };
    let Some(mapping) = project.comm.isignal_pdu_mapping(key.id).cloned() else {
        return Err("That signal is not mapped into a PDU.".into());
    };
    let length = edit.length.unwrap_or(signal.length);
    if length == 0 || length > 64 {
        return Err("A signal is 1 to 64 bits long.".into());
    }
    let start_bit = edit.start_bit.unwrap_or(mapping.start_bit);
    if let Some(pdu) = edit.pdu
        && project.comm.pdu(PduId(pdu)).is_none()
    {
        return Err("That PDU is not in the matrix.".into());
    }
    let target = edit.pdu.map(PduId).unwrap_or(mapping.pdu);
    if project
        .comm
        .pdu(target)
        .is_some_and(|pdu| pdu.kind == PduKind::Container)
    {
        return Err(
            "A signal must be mapped into a signal PDU, not directly into a container.".into(),
        );
    }
    if project
        .comm
        .pdu(target)
        .is_some_and(|pdu| pdu.kind == PduKind::Multiplexed)
    {
        return Err(
            "A signal must be mapped into a static or dynamic child PDU, not the multiplexed PDU."
                .into(),
        );
    }
    if let Some(error) = signal_layout_error(
        project,
        target,
        Some(IsignalId(key.id)),
        &signal.name,
        start_bit,
        length,
    ) {
        return Err(error);
    }
    let factor = edit.factor.unwrap_or(signal.factor);
    if factor == 0.0 {
        return Err("A factor of 0 would make every physical value the offset.".into());
    }
    let min = match &edit.min {
        Some(value) => *value,
        None => signal.min,
    };
    let max = match &edit.max {
        Some(value) => *value,
        None => signal.max,
    };
    let min_open = min.is_some() && edit.min_open.unwrap_or(signal.min_open);
    let max_open = max.is_some() && edit.max_open.unwrap_or(signal.max_open);
    if let (Some(min), Some(max)) = (min, max) {
        if min > max {
            return Err(format!("The minimum {min} is above the maximum {max}."));
        }
        if min == max && (min_open || max_open) {
            return Err("An open range with equal minimum and maximum is empty.".into());
        }
    }
    let values = match &edit.values {
        Some(values) => normalize_values(values)?,
        None => signal.values.clone(),
    };
    // The encoding belongs to the catalog method. When the form selects a
    // method, its factor, offset, unit and text table are authoritative; the
    // signal's copy is only a cache for the reader and writer.
    let selected_method = match edit.compu_method {
        Some(id) => {
            let method = project
                .comm
                .compu_methods
                .iter()
                .find(|method| method.id == id)
                .cloned()
                .ok_or_else(|| "That computation method is not in the catalog.".to_string())?;
            if method.factor == 0.0 {
                return Err("That computation method has a factor of 0.".into());
            }
            Some(method)
        }
        None => None,
    };
    let method_unit = selected_method.as_ref().and_then(|method| {
        method.unit.and_then(|id| {
            project
                .comm
                .units
                .iter()
                .find(|unit| unit.id == id)
                .map(|unit| unit.display_name.clone())
        })
    });
    let selected_base = match edit.base_type {
        Some(Some(id)) => Some(
            project
                .comm
                .base_type(crate::model::BaseTypeId(id))
                .cloned()
                .ok_or_else(|| "That base type is not in the catalog.".to_string())?,
        ),
        Some(None) => None,
        None => signal
            .base_type
            .and_then(|id| project.comm.base_type(id))
            .cloned(),
    };
    if let Some(base) = &selected_base {
        if base.platform_name().is_none() {
            return Err(format!(
                "Base type {} is not a numeric type this tool can generate.",
                base.name
            ));
        }
        if base.size < length {
            return Err(format!(
                "Signal length {length} bit(s) does not fit base type {} ({} bits).",
                base.name, base.size
            ));
        }
    }
    let signed = selected_base
        .as_ref()
        .map(crate::model::BaseType::is_signed)
        .unwrap_or_else(|| edit.signed.unwrap_or(signal.signed));
    let update_bit = match &edit.update_bit {
        Some(value) => *value,
        None => mapping.update_bit,
    };
    if let Some(bit) = update_bit {
        validate_update_bit(project, target, IsignalId(key.id), start_bit, length, bit)?;
    }
    let init_value = match &edit.init_value {
        Some(value) => *value,
        None => signal.init_value,
    };
    if let Some(value) = init_value {
        validate_init_value(selected_base.as_ref(), signed, length, value)?;
    }
    let system_signal_name = match &edit.system_signal {
        Some(value) => value.clone(),
        None => signal
            .system_signal
            .and_then(|id| project.comm.system_signal(id))
            .map(|system| system.name.clone()),
    };
    let in_group = !project.comm.groups_of_signal(IsignalId(key.id)).is_empty();
    let signal_senders = match &edit.senders {
        Some(_) if in_group => {
            return Err("A signal in a signal group inherits the group's sender selection.".into());
        }
        Some(senders) => {
            let allowed = project
                .comm
                .pdu(target)
                .map(|pdu| project.comm.pdu_senders(pdu.id))
                .unwrap_or_default();
            Some(validate_senders(
                project,
                &senders.iter().map(|id| EcuId(*id)).collect::<Vec<_>>(),
                Some(&allowed),
            )?)
        }
        None => None,
    };
    if let Some(name) = &edit.name {
        rename_or_refuse(project, key, name)?;
    }
    if let Some(pdu) = edit.pdu
        && pdu != mapping.pdu
    {
        move_signal(project, key.id, pdu);
    }
    if let Some(item) = project.comm.signal_mut(key.id) {
        item.length = length;
        item.init_value = init_value;
        item.signed = signed;
        item.factor = factor;
        item.offset = edit.offset.unwrap_or(signal.offset);
        item.min = min;
        item.max = max;
        item.min_open = min_open;
        item.max_open = max_open;
        item.values = values;
        item.base_type = selected_base.as_ref().map(|base| base.id);
        if let Some(unit) = &edit.unit {
            item.unit = unit
                .clone()
                .map(|text| text.trim().to_string())
                .filter(|text| !text.is_empty());
        }
        if let Some(method) = &selected_method {
            item.factor = method.factor;
            item.offset = method.offset;
            item.values = method.values.clone();
            item.unit = method_unit.clone();
            item.compu_method = Some(method.id);
        }
    }
    if let Some(senders) = signal_senders {
        project
            .comm
            .replace_signal_senders(IsignalId(key.id), &senders);
    }
    if let Some(mapping) = project.comm.isignal_pdu_mapping_mut(key.id) {
        mapping.pdu = target;
        mapping.start_bit = start_bit;
        if let Some(order) = edit.byte_order {
            mapping.byte_order = order;
        }
        mapping.update_bit = update_bit;
    }
    let selector_parent = project
        .comm
        .pdus
        .iter()
        .find(|pdu| {
            pdu.selector
                .as_ref()
                .is_some_and(|selector| selector.signal == Some(IsignalId(key.id)))
        })
        .map(|pdu| pdu.id);
    if let Some(parent) = selector_parent {
        let in_dynamic_part = project
            .comm
            .multiplexed_parts(parent)
            .iter()
            .any(|part| part.selector_code.is_some() && part.part == target);
        if let Some(pdu) = project.comm.pdu_mut(parent)
            && let Some(selector) = pdu.selector.as_mut()
        {
            if in_dynamic_part {
                selector.start_bit = start_bit;
                selector.length = length;
                if let Some(order) = edit.byte_order {
                    selector.byte_order = order;
                }
            } else {
                selector.signal = None;
            }
        }
    }
    if edit.system_signal.is_some() {
        set_system_signal(project, key.id, system_signal_name.as_deref());
    }
    refresh_signal_range_diagnostics(project, IsignalId(key.id));
    project.matrix_edited = true;
    project.touch();
    Ok(())
}

/// The raw values a stated bit width can represent. An integer I-Signal's initial
/// value is a raw code, so it has to fit the same width as the signal.
fn validate_init_value(
    base: Option<&crate::model::BaseType>,
    signed: bool,
    length: u32,
    value: f64,
) -> Result<(), String> {
    if !value.is_finite() {
        return Err("The initial value must be a finite number.".into());
    }
    if base
        .and_then(crate::model::BaseType::platform_name)
        .is_some_and(|base| base.starts_with("float"))
    {
        return Ok(());
    }
    let (lower, upper) = if signed {
        (
            -(2f64.powi(length as i32 - 1)),
            2f64.powi(length as i32 - 1) - 1.0,
        )
    } else {
        (0.0, 2f64.powi(length as i32) - 1.0)
    };
    if value < lower || value > upper {
        return Err(format!(
            "The initial value {value} is outside the raw range {lower}..={upper} of a {length}-bit signal."
        ));
    }
    Ok(())
}

/// An update indication bit lives in the same PDU as its signal and may not
/// overlap any signal or another update bit.
fn validate_update_bit(
    project: &Project,
    pdu_id: PduId,
    signal_id: IsignalId,
    start_bit: u32,
    length: u32,
    bit: u32,
) -> Result<(), String> {
    let Some(pdu) = project.comm.pdu(pdu_id) else {
        return Err("That PDU is not in the matrix.".into());
    };
    if u64::from(bit) >= u64::from(pdu.length) * 8 {
        return Err(format!(
            "Update bit {bit} is outside PDU {}, which is {} byte(s) long.",
            pdu.name, pdu.length
        ));
    }
    let own = u64::from(start_bit)..u64::from(start_bit) + u64::from(length);
    if own.contains(&u64::from(bit)) {
        return Err("The update bit may not sit inside its own signal.".into());
    }
    for mapping in project
        .comm
        .isignal_pdu_mappings
        .iter()
        .filter(|mapping| mapping.pdu == pdu_id && mapping.isignal != signal_id)
    {
        if let Some(other) = project.comm.signal(mapping.isignal) {
            let range = u64::from(mapping.start_bit)
                ..u64::from(mapping.start_bit) + u64::from(other.length);
            if range.contains(&u64::from(bit)) {
                return Err(format!(
                    "Update bit {bit} overlaps signal {} at bits {}..{}.",
                    other.name, mapping.start_bit, range.end
                ));
            }
        }
        if mapping.update_bit == Some(bit) {
            return Err(format!(
                "Update bit {bit} is already used by signal {}.",
                project
                    .comm
                    .signal(mapping.isignal)
                    .map(|signal| signal.name.as_str())
                    .unwrap_or("another signal")
            ));
        }
    }
    Ok(())
}

/// Point an I-Signal at a SYSTEM-SIGNAL, creating the logical signal when the
/// name is new. Clearing the name detaches it and removes a now-unused entry.
fn set_system_signal(project: &mut Project, signal_id: u32, name: Option<&str>) {
    let name = name.map(str::trim).filter(|name| !name.is_empty());
    let id = name.and_then(|name| {
        project
            .comm
            .system_signal_by_name(name)
            .map(|system| system.id)
            .or_else(|| {
                let id = project
                    .comm
                    .system_signals
                    .iter()
                    .map(|system| system.id.get())
                    .max()
                    .map(|high| SystemSignalId(high + 1))
                    .unwrap_or(SystemSignalId(0));
                project.comm.system_signals.push(SystemSignal {
                    id,
                    name: name.to_string(),
                });
                Some(id)
            })
    });
    if let Some(signal) = project.comm.signal_mut(signal_id) {
        signal.system_signal = id;
    }
    let used: BTreeSet<SystemSignalId> = project
        .comm
        .signals
        .iter()
        .filter_map(|signal| signal.system_signal)
        .collect();
    project
        .comm
        .system_signals
        .retain(|system| used.contains(&system.id));
}

fn edit_pdu(project: &mut Project, key: Key, edit: &MatrixEdit) -> Result<(), String> {
    let Some(pdu) = project.comm.pdu(key.id).cloned() else {
        return Err("That PDU is no longer in the matrix.".into());
    };
    let kind = edit.pdu_kind.unwrap_or(pdu.kind);
    let header_type = edit.header_type.unwrap_or(pdu.header_type);
    let contained: Vec<ContainedPduEdit> = edit.contained.clone().unwrap_or_else(|| {
        project
            .comm
            .container_mappings(key.id)
            .into_iter()
            .map(|mapping| ContainedPduEdit {
                pdu: mapping.pdu.get(),
                header_id: mapping.header_id,
                offset: mapping.offset,
            })
            .collect()
    });
    let container = project.comm.pdu_container(key.id);
    let multiplexed_parent = project.comm.multiplexed_parent(key.id);
    let secured_parent = project.comm.secured_parent(key.id);
    let secured_payload = if kind == PduKind::Secured {
        edit.secured
            .as_ref()
            .map(|secured| PduId(secured.payload))
            .or_else(|| project.comm.secured_payload(key.id))
    } else {
        None
    };
    if secured_parent.is_some() && kind == PduKind::Secured {
        return Err("A SecuredIPdu cannot itself be the payload of another SecuredIPdu.".into());
    }
    if container.is_some() && kind != PduKind::Signal {
        return Err("A contained PDU must stay a signal PDU.".into());
    }
    if multiplexed_parent.is_some() && kind != PduKind::Signal {
        return Err("A multiplexed part must stay a signal PDU.".into());
    }
    if kind == PduKind::Secured && !contained.is_empty() {
        return Err("A SecuredIPdu cannot also contain PDUs.".into());
    }
    if kind == PduKind::Secured && !project.comm.multiplexed_parts(key.id).is_empty() {
        return Err("A SecuredIPdu cannot also be a multiplexed PDU.".into());
    }
    if kind == PduKind::Signal && !contained.is_empty() {
        return Err("Only a ContainerIPdu can carry contained PDUs.".into());
    }
    if kind == PduKind::Container && !project.comm.pdu_direct_signal_ids(key.id).is_empty() {
        return Err(
            "A container cannot hold signals directly; move them into a signal PDU first.".into(),
        );
    }
    if kind == PduKind::Multiplexed && !project.comm.pdu_direct_signal_ids(key.id).is_empty() {
        return Err(
            "A multiplexed PDU cannot hold signals directly; put them in static or dynamic child PDUs."
                .into(),
        );
    }
    if kind == PduKind::Multiplexed && !contained.is_empty() {
        return Err("A multiplexed PDU cannot also be a ContainerIPdu.".into());
    }
    if container.is_some() && edit.frame.flatten().is_some() {
        return Err(
            "A contained PDU cannot be mapped to a frame; its container is mapped instead.".into(),
        );
    }
    if multiplexed_parent.is_some() && edit.frame.flatten().is_some() {
        return Err(
            "A multiplexed part cannot be mapped to a frame; the multiplexed PDU is mapped instead."
                .into(),
        );
    }
    let length = edit.length.unwrap_or(pdu.length);
    if length == 0 || length > 1500 {
        return Err("A PDU is 1 to 1500 bytes long.".into());
    }
    if let Some((mapping, signal)) = project
        .comm
        .isignal_pdu_mappings
        .iter()
        .filter(|mapping| mapping.pdu == PduId(key.id))
        .find_map(|mapping| {
            project
                .comm
                .signal(mapping.isignal)
                .map(|signal| (mapping, signal))
                .filter(|(mapping, signal)| {
                    u64::from(mapping.start_bit) + u64::from(signal.length) > u64::from(length) * 8
                })
        })
    {
        return Err(format!(
            "Signal {} ends at bit {}, so the PDU needs at least {} byte(s).",
            signal.name,
            mapping.start_bit + signal.length,
            (u64::from(mapping.start_bit) + u64::from(signal.length)).div_ceil(8)
        ));
    }
    let frame_id = edit
        .frame
        .map(|frame| frame.map(FrameId))
        .unwrap_or_else(|| project.comm.pdu_frame(pdu.id));
    if let Some(frame) = frame_id
        && project.comm.frame(frame).is_none()
    {
        return Err("That frame is not in the matrix.".into());
    }
    if let Some(frame) = frame_id.and_then(|id| project.comm.frame(id))
        && length > frame.length
    {
        return Err(format!(
            "A {length}-byte PDU does not fit frame {}, which is {} byte(s) long.",
            frame.name, frame.length
        ));
    }
    if kind == PduKind::Secured {
        let Some(payload_id) = secured_payload else {
            return Err("A SecuredIPdu needs a payload PDU.".into());
        };
        if payload_id == PduId(key.id) {
            return Err("A SecuredIPdu cannot protect itself.".into());
        }
        let Some(payload) = project.comm.pdu(payload_id).cloned() else {
            return Err("The secured payload PDU is not in the matrix.".into());
        };
        if payload.kind == PduKind::Secured {
            return Err("A SecuredIPdu cannot protect another SecuredIPdu.".into());
        }
        if project
            .comm
            .secured_parent(payload.id)
            .is_some_and(|owner| owner != PduId(key.id))
        {
            return Err(format!(
                "{} is already the payload of another SecuredIPdu.",
                payload.name
            ));
        }
        if project.comm.pdu_container(payload.id).is_some()
            || project.comm.multiplexed_parent(payload.id).is_some()
        {
            return Err(format!(
                "{} is a contained or multiplexed part and cannot be a secured payload.",
                payload.name
            ));
        }
        if payload.length > length {
            return Err(format!(
                "Secured PDU {} is {length} byte(s) long but its payload {} is {} byte(s) long.",
                pdu.name, payload.name, payload.length
            ));
        }
        let cryptographic = edit
            .secured
            .as_ref()
            .map(|secured| secured.use_as_cryptographic_ipdu)
            .or_else(|| {
                pdu.secured
                    .as_ref()
                    .map(|secured| secured.use_as_cryptographic_ipdu)
            })
            .unwrap_or(false);
        let payload_frame = project.comm.pdu_frame(payload.id);
        if !cryptographic && payload_frame.is_some() {
            return Err(format!(
                "{} carries its payload in the same message, so the payload cannot also be mapped to a frame.",
                pdu.name
            ));
        }
        if cryptographic && payload_frame.is_none() {
            return Err(format!(
                "{} uses the cryptographic form, so {} needs its own frame mapping.",
                pdu.name, payload.name
            ));
        }
        if !project.comm.pdu_direct_signal_ids(key.id).is_empty() {
            return Err(
                "A SecuredIPdu cannot hold signals directly; they belong to its payload PDU."
                    .into(),
            );
        }
    }
    let multiplexed_parts: Vec<MultiplexedPartEdit> = if kind == PduKind::Multiplexed {
        edit.multiplexed_parts.clone().unwrap_or_else(|| {
            project
                .comm
                .multiplexed_parts(key.id)
                .into_iter()
                .map(|part| MultiplexedPartEdit {
                    pdu: part.part.get(),
                    selector_code: part.selector_code,
                    initial: part.initial,
                })
                .collect()
        })
    } else {
        vec![]
    };
    let selector = if kind == PduKind::Multiplexed {
        let old = pdu.selector.clone().unwrap_or(crate::model::SelectorField {
            start_bit: edit.selector_start.unwrap_or(0),
            length: edit.selector_length.unwrap_or(0),
            byte_order: edit
                .selector_byte_order
                .unwrap_or(ByteOrder::LeastSignificantFirst),
            signal: None,
        });
        Some(crate::model::SelectorField {
            start_bit: edit.selector_start.unwrap_or(old.start_bit),
            length: edit.selector_length.unwrap_or(old.length),
            byte_order: edit.selector_byte_order.unwrap_or(old.byte_order),
            signal: match edit.selector_signal {
                Some(signal) => signal.map(IsignalId),
                None => old.signal,
            },
        })
    } else {
        None
    };
    if let Some(selector) = &selector {
        if !(1..=16).contains(&selector.length) {
            return Err("A selector field is 1 to 16 bits long.".into());
        }
        if u64::from(selector.start_bit) + u64::from(selector.length) > u64::from(length) * 8 {
            return Err("The selector field does not fit the PDU length.".into());
        }
        let mut child_ids = HashSet::new();
        let mut codes = HashSet::new();
        for part in &multiplexed_parts {
            let child_id = PduId(part.pdu);
            if child_id == PduId(key.id) {
                return Err("A multiplexed PDU cannot contain itself.".into());
            }
            if !child_ids.insert(child_id) {
                return Err("A PDU is a multiplexed part more than once.".into());
            }
            let Some(child) = project.comm.pdu(child_id).cloned() else {
                return Err("A multiplexed part is not in the matrix.".into());
            };
            if child.kind != PduKind::Signal {
                return Err("Every multiplexed part must be an I-SIGNAL-I-PDU.".into());
            }
            if project
                .comm
                .multiplexed_parent(child.id)
                .is_some_and(|parent| parent != PduId(key.id))
            {
                return Err(format!(
                    "{} already belongs to another multiplexed PDU.",
                    child.name
                ));
            }
            if project.comm.pdu_container(child.id).is_some()
                || project.comm.contained_mapping(child.id).is_some()
            {
                return Err(format!("{} is contained in a container.", child.name));
            }
            if project.comm.pdu_frame(child.id).is_some() {
                return Err(format!("{} is mapped to a frame.", child.name));
            }
            if child.length > length {
                return Err(format!(
                    "Multiplexed part {} is longer than its parent PDU.",
                    child.name
                ));
            }
            if let Some(code) = part.selector_code {
                if !codes.insert(code) {
                    return Err(format!("Selector code {code} is used more than once."));
                }
            }
        }
        if let Some(signal) = selector.signal {
            let mapped = multiplexed_parts.iter().any(|part| {
                part.selector_code.is_some()
                    && project.comm.isignal_pdu_mappings.iter().any(|mapping| {
                        mapping.pdu == PduId(part.pdu)
                            && mapping.isignal == signal
                            && mapping.start_bit == selector.start_bit
                    })
            });
            if !mapped {
                return Err(
                    "The selector signal must be mapped at the selector start position in a dynamic part."
                        .into(),
                );
            }
        }
    }
    if kind == PduKind::Container {
        if let Some(frame) = frame_id.and_then(|id| project.comm.frame(id))
            && !frame.can_fd
        {
            return Err("A ContainerIPdu must be carried by a CAN FD frame.".into());
        }
        let mut child_ids = HashSet::new();
        let mut header_ids = HashSet::new();
        let mut ranges: Vec<(u64, u64, String)> = vec![];
        for mapping in &contained {
            let child_id = PduId(mapping.pdu);
            if !child_ids.insert(child_id) {
                return Err("A PDU is contained more than once.".into());
            }
            let Some(child) = project.comm.pdu(child_id).cloned() else {
                return Err("A contained PDU is not in the matrix.".into());
            };
            if child.id == key.id {
                return Err("A container cannot contain itself.".into());
            }
            if child.kind != PduKind::Signal {
                return Err("Only signal PDUs can be contained in a container.".into());
            }
            if project.comm.multiplexed_parent(child.id).is_some() {
                return Err(format!(
                    "{} is part of a multiplexed PDU and cannot also be contained.",
                    child.name
                ));
            }
            if project.comm.pdu_frame(child.id).is_some() {
                return Err(format!(
                    "{} is mapped to a frame and cannot also be contained.",
                    child.name
                ));
            }
            if project
                .comm
                .pdu_container(child.id)
                .is_some_and(|owner| owner != PduId(key.id))
            {
                return Err(format!(
                    "{} is already contained in another container.",
                    child.name
                ));
            }
            match header_type {
                ContainerHeaderType::Short => {
                    if mapping.header_id == 0 || mapping.header_id > 0x00FF_FFFF {
                        return Err(format!(
                            "Header ID {} of {} does not fit the 24-bit short header.",
                            mapping.header_id, child.name
                        ));
                    }
                    if !header_ids.insert(mapping.header_id) {
                        return Err(format!(
                            "Header ID {} is used more than once.",
                            mapping.header_id
                        ));
                    }
                }
                ContainerHeaderType::Long => {
                    if mapping.header_id == 0 {
                        return Err(format!("{} has no positive long header ID.", child.name));
                    }
                    if !header_ids.insert(mapping.header_id) {
                        return Err(format!(
                            "Header ID {} is used more than once.",
                            mapping.header_id
                        ));
                    }
                }
                ContainerHeaderType::None => ranges.push((
                    u64::from(mapping.offset),
                    u64::from(mapping.offset) + u64::from(child.length),
                    child.name,
                )),
            }
        }
        let used = container_used(&project.comm, header_type, &contained);
        if u64::from(length) < used {
            return Err(format!(
                "Container {} needs at least {used} byte(s) for its headers and contained PDUs.",
                pdu.name
            ));
        }
        if header_type == ContainerHeaderType::None {
            ranges.sort_by_key(|(start, _, _)| *start);
            for pair in ranges.windows(2) {
                if pair[0].1 > pair[1].0 {
                    return Err(format!(
                        "Contained PDUs {} and {} overlap.",
                        pair[0].2, pair[1].2
                    ));
                }
            }
            if ranges
                .last()
                .is_some_and(|(_, end, _)| *end > u64::from(length))
            {
                return Err(format!(
                    "A contained PDU ends outside the {length}-byte container."
                ));
            }
        }
    }
    let allowed = frame_id
        .and_then(|id| project.comm.frame(id))
        .map(|frame| project.comm.frame_relation_senders(frame.id))
        .filter(|senders| !senders.is_empty());
    let all_ecus: Vec<EcuId> = project.comm.ecus.iter().map(|ecu| ecu.id).collect();
    let selected: Vec<EcuId> = edit
        .senders
        .as_ref()
        .map(|senders| senders.iter().map(|id| EcuId(*id)).collect())
        .or_else(|| {
            edit.sender.map(|sender| {
                (sender != u32::MAX)
                    .then_some(vec![EcuId(sender)])
                    .unwrap_or_default()
            })
        })
        .unwrap_or_else(|| project.comm.pdu_senders(pdu.id));
    let senders = validate_senders(
        project,
        &selected,
        Some(allowed.as_deref().unwrap_or(&all_ecus)),
    )?;
    let sender = senders.first().copied().unwrap_or(EcuId::NONE);
    let mut receivers: Vec<EcuId> = edit
        .receivers
        .as_ref()
        .map(|ids| ids.iter().map(|id| EcuId(*id)).collect())
        .unwrap_or_else(|| project.comm.pdu_relation_receivers(pdu.id));
    if receivers.iter().any(|id| project.comm.ecu(*id).is_none()) {
        return Err("A receiving ECU is not in the matrix.".into());
    }
    receivers.sort();
    receivers.dedup();
    if receivers.iter().any(|receiver| senders.contains(receiver)) {
        return Err("A sending ECU cannot also receive this PDU.".into());
    }
    if let Some(name) = &edit.name {
        rename_or_refuse(project, key, name)?;
    }
    if let Some(frame) = edit.frame
        && project.comm.pdu_frame(pdu.id) != frame.map(FrameId)
    {
        link_pdu_frame(project, key.id, frame);
    }
    if senders != project.comm.pdu_senders(pdu.id)
        || receivers != project.comm.pdu_relation_receivers(pdu.id)
    {
        let _ = set_pdu_ecus(
            project,
            key.id,
            sender.get(),
            &receivers.iter().map(|id| id.get()).collect::<Vec<_>>(),
        );
    }
    let mappings: Vec<(PduId, u32, u32)> = contained
        .iter()
        .map(|mapping| (PduId(mapping.pdu), mapping.header_id, mapping.offset))
        .collect();
    project
        .comm
        .replace_container_pdus(PduId(key.id), &mappings);
    let multiplexed_mappings: Vec<(PduId, Option<u32>, bool)> = multiplexed_parts
        .iter()
        .map(|part| (PduId(part.pdu), part.selector_code, part.initial))
        .collect();
    project
        .comm
        .replace_multiplexed_parts(PduId(key.id), &multiplexed_mappings);
    for mapping in &contained {
        let child_id = PduId(mapping.pdu);
        project
            .comm
            .frame_pdu_mappings
            .retain(|frame_mapping| frame_mapping.pdu != child_id);
    }
    if let Some(item) = project.comm.pdu_mut(key.id) {
        item.length = length;
        item.kind = kind;
        item.header_type = header_type;
        item.selector = selector;
        item.secured = if kind == PduKind::Secured {
            let base = pdu.secured.clone().unwrap_or_default();
            let edited = edit.secured.as_ref();
            Some(SecuredPdu {
                use_as_cryptographic_ipdu: edited
                    .map(|secured| secured.use_as_cryptographic_ipdu)
                    .unwrap_or(base.use_as_cryptographic_ipdu),
                use_secured_pdu_header: edited
                    .map(|secured| secured.use_secured_pdu_header)
                    .unwrap_or(base.use_secured_pdu_header),
                dynamic_runtime_length_handling: edited
                    .map(|secured| secured.dynamic_runtime_length_handling)
                    .unwrap_or(base.dynamic_runtime_length_handling),
                data_id: edited
                    .map(|secured| secured.data_id)
                    .unwrap_or(base.data_id),
                freshness_value_id: edited
                    .map(|secured| secured.freshness_value_id)
                    .unwrap_or(base.freshness_value_id),
                ..base
            })
        } else {
            None
        };
    }
    if kind == PduKind::Secured {
        project
            .comm
            .replace_secured_payload(PduId(key.id), secured_payload);
    } else if pdu.kind == PduKind::Secured {
        project.comm.replace_secured_payload(PduId(key.id), None);
    }
    project
        .comm
        .replace_pdu_ecus(PduId(key.id), &senders, &receivers);
    let senders_for_pdu = senders.clone();
    let mapped: HashSet<IsignalId> = project
        .comm
        .isignal_pdu_mappings
        .iter()
        .filter(|mapping| mapping.pdu == key.id)
        .map(|mapping| mapping.isignal)
        .collect();
    let mapped_ids: Vec<IsignalId> = project
        .comm
        .signals
        .iter()
        .filter(|signal| mapped.contains(&signal.id))
        .map(|signal| signal.id)
        .collect();
    for signal_id in mapped_ids {
        let kept: Vec<EcuId> = project
            .comm
            .signal_relation_senders(signal_id)
            .into_iter()
            .filter(|id| senders_for_pdu.contains(id))
            .collect();
        project.comm.replace_signal_senders(signal_id, &kept);
    }
    project.matrix_edited = true;
    project.touch();
    Ok(())
}

fn validate_flexray_cluster(cluster: &FlexRayCluster) -> Result<(), String> {
    if !matches!(cluster.bit_rate, 2_500_000 | 5_000_000 | 10_000_000) {
        return Err("A FlexRay bit rate is 2.5, 5 or 10 Mbit/s.".into());
    }
    if !(1_000..=16_000).contains(&cluster.cycle_length_us) {
        return Err("The FlexRay cycle length must be between 1 and 16 ms.".into());
    }
    if cluster.static_slot_count == 0 || cluster.static_slot_count > 1023 {
        return Err("A FlexRay cluster has 1 to 1023 static slots.".into());
    }
    if cluster.static_slot_length_us == 0 {
        return Err("The static slot length must be positive.".into());
    }
    if cluster.payload_length_static == 0 || cluster.payload_length_static > 127 {
        return Err("The static payload is 1 to 127 16-bit words.".into());
    }
    if cluster.mini_slot_count > 7986 {
        return Err("A FlexRay cluster has at most 7986 minislots.".into());
    }
    if cluster.mini_slot_count > 0 && cluster.mini_slot_length_us == 0 {
        return Err(
            "The minislot length must be positive when the dynamic segment is used.".into(),
        );
    }
    if cluster.coldstart_attempts > 31 {
        return Err("Cold-start attempts must be 0 to 31.".into());
    }
    if cluster.cycle_count_max > 63 {
        return Err("The cycle counter maximum must be 0 to 63.".into());
    }
    let static_time = u64::from(cluster.static_slot_count)
        .saturating_mul(u64::from(cluster.static_slot_length_us));
    let dynamic_time =
        u64::from(cluster.mini_slot_count).saturating_mul(u64::from(cluster.mini_slot_length_us));
    let total = static_time
        .saturating_add(dynamic_time)
        .saturating_add(u64::from(cluster.symbol_window_us))
        .saturating_add(u64::from(cluster.nit_us));
    if total != u64::from(cluster.cycle_length_us) {
        return Err(format!(
            "Static slots, minislots, symbol window and NIT must add up to the FlexRay cycle length (currently {total} µs, cycle is {} µs).",
            cluster.cycle_length_us
        ));
    }
    Ok(())
}

fn validate_flexray_frame(
    frame: &FlexRayFrame,
    cluster: &FlexRayCluster,
    length: u32,
) -> Result<(), String> {
    if frame.slot_id == 0 || frame.slot_id > 2047 {
        return Err("A FlexRay slot ID is 1 to 2047.".into());
    }
    if frame.base_cycle > cluster.cycle_count_max {
        return Err(format!(
            "Base cycle {} exceeds the cluster's cycle counter maximum {}.",
            frame.base_cycle, cluster.cycle_count_max
        ));
    }
    if !matches!(frame.cycle_repetition, 1 | 2 | 4 | 8 | 16 | 32 | 64) {
        return Err("Cycle repetition must be 1, 2, 4, 8, 16, 32 or 64.".into());
    }
    if frame.channel == FlexRayChannels::Ab && cluster.channels != FlexRayChannels::Ab {
        return Err("The frame uses both channels but the cluster is single-channel.".into());
    }
    if length == 0 || length > 254 || length % 2 != 0 {
        return Err("A FlexRay frame is an even number of bytes from 2 to 254.".into());
    }
    if frame.is_static(cluster) {
        let expected = u32::from(cluster.payload_length_static) * 2;
        if length != expected {
            return Err(format!(
                "A static FlexRay frame must use the cluster payload of {expected} byte(s)."
            ));
        }
    }
    Ok(())
}

fn edit_frame(project: &mut Project, key: Key, edit: &MatrixEdit) -> Result<(), String> {
    let Some(frame) = project.comm.frame(key.id).cloned() else {
        return Err("That frame is no longer in the matrix.".into());
    };
    let current_pdu = project.comm.frame_pdu_id(key.id);
    let network = edit.network.map(NetworkId).unwrap_or(frame.network);
    if !network.is_none() && project.comm.network(network).is_none() {
        return Err("That network is not in the matrix.".into());
    }
    let ethernet = project
        .comm
        .network(network)
        .is_some_and(|network| network.medium.eq_ignore_ascii_case("ETHERNET"));
    let flexray = project
        .comm
        .network(network)
        .is_some_and(|network| network.medium.eq_ignore_ascii_case("FLEXRAY"));
    let network_can_fd = project
        .comm
        .network(network)
        .is_some_and(|network| network.can_fd);
    let length = edit.length.unwrap_or(frame.length);
    let frame_can_fd = !ethernet && !flexray && (edit.can_fd.unwrap_or(frame.can_fd));
    let flexray_cluster = project
        .comm
        .network(network)
        .and_then(|network| network.flexray.as_ref())
        .cloned()
        .unwrap_or_default();
    let flexray_frame = if flexray {
        let value = edit
            .flexray_frame
            .clone()
            .or_else(|| frame.flexray.clone())
            .unwrap_or(FlexRayFrame {
                slot_id: 1,
                base_cycle: 0,
                cycle_repetition: 1,
                channel: flexray_cluster.channels,
                payload_preamble: false,
                message_id: None,
            });
        validate_flexray_frame(&value, &flexray_cluster, length)?;
        Some(value)
    } else {
        None
    };
    let vlan = if ethernet {
        match edit.frame_vlan {
            Some(vlan) => vlan,
            None => frame.vlan_id,
        }
    } else {
        None
    };
    if let Some(vlan) = vlan {
        if vlan > 4095 {
            return Err("A VLAN identifier must be between 0 and 4095.".into());
        }
        if !project
            .comm
            .network(network)
            .is_some_and(|network| network.vlans.contains(&vlan))
        {
            let name = project
                .comm
                .network(network)
                .map(|network| network.name.clone())
                .unwrap_or_default();
            return Err(format!("VLAN {vlan} is not configured on network {name}."));
        }
    }
    if flexray {
        // `validate_flexray_frame` already checked the payload and static length.
    } else if ethernet {
        if length == 0 || length > 9000 {
            return Err("An Ethernet frame is 1 to 9000 bytes long.".into());
        }
    } else if frame_can_fd {
        if !network_can_fd {
            return Err(
                "This network does not support CAN FD; enable it before marking a CAN FD frame."
                    .into(),
            );
        }
        if length == 0 || length > 64 {
            return Err("A CAN FD frame is 1 to 64 bytes long.".into());
        }
    } else if length == 0 || length > 8 {
        return Err(
            "A classic CAN frame is 1 to 8 bytes long; mark the frame as CAN FD for larger payloads."
                .into(),
        );
    }
    let multi_mappings = match &edit.frame_pdus {
        Some(items) => {
            if !flexray && items.len() > 1 {
                return Err("Only a FlexRay frame can carry more than one PDU.".into());
            }
            let mut ranges: Vec<(u32, u32, String)> = vec![];
            let mut seen: Vec<PduId> = vec![];
            for item in items {
                let pdu_id = PduId(item.pdu);
                let Some(pdu) = project.comm.pdu(pdu_id) else {
                    return Err("A mapped PDU is not in the matrix.".into());
                };
                if seen.contains(&pdu_id) {
                    return Err(format!("PDU {} is mapped twice to this frame.", pdu.name));
                }
                seen.push(pdu_id);
                if pdu.kind != PduKind::Signal {
                    return Err(format!(
                        "PDU {} is not a signal PDU; a FlexRay frame can map only signal PDUs.",
                        pdu.name
                    ));
                }
                if item.start_position % 8 != 0 {
                    return Err(format!(
                        "PDU {} must start at a byte-aligned bit position.",
                        pdu.name
                    ));
                }
                let start = item.start_position;
                let end = start + pdu.length * 8;
                if end > length * 8 {
                    return Err(format!(
                        "PDU {} is {} byte(s) long and does not fit the {} byte(s) of frame {}.",
                        pdu.name, pdu.length, length, frame.name
                    ));
                }
                if let Some((_, _, other_name)) = ranges
                    .iter()
                    .find(|(other_start, other_end, _)| start < *other_end && *other_start < end)
                {
                    return Err(format!(
                        "PDU {} overlaps PDU {} in frame {}.",
                        pdu.name, other_name, frame.name
                    ));
                }
                ranges.push((start, end, pdu.name.clone()));
            }
            Some(items.clone())
        }
        None => None,
    };
    let target_pdu = match &multi_mappings {
        Some(items) => items.first().map(|item| PduId(item.pdu)),
        None => edit
            .frame_pdu
            .map(|pdu| pdu.map(PduId))
            .unwrap_or(current_pdu),
    };
    let can_id = edit.can_id.unwrap_or(frame.can_id);
    let extended = edit.extended.unwrap_or(frame.extended);
    if !ethernet && !flexray {
        if extended {
            if can_id > 0x1FFF_FFFF {
                return Err("An extended CAN identifier is at most 0x1FFFFFFF.".into());
            }
        } else if can_id > 0x7FF {
            return Err("A standard CAN identifier is at most 0x7FF.".into());
        }
        if let Some(twin) = project.comm.frames.iter().find(|other| {
            other.id != FrameId(key.id)
                && other.network == network
                && other.can_id == can_id
                && can_id != 0
        }) {
            return Err(format!(
                "0x{can_id:X} is already used by frame {} on that network.",
                twin.name
            ));
        }
    }
    let selected_senders: Vec<EcuId> = edit
        .senders
        .as_ref()
        .map(|senders| senders.iter().map(|id| EcuId(*id)).collect())
        .unwrap_or_else(|| {
            let frame_senders = project.comm.frame_relation_senders(frame.id);
            if !frame_senders.is_empty() {
                frame_senders
            } else {
                project
                    .comm
                    .frame_pdu_id(key.id)
                    .and_then(|id| project.comm.pdu(id))
                    .map(|pdu| project.comm.pdu_senders(pdu.id))
                    .unwrap_or_default()
            }
        });
    let selected_senders = validate_senders(project, &selected_senders, None)?;
    if let Some(pdu) = project
        .comm
        .frame_pdu_id(key.id)
        .and_then(|id| project.comm.pdu(id))
    {
        let outside: Vec<EcuId> = project
            .comm
            .pdu_senders(pdu.id)
            .into_iter()
            .filter(|id| !selected_senders.contains(id))
            .collect();
        if !outside.is_empty() {
            return Err(format!(
                "PDU {} has sender(s) outside the frame's sender list.",
                pdu.name
            ));
        }
    }
    if let Some(name) = &edit.name {
        rename_or_refuse(project, key, name)?;
    }
    if let Some(pdu) = target_pdu
        && project.comm.pdu(pdu).is_none()
    {
        return Err("That PDU is not in the matrix.".into());
    }
    let current_mapping = project.comm.frame_pdu_mapping(key.id);
    let start_position = edit
        .pdu_start_position
        .unwrap_or_else(|| current_mapping.map(|m| m.start_position).unwrap_or(0));
    let byte_order = edit.pdu_byte_order.unwrap_or_else(|| {
        current_mapping
            .map(|m| m.byte_order)
            .unwrap_or(ByteOrder::LeastSignificantFirst)
    });
    if start_position % 8 != 0 {
        return Err("A PDU must be placed at a byte-aligned bit position.".into());
    }
    if let Some(pdu) = target_pdu.and_then(|id| project.comm.pdu(id))
        && u64::from(start_position / 8) + u64::from(pdu.length) > u64::from(length)
    {
        return Err(format!(
            "PDU {} is {} byte(s) long, but the frame is only {} byte(s).",
            pdu.name, pdu.length, length
        ));
    }
    if let Some(pdu) = target_pdu.and_then(|id| project.comm.pdu(id)) {
        if project.comm.pdu_container(pdu.id).is_some() {
            return Err(
                "A contained PDU cannot be mapped to a frame; its container is mapped instead."
                    .into(),
            );
        }
        if project.comm.multiplexed_parent(pdu.id).is_some() {
            return Err(
                "A multiplexed part cannot be mapped to a frame; the multiplexed PDU is mapped instead."
                    .into(),
            );
        }
        if pdu.kind == PduKind::Container && !frame_can_fd {
            return Err("A ContainerIPdu must be carried by a CAN FD frame.".into());
        }
    }
    if target_pdu != current_pdu {
        if let Some(old) = current_pdu {
            link_pdu_frame(project, old.get(), None);
        }
        if let Some(pdu) = target_pdu {
            link_pdu_frame(project, pdu.get(), Some(key.id));
        }
    }
    if target_pdu.is_some()
        && let Some(mapping) = project.comm.frame_pdu_mapping_mut(key.id)
    {
        mapping.start_position = start_position;
        mapping.byte_order = byte_order;
    }
    if edit.sender.is_some() || edit.receivers.is_some() {
        let Some(pdu_id) = target_pdu else {
            return Err("Attach a PDU to the frame before editing its sender/receivers.".into());
        };
        let Some(pdu) = project.comm.pdu(pdu_id).cloned() else {
            return Err("That PDU is not in the matrix.".into());
        };
        let sender = edit.sender.map(EcuId).unwrap_or_else(|| {
            project
                .comm
                .pdu_relation_senders(pdu.id)
                .first()
                .copied()
                .unwrap_or(EcuId::NONE)
        });
        if !sender.is_none() && project.comm.ecu(sender).is_none() {
            return Err("That ECU is not in the matrix.".into());
        }
        let mut receivers: Vec<EcuId> = edit
            .receivers
            .as_ref()
            .map(|ids| ids.iter().map(|id| EcuId(*id)).collect())
            .unwrap_or_else(|| project.comm.pdu_relation_receivers(pdu.id));
        if receivers.iter().any(|id| project.comm.ecu(*id).is_none()) {
            return Err("A receiving ECU is not in the matrix.".into());
        }
        receivers.sort();
        receivers.dedup();
        if !sender.is_none() && receivers.contains(&sender) {
            return Err("The sending ECU cannot also receive this PDU.".into());
        }
        set_pdu_ecus(
            project,
            pdu_id.get(),
            sender.get(),
            &receivers.iter().map(|id| id.get()).collect::<Vec<_>>(),
        );
    }
    let cycle = match edit.cycle_ms {
        Some(cycle) => cycle.filter(|ms| *ms > 0),
        None => frame.cycle_ms,
    };
    let ethernet_frame = if ethernet {
        let mut value = frame.ethernet.clone().unwrap_or_default();
        if value.frame_type.trim().is_empty() {
            value.frame_type = "IEEE802.3".into();
        }
        Some(value)
    } else {
        None
    };
    if let Some(item) = project.comm.frame_mut(key.id) {
        item.can_id = if ethernet || flexray { 0 } else { can_id };
        item.extended = if ethernet || flexray { false } else { extended };
        item.length = length;
        item.network = network;
        item.cycle_ms = if flexray { None } else { cycle };
        item.can_fd = frame_can_fd;
        item.vlan_id = vlan;
        item.ethernet = ethernet_frame;
        item.flexray = flexray_frame;
    }
    if let Some(items) = multi_mappings {
        project
            .comm
            .frame_pdu_mappings
            .retain(|mapping| mapping.frame != FrameId(key.id));
        for item in items {
            let pdu = PduId(item.pdu);
            project
                .comm
                .frame_pdu_mappings
                .retain(|mapping| mapping.pdu != pdu);
            let id = FramePduMappingId(project.comm.frame_pdu_mappings.len() as u32);
            project.comm.frame_pdu_mappings.push(FramePduMapping {
                id,
                frame: FrameId(key.id),
                pdu,
                start_position: item.start_position,
                byte_order: item.byte_order.unwrap_or(ByteOrder::LeastSignificantFirst),
            });
        }
    }
    project
        .comm
        .replace_frame_senders(FrameId(key.id), &selected_senders);
    project.matrix_edited = true;
    project.touch();
    Ok(())
}

fn edit_network(project: &mut Project, key: Key, edit: &MatrixEdit) -> Result<(), String> {
    let Some(current) = project.comm.network(key.id).cloned() else {
        return Err("That network is no longer in the matrix.".into());
    };
    if let Some(name) = &edit.name {
        rename_or_refuse(project, key, name)?;
    }
    let legacy_fd = edit
        .medium
        .as_deref()
        .is_some_and(|medium| medium.eq_ignore_ascii_case("CAN FD"));
    let medium = edit
        .medium
        .as_deref()
        .map(str::trim)
        .filter(|medium| !legacy_fd || !medium.eq_ignore_ascii_case("CAN FD"))
        .unwrap_or(&current.medium)
        .to_string();
    let ethernet = medium.eq_ignore_ascii_case("Ethernet");
    let flexray = medium.eq_ignore_ascii_case("FlexRay");
    if !ethernet && !flexray && !medium.eq_ignore_ascii_case("CAN") {
        return Err("A network medium is CAN, Ethernet or FlexRay.".into());
    }
    let mut can_fd = !ethernet && !flexray && (edit.can_fd.unwrap_or(current.can_fd || legacy_fd));
    let mut data_rate = match edit.data_rate {
        Some(rate) => rate,
        None if ethernet || flexray => None,
        None => current.data_rate,
    };
    if can_fd {
        let rate = data_rate.ok_or_else(|| {
            "CAN FD support needs a data-phase bit rate (for example 2000000 bit/s).".to_string()
        })?;
        if rate == 0 || rate > 100_000_000 {
            return Err("The CAN FD data-phase bit rate is out of range.".into());
        }
    } else {
        data_rate = None;
    }
    if ethernet {
        can_fd = false;
        data_rate = None;
    }
    let flexray_cluster = if flexray {
        let value = edit
            .flexray_cluster
            .clone()
            .or_else(|| current.flexray.clone())
            .unwrap_or_default();
        validate_flexray_cluster(&value)?;
        Some(value)
    } else {
        None
    };
    let flexray_bit_rate = flexray_cluster
        .as_ref()
        .map(|cluster| cluster.bit_rate)
        .unwrap_or_default();
    let vlans = if ethernet {
        let mut ids = edit.vlans.clone().unwrap_or_else(|| current.vlans.clone());
        if ids.iter().any(|id| *id > 4095) {
            return Err("A VLAN identifier must be between 0 and 4095.".into());
        }
        ids.sort_unstable();
        ids.dedup();
        for frame in project
            .comm
            .frames
            .iter()
            .filter(|frame| frame.network == NetworkId(key.id))
        {
            if let Some(vlan) = frame.vlan_id
                && !ids.contains(&vlan)
            {
                return Err(format!(
                    "Frame {} still uses VLAN {vlan}; move it to another VLAN before removing that VLAN.",
                    frame.name
                ));
            }
        }
        ids
    } else {
        vec![]
    };
    let physical_layer = if ethernet {
        match edit.physical_layer {
            Some(value) => value,
            None => current.physical_layer,
        }
    } else {
        None
    };
    let previous_vlans = current.vlans.clone();
    if let Some(item) = project.comm.network_mut(key.id) {
        if let Some(cluster) = &edit.cluster {
            item.cluster = cluster.trim().to_string();
        } else if flexray {
            item.cluster = format!("FlexRay, {flexray_bit_rate} bit/s");
        }
        item.medium = medium;
        item.can_fd = can_fd;
        item.data_rate = data_rate;
        item.vlans = vlans;
        item.physical_layer = physical_layer;
        item.flexray = flexray_cluster.clone();
    }
    if flexray {
        let cluster = flexray_cluster.clone().unwrap_or_default();
        for frame in project
            .comm
            .frames
            .iter_mut()
            .filter(|frame| frame.network == NetworkId(key.id))
        {
            if frame.flexray.is_none() {
                frame.flexray = Some(FlexRayFrame {
                    slot_id: 1,
                    base_cycle: 0,
                    cycle_repetition: 1,
                    channel: cluster.channels,
                    payload_preamble: false,
                    message_id: None,
                });
                frame.can_id = 0;
                frame.extended = false;
                frame.can_fd = false;
                frame.length = u32::from(cluster.payload_length_static) * 2;
            }
        }
    }
    if let Some(connector) = project
        .comm
        .network(NetworkId(key.id))
        .map(crate::model::EcuConnectorType::of)
    {
        for relation in project
            .comm
            .ecu_network_relations
            .iter_mut()
            .filter(|relation| relation.network == NetworkId(key.id))
        {
            relation.connector_type = connector;
        }
    }
    if ethernet {
        project
            .comm
            .sync_network_vlans(NetworkId(key.id), &previous_vlans);
    } else {
        project.comm.clear_network_vlans(NetworkId(key.id));
        for frame in project
            .comm
            .frames
            .iter_mut()
            .filter(|frame| frame.network == NetworkId(key.id))
        {
            frame.vlan_id = None;
        }
    }
    if let Some(ecus) = &edit.ecus {
        let mut ids: Vec<EcuId> = ecus.iter().map(|id| EcuId(*id)).collect();
        ids.sort();
        ids.dedup();
        if ids.iter().any(|id| project.comm.ecu(*id).is_none()) {
            return Err("An ECU is not in the matrix.".into());
        }
        project.comm.replace_network_ecus(NetworkId(key.id), &ids);
    }
    project.matrix_edited = true;
    project.touch();
    Ok(())
}
