//! Signals, their compu methods, units, base types and notes.

use super::*;

impl<'a> MatrixWriter<'a> {
    pub(super) fn write_signals(&mut self) {
        let signals = self.comm.signals.clone();
        let mut undeclared = 0usize;
        for signal in &signals {
            let Some(short) = self.signal_short.get(&signal.id).cloned() else {
                continue;
            };
            let Some(pdu_short) = self.pdu_short.get(&signal.pdu).cloned() else {
                continue;
            };
            let system_path = self.system_paths[&signal.id].clone();
            let compu = self.write_compu(signal, &pdu_short, &short);

            let mut xml = format!("<I-SIGNAL>\n  <SHORT-NAME>{short}</SHORT-NAME>\n");
            if let Some(comment) = &signal.comment {
                let _ = write!(
                    xml,
                    "  <DESC>\n    <L-2 L=\"FOR-ALL\">{}</L-2>\n  </DESC>\n",
                    escape(comment)
                );
            }
            let _ = writeln!(xml, "  <LENGTH>{}</LENGTH>", signal.length);
            if signal.base_type.is_none() {
                undeclared += 1;
            }
            let base = platform_base(signal);
            self.used_bases.insert(base.clone());
            let _ = write!(
                xml,
                "  <NETWORK-REPRESENTATION-PROPS>\n    <SW-DATA-DEF-PROPS-VARIANTS>\n      <SW-DATA-DEF-PROPS-CONDITIONAL>\n        <BASE-TYPE-REF DEST=\"SW-BASE-TYPE\">/Matrix/BaseTypes/{}</BASE-TYPE-REF>\n      </SW-DATA-DEF-PROPS-CONDITIONAL>\n    </SW-DATA-DEF-PROPS-VARIANTS>\n  </NETWORK-REPRESENTATION-PROPS>\n",
                escape(&base)
            );
            let _ = write!(
                xml,
                "  <SYSTEM-SIGNAL-REF DEST=\"SYSTEM-SIGNAL\">{system_path}</SYSTEM-SIGNAL-REF>\n</I-SIGNAL>"
            );
            self.tree.push(&["Matrix", "Signals", &pdu_short], xml);

            let mut system = format!("<SYSTEM-SIGNAL>\n  <SHORT-NAME>{short}</SHORT-NAME>\n");
            if let Some(path) = compu {
                let _ = write!(
                    system,
                    "  <PHYSICAL-PROPS>\n    <SW-DATA-DEF-PROPS-VARIANTS>\n      <SW-DATA-DEF-PROPS-CONDITIONAL>\n        <COMPU-METHOD-REF DEST=\"COMPU-METHOD\">{path}</COMPU-METHOD-REF>\n      </SW-DATA-DEF-PROPS-CONDITIONAL>\n    </SW-DATA-DEF-PROPS-VARIANTS>\n  </PHYSICAL-PROPS>\n"
                );
            }
            system.push_str("</SYSTEM-SIGNAL>");
            self.tree
                .push(&["Matrix", "SystemSignals", &pdu_short], system);
        }
        if undeclared > 0 {
            self.lines.push(ReportLine::new(
                ReportKind::Note,
                "RXA-3303",
                None,
                "Written signals",
                format!(
                    "{undeclared} signal(s) stated no storage type; the written file states the platform type chosen from their width and sign, so those signals will read back as declared."
                ),
            ));
        }
    }

    fn write_compu(&mut self, signal: &Signal, pdu_short: &str, short: &str) -> Option<String> {
        if signal.values.is_empty()
            && signal.factor == 1.0
            && signal.offset == 0.0
            && signal.unit.as_deref().is_none_or(str::is_empty)
        {
            return None;
        }
        let name = self
            .compu_names
            .unique(&format!("{pdu_short}{short}"), &signal.id.to_string());
        let unit = signal
            .unit
            .as_deref()
            .filter(|unit| !unit.is_empty())
            .map(|unit| self.unit(unit));
        let mut xml = format!("<COMPU-METHOD>\n  <SHORT-NAME>{name}</SHORT-NAME>\n");
        if !signal.values.is_empty() {
            let _ = writeln!(xml, "  <CATEGORY>TEXTTABLE</CATEGORY>");
            if let Some(path) = &unit {
                let _ = writeln!(xml, "  <UNIT-REF DEST=\"UNIT\">{path}</UNIT-REF>");
            }
            xml.push_str("  <COMPU-INTERNAL-TO-PHYS>\n    <COMPU-SCALES>\n");
            let mut labels = BTreeSet::new();
            for (value, text) in &signal.values {
                let label = enum_label(text, *value, &mut labels);
                let _ = write!(
                    xml,
                    "      <COMPU-SCALE>\n        <SHORT-LABEL>{label}</SHORT-LABEL>\n        <SYMBOL>{label}</SYMBOL>\n        <LOWER-LIMIT>{value}</LOWER-LIMIT>\n        <UPPER-LIMIT>{value}</UPPER-LIMIT>\n        <COMPU-CONST>\n          <VT>{}</VT>\n        </COMPU-CONST>\n      </COMPU-SCALE>\n",
                    escape(text)
                );
            }
            xml.push_str("    </COMPU-SCALES>\n  </COMPU-INTERNAL-TO-PHYS>\n");
            if signal.factor != 1.0 || signal.offset != 0.0 {
                self.lines.push(
                    ReportLine::new(
                        ReportKind::NeedsReview,
                        "RXA-3304",
                        Some(Key::new(Kind::Signal, signal.id)),
                        format!("Signal {}", signal.name),
                        format!(
                            "It carries both a text table and the scaling factor {}, offset {}; the matrix file carries the table only.",
                            number(signal.factor),
                            number(signal.offset)
                        ),
                    )
                    .action("Edit the signal and set factor 1 and offset 0."),
                );
            }
        } else {
            let _ = writeln!(xml, "  <CATEGORY>LINEAR</CATEGORY>");
            if let Some(path) = &unit {
                let _ = writeln!(xml, "  <UNIT-REF DEST=\"UNIT\">{path}</UNIT-REF>");
            }
            let limits = if signal.min == signal.max {
                // No stated range: leave the scale open. Writing the raw value
                // that happens to map physical 0 would claim it is the only one.
                String::new()
            } else {
                let (mut lower, mut upper) = if signal.factor != 0.0 {
                    (
                        (signal.min - signal.offset) / signal.factor,
                        (signal.max - signal.offset) / signal.factor,
                    )
                } else {
                    (signal.min, signal.max)
                };
                if lower > upper {
                    std::mem::swap(&mut lower, &mut upper);
                }
                format!(
                    "        <LOWER-LIMIT>{}</LOWER-LIMIT>\n        <UPPER-LIMIT>{}</UPPER-LIMIT>\n",
                    number(lower),
                    number(upper)
                )
            };
            let _ = write!(
                xml,
                "  <COMPU-INTERNAL-TO-PHYS>\n    <COMPU-SCALES>\n      <COMPU-SCALE>\n{}        <COMPU-RATIONAL-COEFFS>\n          <COMPU-NUMERATOR>\n            <V>{}</V>\n            <V>{}</V>\n          </COMPU-NUMERATOR>\n          <COMPU-DENOMINATOR>\n            <V>1</V>\n          </COMPU-DENOMINATOR>\n        </COMPU-RATIONAL-COEFFS>\n      </COMPU-SCALE>\n    </COMPU-SCALES>\n  </COMPU-INTERNAL-TO-PHYS>\n",
                limits,
                number(signal.offset),
                number(signal.factor)
            );
        }
        xml.push_str("</COMPU-METHOD>");
        self.tree.push(&["Matrix", "CompuMethods"], xml);
        Some(format!("/Matrix/CompuMethods/{name}"))
    }

    fn unit(&mut self, unit: &str) -> String {
        if let Some(short) = self.units.get(unit) {
            return format!("/Matrix/Units/{short}");
        }
        let catalog = self
            .comm
            .units
            .iter()
            .find(|item| item.display_name == unit);
        let short = catalog
            .map(|item| item.short_name.clone())
            .unwrap_or_else(|| self.unit_names.unique(unit, "u"));
        if short != identifier(unit) {
            self.lines.push(ReportLine::new(
                ReportKind::Note,
                "RXA-3305",
                None,
                format!("Unit {unit}"),
                format!(
                    "Written as {short}: the ARXML unit name uses only letters and digits, and the matrix text {unit} stays as its display name."
                ),
            ));
        }
        let xml = format!(
            "<UNIT>\n  <SHORT-NAME>{short}</SHORT-NAME>\n  <DISPLAY-NAME>{}</DISPLAY-NAME>\n  <FACTOR-SI-TO-UNIT>{}</FACTOR-SI-TO-UNIT>\n  <OFFSET-SI-TO-UNIT>{}</OFFSET-SI-TO-UNIT>\n</UNIT>",
            escape(unit),
            number(catalog.map(|item| item.factor_si_to_unit).unwrap_or(1.0)),
            number(catalog.map(|item| item.offset_si_to_unit).unwrap_or(0.0))
        );
        self.tree.push(&["Matrix", "Units"], xml);
        self.units.insert(unit.to_string(), short.clone());
        format!("/Matrix/Units/{short}")
    }

    pub(super) fn write_base_types(&mut self) {
        for base in self.used_bases.clone() {
            let (size, encoding) = base_shape(&base);
            let xml = format!(
                "<SW-BASE-TYPE>\n  <SHORT-NAME>{}</SHORT-NAME>\n  <CATEGORY>FIXED_LENGTH</CATEGORY>\n  <BASE-TYPE-SIZE>{size}</BASE-TYPE-SIZE>\n  <BASE-TYPE-ENCODING>{encoding}</BASE-TYPE-ENCODING>\n</SW-BASE-TYPE>",
                escape(&base)
            );
            self.tree.push(&["Matrix", "BaseTypes"], xml);
        }
    }

    pub(super) fn write_signal_groups(&mut self) {
        for group in self.comm.groups.clone() {
            let Some(short) = self.group_short.get(&group.id).cloned() else {
                continue;
            };
            let mut refs = String::new();
            let mut count = 0usize;
            for id in &group.signals {
                let Some(path) = self.signal_paths.get(id) else {
                    continue;
                };
                let _ = writeln!(
                    refs,
                    "    <I-SIGNAL-REF DEST=\"I-SIGNAL\">{path}</I-SIGNAL-REF>"
                );
                count += 1;
            }
            if count == 0 {
                self.lines.push(ReportLine::new(
                    ReportKind::Note,
                    "RXA-3307",
                    Some(Key::new(Kind::SignalGroup, group.id)),
                    format!("Signal group {}", group.name),
                    "None of its members is a signal in the written traffic, so the group is not written.",
                ));
                continue;
            }
            let xml = format!(
                "<I-SIGNAL-GROUP>\n  <SHORT-NAME>{short}</SHORT-NAME>\n  <I-SIGNAL-REFS>\n{refs}  </I-SIGNAL-REFS>\n</I-SIGNAL-GROUP>"
            );
            self.tree.push(&["Matrix", "SignalGroups"], xml);
            self.written_groups += 1;
        }
    }

    pub(super) fn write_notes(&mut self) {
        self.lines.push(ReportLine::new(
            ReportKind::Note,
            "RXA-3309",
            None,
            "Written matrix",
            "Only the communication matrix is written: SWCs, ECUC configuration, UUIDs, original package paths, initial values, data constraints, transfer properties and vendor extensions are not carried over.",
        ));
        if self
            .comm
            .pdus
            .iter()
            .any(|pdu| pdu.kind == crate::model::PduKind::Container)
        {
            self.lines.push(ReportLine::new(
                ReportKind::Note,
                "RXA-3309",
                None,
                "Container PDUs",
                "A ContainerIPdu is written with its contained PDU triggerings. Group routing is written on the contained I-SIGNAL-I-PDUs, because a container is not a member of an I-SIGNAL-I-PDU group.",
            ));
        }
        self.lines.push(ReportLine::new(
            ReportKind::Note,
            "RXA-3309",
            None,
            "Source files",
            "This is a new file; the imported matrices were not modified.",
        ));
        if self
            .comm
            .frames
            .iter()
            .any(|frame| frame.ethernet.is_some() && frame.pdu != u32::MAX)
        {
            self.lines.push(ReportLine::new(
                ReportKind::NeedsReview,
                "RXA-3310",
                None,
                "Ethernet frame PDU links",
                "AUTOSAR does not define PduToFrameMapping for EthernetFrame. The tool keeps the frame-to-PDU link so Save Matrix can read the file back; model Ethernet PDU exchange through SocketAddress/SoAd configuration.",
            ));
        }
        if self.comm.frames.iter().any(|frame| {
            frame
                .ethernet
                .as_ref()
                .is_some_and(|ethernet| {
                    let kind = ethernet.frame_type.trim();
                    !kind.is_empty() && kind != "IEEE802.3"
                })
        }) {
            self.lines.push(ReportLine::new(
                ReportKind::NeedsReview,
                "RXA-3311",
                None,
                "Ethernet frame kinds",
                "Generic, user-defined and IEEE1722 Ethernet frames are imported for visibility, but AUTOSAR's EthernetFrame has no FRAME-TYPE and the type-specific attributes are not modeled; Save Matrix writes a base ETHERNET-FRAME.",
            ));
        }
    }
}
