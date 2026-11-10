//! Signals, their compu methods, units, base types and notes.

use super::*;

impl<'a> MatrixWriter<'a> {
    pub(super) fn write_signals(&mut self) {
        let signals = self.comm.signals.clone();
        let mut undeclared = 0usize;
        let mut written_systems = std::collections::HashSet::new();
        for signal in &signals {
            let Some(short) = self.signal_short.get(&signal.id).cloned() else {
                continue;
            };
            let Some(pdu_id) = self.signal_pdu.get(&signal.id).copied() else {
                continue;
            };
            let Some(pdu_short) = self.pdu_short.get(&pdu_id).cloned() else {
                continue;
            };
            let system_path = self.system_paths[&signal.id].clone();

            let mut xml = format!("<I-SIGNAL>\n  <SHORT-NAME>{short}</SHORT-NAME>\n");
            if let Some(comment) = &signal.comment {
                let _ = write!(
                    xml,
                    "  <DESC>\n    <L-2 L=\"FOR-ALL\">{}</L-2>\n  </DESC>\n",
                    escape(comment)
                );
            }
            // The network representation is written locally on this I-SIGNAL.
            // Without a policy, older tools assume it comes from a ComSpec and
            // make the signal's base type / computation method read-only.
            xml.push_str("  <DATA-TYPE-POLICY>OVERRIDE</DATA-TYPE-POLICY>\n");
            if let Some(value) = signal.init_value {
                let _ = write!(
                    xml,
                    "  <INIT-VALUE>\n    <NUMERICAL-VALUE-SPECIFICATION>\n      <VALUE>{}</VALUE>\n    </NUMERICAL-VALUE-SPECIFICATION>\n  </INIT-VALUE>\n",
                    number(value)
                );
            }
            let _ = writeln!(xml, "  <LENGTH>{}</LENGTH>", signal.length);
            if signal.base_type.is_none() {
                undeclared += 1;
            }
            let key = base_key(self.comm, signal);
            let base = &self.base_short[&key];
            let _ = write!(
                xml,
                "  <NETWORK-REPRESENTATION-PROPS>\n    <SW-DATA-DEF-PROPS-VARIANTS>\n      <SW-DATA-DEF-PROPS-CONDITIONAL>\n        <BASE-TYPE-REF DEST=\"SW-BASE-TYPE\">/Matrix/BaseTypes/{}</BASE-TYPE-REF>\n      </SW-DATA-DEF-PROPS-CONDITIONAL>\n    </SW-DATA-DEF-PROPS-VARIANTS>\n  </NETWORK-REPRESENTATION-PROPS>\n",
                escape(base)
            );
            let _ = write!(
                xml,
                "  <SYSTEM-SIGNAL-REF DEST=\"SYSTEM-SIGNAL\">{system_path}</SYSTEM-SIGNAL-REF>\n</I-SIGNAL>"
            );
            self.tree.push(&["Matrix", "Signals", &pdu_short], xml);

            // One SYSTEM-SIGNAL may be referenced by several I-SIGNALs. Write it
            // once, from the first instance, so fan-out survives the round trip.
            if !written_systems.insert(system_path.clone()) {
                continue;
            }
            let compu = self.write_compu(signal, &pdu_short, &short);
            let system_short = signal
                .system_signal
                .and_then(|id| self.system_short.get(&id).cloned())
                .unwrap_or_else(|| short.clone());
            let mut system =
                format!("<SYSTEM-SIGNAL>\n  <SHORT-NAME>{system_short}</SHORT-NAME>\n");
            if signal.system_signal.is_none() {
                // Carry the physical properties without pretending the matrix
                // has a logical system signal of its own.
                system.push_str(&description_xml(
                    crate::model::SYNTHETIC_SYSTEM_SIGNAL_MARKER,
                    "  ",
                ));
            }
            if let Some(path) = compu {
                let _ = write!(
                    system,
                    "  <PHYSICAL-PROPS>\n    <SW-DATA-DEF-PROPS-VARIANTS>\n      <SW-DATA-DEF-PROPS-CONDITIONAL>\n        <COMPU-METHOD-REF DEST=\"COMPU-METHOD\">{path}</COMPU-METHOD-REF>\n      </SW-DATA-DEF-PROPS-CONDITIONAL>\n    </SW-DATA-DEF-PROPS-VARIANTS>\n  </PHYSICAL-PROPS>\n"
                );
            }
            system.push_str("</SYSTEM-SIGNAL>");
            if signal.system_signal.is_some() {
                self.tree.push(&["Matrix", "SystemSignals"], system);
            } else {
                self.tree
                    .push(&["Matrix", "SystemSignals", &pdu_short], system);
            }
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
        let default_encoding = signal.values.is_empty()
            && signal.factor == 1.0
            && signal.offset == 0.0
            && signal.unit.as_deref().is_none_or(str::is_empty);
        // A default encoding needs no method of its own, but when the matrix
        // already gives it a catalog name, writing that method keeps the name
        // through a save and read-back (and keeps shared methods shared).
        if default_encoding && signal.compu_method.is_none() {
            return None;
        }
        // Several signals can share one catalog method; write it once under the
        // name the catalog gave it, so a save-and-read-back keeps the name. The
        // range is per signal, so signals with different limits get their own
        // method (the catalog itself carries no range).
        let range_key = format!(
            "{:?}|{:?}|{}|{}",
            signal.min, signal.max, signal.min_open, signal.max_open
        );
        let cache_key = signal
            .compu_method
            .map(|id| format!("{}|{range_key}", id.get()));
        if let Some(key) = &cache_key
            && let Some(path) = self.compu_paths.get(key)
        {
            return Some(path.clone());
        }
        let catalog_name = signal.compu_method.and_then(|id| {
            self.comm
                .compu_methods
                .iter()
                .find(|method| method.id == id)
                .map(|method| method.name.clone())
        });
        let name = self.compu_names.unique(
            &catalog_name.unwrap_or_else(|| format!("{pdu_short}{short}")),
            &signal.id.get().to_string(),
        );
        let unit = signal
            .unit
            .as_deref()
            .filter(|unit| !unit.is_empty())
            .map(|unit| self.unit(unit));
        let combined = !signal.values.is_empty() && (signal.factor != 1.0 || signal.offset != 0.0);
        let category = if combined {
            "SCALE_LINEAR_AND_TEXTTABLE"
        } else if signal.values.is_empty() {
            "LINEAR"
        } else {
            "TEXTTABLE"
        };
        let mut xml = format!(
            "<COMPU-METHOD>\n  <SHORT-NAME>{name}</SHORT-NAME>\n  <CATEGORY>{category}</CATEGORY>\n"
        );
        if let Some(path) = &unit {
            let _ = writeln!(xml, "  <UNIT-REF DEST=\"UNIT\">{path}</UNIT-REF>");
        }
        xml.push_str("  <COMPU-INTERNAL-TO-PHYS>\n    <COMPU-SCALES>\n");
        if !signal.values.is_empty() {
            let mut labels = BTreeSet::new();
            for (value, text) in &signal.values {
                let label = enum_label(text, *value, &mut labels);
                let _ = write!(
                    xml,
                    "      <COMPU-SCALE>\n        <SHORT-LABEL>{label}</SHORT-LABEL>\n        <SYMBOL>{label}</SYMBOL>\n        <LOWER-LIMIT>{value}</LOWER-LIMIT>\n        <UPPER-LIMIT>{value}</UPPER-LIMIT>\n        <COMPU-CONST>\n          <VT>{}</VT>\n        </COMPU-CONST>\n      </COMPU-SCALE>\n",
                    escape(text)
                );
            }
        }
        if combined || signal.values.is_empty() {
            let limits = if signal.min.is_none() && signal.max.is_none() {
                // No stated range: leave the scale open. Writing the raw value
                // that happens to map to the offset would claim it is the only
                // value the signal can take.
                String::new()
            } else {
                let mut lower = signal.min;
                let mut upper = signal.max;
                let mut lower_open = signal.min_open;
                let mut upper_open = signal.max_open;
                if signal.factor < 0.0 {
                    std::mem::swap(&mut lower, &mut upper);
                    std::mem::swap(&mut lower_open, &mut upper_open);
                }
                let raw = |value: f64| {
                    if signal.factor != 0.0 {
                        (value - signal.offset) / signal.factor
                    } else {
                        value
                    }
                };
                let lower_text = lower
                    .map(|value| number(raw(value)))
                    .unwrap_or_else(|| "-INF".into());
                let upper_text = upper
                    .map(|value| number(raw(value)))
                    .unwrap_or_else(|| "INF".into());
                let lower_open = if lower.is_some() && lower_open {
                    " INTERVAL-TYPE=\"OPEN\""
                } else {
                    ""
                };
                let upper_open = if upper.is_some() && upper_open {
                    " INTERVAL-TYPE=\"OPEN\""
                } else {
                    ""
                };
                format!(
                    "        <LOWER-LIMIT{lower_open}>{lower_text}</LOWER-LIMIT>\n        <UPPER-LIMIT{upper_open}>{upper_text}</UPPER-LIMIT>\n"
                )
            };
            let _ = write!(
                xml,
                "      <COMPU-SCALE>\n{}        <COMPU-RATIONAL-COEFFS>\n          <COMPU-NUMERATOR>\n            <V>{}</V>\n            <V>{}</V>\n          </COMPU-NUMERATOR>\n          <COMPU-DENOMINATOR>\n            <V>1</V>\n          </COMPU-DENOMINATOR>\n        </COMPU-RATIONAL-COEFFS>\n      </COMPU-SCALE>\n",
                limits,
                number(signal.offset),
                number(signal.factor)
            );
        }
        xml.push_str("    </COMPU-SCALES>\n  </COMPU-INTERNAL-TO-PHYS>\n</COMPU-METHOD>");
        self.tree.push(&["Matrix", "CompuMethods"], xml);
        let path = format!("/Matrix/CompuMethods/{name}");
        if let Some(key) = cache_key {
            self.compu_paths.insert(key, path.clone());
        }
        Some(path)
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
        for key in self.used_bases.clone() {
            let Some(short) = self.base_short.get(&key).cloned() else {
                continue;
            };
            let (size, encoding) = match &key {
                BaseKey::Catalog(id) => self
                    .comm
                    .base_type(*id)
                    .map(|base| (base.size, base.encoding.clone()))
                    .unwrap_or((8, "NONE".into())),
                BaseKey::Platform(name) => {
                    let (size, encoding) = crate::model::platform_shape(name);
                    (size, encoding.to_string())
                }
            };
            let xml = format!(
                "<SW-BASE-TYPE>\n  <SHORT-NAME>{}</SHORT-NAME>\n  <CATEGORY>FIXED_LENGTH</CATEGORY>\n  <BASE-TYPE-SIZE>{size}</BASE-TYPE-SIZE>\n  <BASE-TYPE-ENCODING>{encoding}</BASE-TYPE-ENCODING>\n</SW-BASE-TYPE>",
                escape(&short)
            );
            self.tree.push(&["Matrix", "BaseTypes"], xml);
        }
    }

    pub(super) fn write_signal_groups(&mut self) {
        for group in self.comm.groups.clone() {
            let Some(short) = self.group_short.get(&group.id).cloned() else {
                continue;
            };
            let members = self.comm.group_members(group.id);
            if members.is_empty() {
                self.lines.push(ReportLine::new(
                    ReportKind::Note,
                    "RXA-3307",
                    Some(Key::new(Kind::SignalGroup, group.id)),
                    format!("Signal group {}", group.name),
                    "None of its members is a signal in the written traffic, so the group is not written.",
                ));
                continue;
            }
            let description = self
                .comm
                .description(Key::new(Kind::SignalGroup, group.id))
                .map(|text| description_xml(text, "  "))
                .unwrap_or_default();

            // COM signal groups live in one PDU. A logical group that spans
            // PDUs is written as one I-SIGNAL-GROUP per PDU under a shared
            // SYSTEM-SIGNAL-GROUP, which is the standard fan-out shape.
            let mut by_pdu: BTreeMap<PduId, Vec<IsignalId>> = BTreeMap::new();
            for id in &members {
                if let Some(pdu) = self.comm.pdu_of(*id) {
                    by_pdu.entry(pdu).or_default().push(*id);
                }
            }
            for (pdu, ids) in &by_pdu {
                let Some(pdu_short) = self.pdu_short.get(pdu) else {
                    continue;
                };
                let mut refs = String::new();
                for id in ids {
                    let Some(path) = self.signal_paths.get(id) else {
                        continue;
                    };
                    let _ = writeln!(
                        refs,
                        "    <I-SIGNAL-REF DEST=\"I-SIGNAL\">{path}</I-SIGNAL-REF>"
                    );
                }
                let xml = format!(
                    "<I-SIGNAL-GROUP>\n  <SHORT-NAME>{short}</SHORT-NAME>\n{description}  <I-SIGNAL-REFS>\n{refs}  </I-SIGNAL-REFS>\n  <SYSTEM-SIGNAL-GROUP-REF DEST=\"SYSTEM-SIGNAL-GROUP\">/Matrix/SystemSignalGroups/{short}</SYSTEM-SIGNAL-GROUP-REF>\n</I-SIGNAL-GROUP>"
                );
                self.tree.push(&["Matrix", "SignalGroups", pdu_short], xml);
            }
            self.written_groups += 1;

            // Older Vector editors list the system-level group; without it the
            // Signal Groups view is empty even though the I-SIGNAL-GROUP exists.
            let mut system_refs = String::new();
            let mut seen = BTreeSet::new();
            for id in &members {
                let Some(path) = self.system_paths.get(id) else {
                    continue;
                };
                if !seen.insert(path.clone()) {
                    continue;
                }
                let _ = writeln!(
                    system_refs,
                    "    <SYSTEM-SIGNAL-REF DEST=\"SYSTEM-SIGNAL\">{path}</SYSTEM-SIGNAL-REF>"
                );
            }
            if !system_refs.is_empty() {
                let xml = format!(
                    "<SYSTEM-SIGNAL-GROUP>\n  <SHORT-NAME>{short}</SHORT-NAME>\n{description}  <SYSTEM-SIGNAL-REFS>\n{system_refs}  </SYSTEM-SIGNAL-REFS>\n</SYSTEM-SIGNAL-GROUP>"
                );
                self.tree.push(&["Matrix", "SystemSignalGroups"], xml);
            }
        }
    }

    pub(super) fn write_notes(&mut self) {
        self.lines.push(ReportLine::new(
            ReportKind::Note,
            "RXA-3309",
            None,
            "Written matrix",
            "Only the communication matrix is written: SWCs, ECUC configuration, UUIDs, original package paths, DATA-CONSTR transfer properties and vendor extensions are not carried over.",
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
        if self
            .comm
            .pdus
            .iter()
            .any(|pdu| pdu.kind == crate::model::PduKind::Secured)
        {
            self.lines.push(ReportLine::new(
                ReportKind::Note,
                "RXA-3309",
                None,
                "Secured PDUs",
                "A SecuredIPdu is written with its payload triggering and secure communication properties. Group routing is written on the payload I-SIGNAL-I-PDU, because ISignalIPduGroup cannot name a secured PDU. SecOC keys, CryptoServiceMappings and algorithm configuration are not part of the written matrix.",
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
            .any(|frame| frame.ethernet.is_some() && self.comm.frame_pdu_id(frame.id).is_some())
        {
            self.lines.push(ReportLine::new(
                ReportKind::NeedsReview,
                "RXA-3310",
                None,
                "Ethernet frame PDU links",
                "AUTOSAR does not define PduToFrameMapping for EthernetFrame. The tool keeps the frame-to-PDU link so Save Matrix can read the file back, and writes SoAd PDU routes separately when the matrix has them.",
            ));
        }
        let mut unknown_frame_kinds: Vec<&str> = vec![];
        for frame in &self.comm.frames {
            let Some(ethernet) = &frame.ethernet else {
                continue;
            };
            let kind = ethernet.frame_type.trim();
            if !kind.is_empty()
                && !matches!(kind, "IEEE802.3" | "Generic" | "User defined" | "IEEE1722")
                && !unknown_frame_kinds.contains(&kind)
            {
                unknown_frame_kinds.push(kind);
            }
        }
        if !unknown_frame_kinds.is_empty() {
            self.lines.push(ReportLine::new(
                ReportKind::NeedsReview,
                "RXA-3311",
                None,
                "Unknown Ethernet frame kinds",
                format!(
                    "The frame kind label(s) {} are not AUTOSAR Ethernet frame types; those frames are written as base ETHERNET-FRAME.",
                    unknown_frame_kinds.join(", ")
                ),
            ));
        }
    }
}
