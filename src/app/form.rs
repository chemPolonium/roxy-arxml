//! The matrix form's field model and controls.

use super::*;

pub(super) struct FormValues {
    pub(super) name: String,
    pub(super) start_bit: String,
    pub(super) length: String,
    pub(super) factor: String,
    pub(super) offset: String,
    pub(super) min: String,
    pub(super) max: String,
    pub(super) unit: String,
    pub(super) can_id: String,
    pub(super) cycle: String,
    pub(super) cluster: String,
    pub(super) medium: String,
    pub(super) signed: bool,
    pub(super) intel: bool,
    pub(super) pdu: Option<u32>,
    pub(super) frame: Option<u32>,
    pub(super) sender: Option<u32>,
    pub(super) receivers: Vec<u32>,
    pub(super) members: Vec<u32>,
    pub(super) network: Option<u32>,
}

pub(super) fn text_number(value: f64) -> String {
    if (value - value.round()).abs() < f64::EPSILON {
        format!("{}", value as i64)
    } else {
        format!("{value}")
    }
}

/// A name the new object can take as it stands, so the form opens with something the
/// operator can accept or overwrite instead of an empty box that hides a refusal.
pub(super) fn fresh_name(project: &Project, kind: Kind) -> String {
    let base = match kind {
        Kind::Ecu => "NewEcu",
        Kind::Network => "NewNetwork",
        Kind::Frame => "NewFrame",
        Kind::Pdu => "NewPdu",
        Kind::Signal => "NewSignal",
        Kind::SignalGroup => "NewGroup",
        _ => "NewObject",
    };
    let mut name = base.to_string();
    let mut suffix = 2;
    while matrix::name_taken(&project.comm, kind, &name, u32::MAX) {
        name = format!("{base}{suffix}");
        suffix += 1;
    }
    name
}

pub(super) fn form_values(project: &Project, kind: Kind, key: Option<Key>) -> FormValues {
    let mut values = FormValues {
        name: fresh_name(project, kind),
        start_bit: "0".into(),
        length: "8".into(),
        factor: "1".into(),
        offset: "0".into(),
        min: "0".into(),
        max: "0".into(),
        unit: String::new(),
        can_id: "0".into(),
        cycle: String::new(),
        cluster: String::new(),
        medium: "CAN".into(),
        signed: false,
        intel: false,
        pdu: project.comm.pdus.first().map(|pdu| pdu.id),
        frame: None,
        sender: None,
        receivers: vec![],
        members: vec![],
        network: project.comm.networks.first().map(|network| network.id),
    };
    let Some(key) = key else {
        return values;
    };
    match kind {
        Kind::Signal => {
            if let Some(signal) = project.comm.signal(key.id) {
                values.name = signal.name.clone();
                values.pdu = Some(signal.pdu);
                values.start_bit = signal.start_bit.to_string();
                values.length = signal.length.to_string();
                values.signed = signal.signed;
                values.intel = signal.byte_order == model::ByteOrder::LeastSignificantFirst;
                values.factor = text_number(signal.factor);
                values.offset = text_number(signal.offset);
                values.min = text_number(signal.min);
                values.max = text_number(signal.max);
                values.unit = signal.unit.clone().unwrap_or_default();
            }
        }
        Kind::Pdu => {
            if let Some(pdu) = project.comm.pdu(key.id) {
                values.name = pdu.name.clone();
                values.length = pdu.length.to_string();
                values.frame = pdu.frame;
                values.sender = Some(pdu.sender);
                values.receivers = pdu.receivers.clone();
            }
        }
        Kind::Frame => {
            if let Some(frame) = project.comm.frame(key.id) {
                values.name = frame.name.clone();
                values.can_id = format!("0x{:X}", frame.can_id);
                values.length = frame.length.to_string();
                values.cycle = frame.cycle_ms.map(|ms| ms.to_string()).unwrap_or_default();
                values.network = Some(frame.network);
            }
        }
        Kind::Ecu => {
            if let Some(ecu) = project.comm.ecu(key.id) {
                values.name = ecu.name.clone();
            }
        }
        Kind::Network => {
            if let Some(network) = project.comm.network(key.id) {
                values.name = network.name.clone();
                values.cluster = network.cluster.clone();
                values.medium = network.medium.clone();
            }
        }
        Kind::SignalGroup => {
            if let Some(group) = project.comm.group(key.id) {
                values.name = group.name.clone();
                values.members = group.signals.clone();
            }
        }
        _ => {}
    }
    values
}

/// A scrollable set of checkboxes for a PDU's receivers or a signal group's
/// members. The checked set is the whole field: unchecking writes the shorter
/// list, it does not invent a "none" sentinel.
pub(super) fn member_picker(
    label: &'static str,
    candidates: &[(String, u32)],
    selection: &Entity<MemberSelection>,
    cx: &mut App,
) -> AnyElement {
    let selected = selection.read(cx).ids.clone();
    let selected_names: Vec<String> = candidates
        .iter()
        .filter(|(_, id)| selected.contains(id))
        .map(|(name, _)| {
            name.split("  ·  ")
                .next()
                .unwrap_or(name)
                .to_string()
        })
        .collect();
    let summary = if selected_names.len() > 2 {
        format!(
            "{} · +{} more",
            selected_names[..2].join(", "),
            selected_names.len() - 2
        )
    } else {
        selected_names.join(", ")
    };
    let mut rows = v_flex().w_full().gap_1().max_h(px(150.)).overflow_y_scrollbar();
    if candidates.is_empty() {
        rows = rows.child(Label::new("No ECUs or signals to choose from yet."));
    }
    for (name, id) in candidates {
        let selection = selection.clone();
        let id = *id;
        rows = rows.child(
            Checkbox::new(("member", id))
                .label(name.clone())
                .checked(selected.contains(&id))
                .small()
                .on_click(move |checked, _window, cx| {
                    selection.update(cx, |state, cx| {
                        state.set(id, *checked);
                        cx.notify();
                    });
                }),
        );
    }
    v_flex()
        .w_full()
        .gap_1()
        .child(Label::new(format!("{label} · {} selected", selected.len())))
        .when(!summary.is_empty(), |picker| {
            picker.child(Label::new(summary).text_sm().w_full())
        })
        .child(rows)
        .into_any_element()
}

/// One label and one control, the unit every row of the matrix form uses.
pub(super) fn form_row(label: &'static str, control: AnyElement) -> AnyElement {
    h_flex()
        .w_full()
        .items_center()
        .gap_3()
        .child(div().w(px(92.)).flex_shrink_0().child(Label::new(label)))
        .child(div().flex_1().min_w_0().child(control))
        .into_any_element()
}

pub(super) fn field_u32(text: &str, label: &str) -> Result<u32, String> {
    let text = text.trim();
    let (digits, radix) = match text.strip_prefix("0x").or_else(|| text.strip_prefix("0X")) {
        Some(rest) => (rest, 16),
        None => (text, 10),
    };
    if digits.is_empty() {
        return Err(format!("{label} needs a number."));
    }
    u32::from_str_radix(digits, radix)
        .map_err(|_| format!("{label}: {text:?} is not a whole number."))
}

pub(super) fn field_f64(text: &str, label: &str) -> Result<f64, String> {
    let text = text.trim();
    if text.is_empty() {
        return Err(format!("{label} needs a number."));
    }
    text.parse::<f64>()
        .map_err(|_| format!("{label}: {text:?} is not a number."))
}

/// The list the form shows for a relation starts with "— none —"; everything after it
/// maps to a real id by name.
pub(super) fn related_id(chosen: Option<&String>, items: &[(String, u32)]) -> Option<u32> {
    chosen.and_then(|name| {
        items
            .iter()
            .find(|(item, _)| item == name)
            .map(|(_, id)| *id)
    })
}

pub(super) fn related_items(items: &[(String, u32)], none: bool) -> Vec<String> {
    let mut names: Vec<String> = items.iter().map(|(name, _)| name.clone()).collect();
    if none {
        names.insert(0, "— none —".into());
    }
    names
}

pub(super) fn related_index(id: Option<u32>, items: &[(String, u32)], none: bool) -> Option<IndexPath> {
    let offset = usize::from(none);
    id.and_then(|id| items.iter().position(|(_, item)| *item == id))
        .map(|index| IndexPath::new(index + offset))
}

/// `Window::dispatch_action` only walks the path of the node holding the window
/// focus, so a click anywhere outside that path is silently dropped - which an
/// operator reads as an interface that does nothing until something else has
/// been clicked first. Going through the view handle works on the first frame.
pub(super) fn tap<A, H>(
    view: Entity<Workbench>,
    action: A,
    handler: H,
) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static
where
    A: gpui_kit::Action + Clone + 'static,
    H: Fn(&mut Workbench, &A, &mut Window, &mut Context<Workbench>) + 'static,
{
    move |_event, window, cx| {
        let action = action.clone();
        view.update(cx, |this, cx| handler(this, &action, window, cx));
    }
}
