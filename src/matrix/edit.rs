//! The matrix form: create an object, then apply the validated field edits.

use super::*;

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
    pub min: Option<f64>,
    pub max: Option<f64>,
    /// The full enum table; `None` leaves it alone, `Some(vec![])` clears it.
    pub values: Option<Vec<(i64, String)>>,
    /// The catalog entry this signal should use. The fields above remain the
    /// editable cache; the server links the entry after applying them.
    pub compu_method: Option<u32>,
    /// `Some(None)` clears the unit; `None` leaves it alone.
    #[serde(default, deserialize_with = "double_option")]
    pub unit: Option<Option<String>>,
    /// `Some(None)` detaches the PDU from its frame.
    #[serde(default, deserialize_with = "double_option")]
    pub frame: Option<Option<u32>>,
    pub sender: Option<u32>,
    /// Multi-sender selection. For a PDU this must be a subset of the frame's
    /// senders; for a signal it must be a subset of its PDU's senders.
    pub senders: Option<Vec<u32>>,
    /// The complete receiver list for a PDU. `None` leaves it alone.
    pub receivers: Option<Vec<u32>>,
    /// The complete member list for a signal group. `None` leaves it alone.
    pub signals: Option<Vec<u32>>,
    pub network: Option<u32>,
    pub can_id: Option<u32>,
    pub extended: Option<bool>,
    /// `Some(None)` detaches the frame from its PDU; `None` leaves it alone.
    #[serde(default, deserialize_with = "double_option")]
    pub frame_pdu: Option<Option<u32>>,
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
            Ok(())
        }
        Kind::SignalGroup => {
            let members = match &edit.signals {
                Some(ids) => {
                    if ids.iter().any(|id| project.comm.signal(*id).is_none()) {
                        return Err("A group member is not a signal in the matrix.".into());
                    }
                    let mut ids = ids.clone();
                    ids.sort();
                    ids.dedup();
                    Some(ids)
                }
                None => None,
            };
            if let Some(name) = &edit.name {
                rename_or_refuse(project, key, name)?;
            }
            let current_members = project
                .comm
                .group(key.id)
                .map(|group| group.signals.clone())
                .unwrap_or_default();
            let effective_members = members.as_deref().unwrap_or(&current_members);
            let allowed: Vec<u32> = effective_members
                .iter()
                .filter_map(|id| project.comm.signal(*id))
                .filter_map(|signal| project.comm.pdu(signal.pdu))
                .flat_map(pdu_sender_ids)
                .collect();
            let group_senders = edit
                .senders
                .as_ref()
                .map(|senders| validate_senders(project, senders, Some(&allowed)))
                .transpose()?;
            if let Some(members) = members {
                if let Some(group) = project.comm.group_mut(key.id) {
                    group.signals = members.clone();
                }
                for signal in &mut project.comm.signals {
                    if members.contains(&signal.id) {
                        signal.senders.clear();
                    }
                }
                project.matrix_edited = true;
                project.touch();
            }
            if let Some(senders) = group_senders {
                if let Some(group) = project.comm.group_mut(key.id) {
                    group.senders = senders.clone();
                }
                let members = project
                    .comm
                    .group(key.id)
                    .map(|group| group.signals.clone())
                    .unwrap_or_default();
                for signal in &mut project.comm.signals {
                    if members.contains(&signal.id) {
                        signal.senders.clear();
                    }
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
    senders: &[u32],
    allowed: Option<&[u32]>,
) -> Result<Vec<u32>, String> {
    let mut senders = senders.to_vec();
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

fn pdu_sender_ids(pdu: &Pdu) -> Vec<u32> {
    if !pdu.senders.is_empty() {
        pdu.senders.clone()
    } else if pdu.sender != u32::MAX {
        vec![pdu.sender]
    } else {
        vec![]
    }
}

fn normalize_values(values: &[(i64, String)]) -> Result<Vec<(i64, String)>, String> {    let mut seen = BTreeSet::new();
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

fn edit_signal(project: &mut Project, key: Key, edit: &MatrixEdit) -> Result<(), String> {
    let Some(signal) = project.comm.signal(key.id).cloned() else {
        return Err("That signal is no longer in the matrix.".into());
    };
    let length = edit.length.unwrap_or(signal.length);
    if length == 0 || length > 64 {
        return Err("A signal is 1 to 64 bits long.".into());
    }
    let start_bit = edit.start_bit.unwrap_or(signal.start_bit);
    if let Some(pdu) = edit.pdu
        && project.comm.pdu(pdu).is_none()
    {
        return Err("That PDU is not in the matrix.".into());
    }
    let target = edit.pdu.unwrap_or(signal.pdu);
    if let Some(pdu) = project.comm.pdu(target)
        && pdu.length > 0
        && u64::from(start_bit) + u64::from(length) > u64::from(pdu.length) * 8
    {
        return Err(format!(
            "Bits {}..{} do not fit PDU {}, which is {} byte(s) long.",
            start_bit,
            start_bit + length,
            pdu.name,
            pdu.length
        ));
    }
    let factor = edit.factor.unwrap_or(signal.factor);
    if factor == 0.0 {
        return Err("A factor of 0 would make every physical value the offset.".into());
    }
    let min = edit.min.unwrap_or(signal.min);
    let max = edit.max.unwrap_or(signal.max);
    if min > max {
        return Err(format!("The minimum {min} is above the maximum {max}."));
    }
    let values = match &edit.values {
        Some(values) => normalize_values(values)?,
        None => signal.values.clone(),
    };
    if let Some(id) = edit.compu_method
        && project
            .comm
            .compu_methods
            .iter()
            .all(|method| method.id != id)
    {
        return Err("That computation method is not in the catalog.".into());
    }
    let in_group = project
        .comm
        .groups
        .iter()
        .any(|group| group.signals.contains(&key.id));
    let signal_senders = match &edit.senders {
        Some(_) if in_group => {
            return Err(
                "A signal in a signal group inherits the group's sender selection.".into(),
            );
        }
        Some(senders) => {
            let allowed = project
                .comm
                .pdu(target)
                .map(pdu_sender_ids)
                .unwrap_or_default();
            Some(validate_senders(project, senders, Some(&allowed))?)
        }
        None => None,
    };
    if let Some(name) = &edit.name {
        rename_or_refuse(project, key, name)?;
    }
    if let Some(pdu) = edit.pdu
        && pdu != signal.pdu
    {
        move_signal(project, key.id, pdu);
    }
    if let Some(item) = project.comm.signal_mut(key.id) {
        item.start_bit = start_bit;
        item.length = length;
        if let Some(signed) = edit.signed {
            item.signed = signed;
        }
        if let Some(order) = edit.byte_order {
            item.byte_order = order;
        }
        item.factor = factor;
        item.offset = edit.offset.unwrap_or(signal.offset);
        item.min = min;
        item.max = max;
        item.values = values;
        if let Some(method) = edit.compu_method {
            item.compu_method = Some(method);
        }
        if let Some(unit) = &edit.unit {
            item.unit = unit
                .clone()
                .map(|text| text.trim().to_string())
                .filter(|text| !text.is_empty());
        }
        if let Some(senders) = signal_senders {
            item.senders = senders;
        }
    }
    project.matrix_edited = true;
    project.touch();
    Ok(())
}

fn edit_pdu(project: &mut Project, key: Key, edit: &MatrixEdit) -> Result<(), String> {
    let Some(pdu) = project.comm.pdu(key.id).cloned() else {
        return Err("That PDU is no longer in the matrix.".into());
    };
    let length = edit.length.unwrap_or(pdu.length);
    if length == 0 || length > 1500 {
        return Err("A PDU is 1 to 1500 bytes long.".into());
    }
    if let Some(signal) = project
        .comm
        .signals
        .iter()
        .filter(|signal| signal.pdu == key.id)
        .find(|signal| {
            u64::from(signal.start_bit) + u64::from(signal.length) > u64::from(length) * 8
        })
    {
        return Err(format!(
            "Signal {} ends at bit {}, so the PDU needs at least {} byte(s).",
            signal.name,
            signal.start_bit + signal.length,
            (u64::from(signal.start_bit) + u64::from(signal.length)).div_ceil(8)
        ));
    }
    let frame_id = edit.frame.unwrap_or(pdu.frame);
    if let Some(frame) = frame_id
        && project.comm.frame(frame).is_none()
    {
        return Err("That frame is not in the matrix.".into());
    }
    let allowed = frame_id
        .and_then(|id| project.comm.frame(id))
        .map(|frame| frame.senders.clone())
        .filter(|senders| !senders.is_empty());
    let all_ecus: Vec<u32> = project.comm.ecus.iter().map(|ecu| ecu.id).collect();
    let selected = edit
        .senders
        .clone()
        .or_else(|| {
            edit.sender
                .map(|sender| (sender != u32::MAX).then_some(vec![sender]).unwrap_or_default())
        })
        .unwrap_or_else(|| pdu_sender_ids(&pdu));
    let senders = validate_senders(
        project,
        &selected,
        Some(allowed.as_deref().unwrap_or(&all_ecus)),
    )?;
    let sender = senders.first().copied().unwrap_or(u32::MAX);
    let mut receivers = edit
        .receivers
        .clone()
        .unwrap_or_else(|| pdu.receivers.clone());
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
        && pdu.frame != frame
    {
        link_pdu_frame(project, key.id, frame);
    }
    if senders != pdu_sender_ids(&pdu) || receivers != pdu.receivers {
        let _ = set_pdu_ecus(project, key.id, sender, &receivers);
    }
    if let Some(item) = project.comm.pdu_mut(key.id) {
        item.length = length;
        item.senders = senders.clone();
    }
    for signal in &mut project.comm.signals {
        if signal.pdu == key.id {
            signal.senders.retain(|id| senders.contains(id));
        }
    }
    project.matrix_edited = true;
    project.touch();
    Ok(())
}

fn edit_frame(project: &mut Project, key: Key, edit: &MatrixEdit) -> Result<(), String> {
    let Some(frame) = project.comm.frame(key.id).cloned() else {
        return Err("That frame is no longer in the matrix.".into());
    };
    let network = edit.network.unwrap_or(frame.network);
    if network != u32::MAX && project.comm.network(network).is_none() {
        return Err("That network is not in the matrix.".into());
    }
    let ethernet = project
        .comm
        .network(network)
        .is_some_and(|network| network.medium.eq_ignore_ascii_case("ETHERNET"));
    let length = edit.length.unwrap_or(frame.length);
    if ethernet {
        if length == 0 || length > 9000 {
            return Err("An Ethernet frame is 1 to 9000 bytes long.".into());
        }
    } else {
        let can_fd = project
            .comm
            .network(network)
            .is_some_and(|network| network.can_fd);
        let max = if can_fd { 64 } else { 8 };
        if length == 0 || length > max {
            return Err(if can_fd {
                "A CAN FD frame is 1 to 64 bytes long.".into()
            } else {
                "A classic CAN frame is 1 to 8 bytes long; enable CAN FD for larger payloads."
                    .into()
            });
        }
    }
    let can_id = edit.can_id.unwrap_or(frame.can_id);
    let extended = edit.extended.unwrap_or(frame.extended);
    if !ethernet {
        if extended {
            if can_id > 0x1FFF_FFFF {
                return Err("An extended CAN identifier is at most 0x1FFFFFFF.".into());
            }
        } else if can_id > 0x7FF {
            return Err("A standard CAN identifier is at most 0x7FF.".into());
        }
        if let Some(twin) = project.comm.frames.iter().find(|other| {
            other.id != key.id && other.network == network && other.can_id == can_id && can_id != 0
        }) {
            return Err(format!(
                "0x{can_id:X} is already used by frame {} on that network.",
                twin.name
            ));
        }
    }
    let selected_senders = edit.senders.clone().unwrap_or_else(|| {
        if !frame.senders.is_empty() {
            frame.senders.clone()
        } else {
            project
                .comm
                .pdu(frame.pdu)
                .map(pdu_sender_ids)
                .unwrap_or_default()
        }
    });
    let selected_senders = validate_senders(project, &selected_senders, None)?;
    if let Some(pdu) = project
        .comm
        .pdus
        .iter()
        .find(|pdu| pdu.frame == Some(key.id))
    {
        let outside: Vec<u32> = pdu_sender_ids(pdu)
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
    let target_pdu = match edit.frame_pdu {
        Some(pdu) => pdu,
        None => (frame.pdu != u32::MAX).then_some(frame.pdu),
    };
    if let Some(pdu) = target_pdu
        && project.comm.pdu(pdu).is_none()
    {
        return Err("That PDU is not in the matrix.".into());
    }
    let current_pdu = (frame.pdu != u32::MAX).then_some(frame.pdu);
    if target_pdu != current_pdu {
        if let Some(old) = current_pdu {
            link_pdu_frame(project, old, None);
            if let Some(item) = project.comm.frame_mut(key.id) {
                item.pdu = u32::MAX;
            }
        }
        if let Some(pdu) = target_pdu {
            link_pdu_frame(project, pdu, Some(key.id));
        }
    }
    if edit.sender.is_some() || edit.receivers.is_some() {
        let Some(pdu_id) = target_pdu else {
            return Err("Attach a PDU to the frame before editing its sender/receivers.".into());
        };
        let Some(pdu) = project.comm.pdu(pdu_id).cloned() else {
            return Err("That PDU is not in the matrix.".into());
        };
        let sender = edit.sender.unwrap_or(pdu.sender);
        if sender != u32::MAX && project.comm.ecu(sender).is_none() {
            return Err("That ECU is not in the matrix.".into());
        }
        let mut receivers = edit.receivers.clone().unwrap_or_else(|| pdu.receivers.clone());
        if receivers.iter().any(|id| project.comm.ecu(*id).is_none()) {
            return Err("A receiving ECU is not in the matrix.".into());
        }
        receivers.sort();
        receivers.dedup();
        if sender != u32::MAX && receivers.contains(&sender) {
            return Err("The sending ECU cannot also receive this PDU.".into());
        }
        set_pdu_ecus(project, pdu_id, sender, &receivers);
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
        item.can_id = if ethernet { 0 } else { can_id };
        item.extended = if ethernet { false } else { extended };
        item.length = length;
        item.network = network;
        item.cycle_ms = cycle;
        item.ethernet = ethernet_frame;
        item.senders = selected_senders;
    }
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
    if !ethernet && !medium.eq_ignore_ascii_case("CAN") {
        return Err("A network medium is CAN or Ethernet.".into());
    }
    let mut can_fd = !ethernet
        && (edit.can_fd.unwrap_or(current.can_fd || legacy_fd));
    let mut data_rate = match edit.data_rate {
        Some(rate) => rate,
        None if ethernet => None,
        None => current.data_rate,
    };
    if can_fd {
        let rate = data_rate.ok_or_else(|| {
            "CAN FD support needs a data-phase bit rate (for example 2000000 bit/s)."
                .to_string()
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
    if let Some(item) = project.comm.network_mut(key.id) {
        if let Some(cluster) = &edit.cluster {
            item.cluster = cluster.trim().to_string();
        }
        item.medium = medium;
        item.can_fd = can_fd;
        item.data_rate = data_rate;
    }
    project.matrix_edited = true;
    project.touch();
    Ok(())
}
