//! The Mapping Rules page: the editable rules and their consequences on this matrix.

use super::*;

impl Workbench {
    pub fn render_rules(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let _ = window;
        let section = self.rules_section.min(SECTIONS.len() - 1);
        let problems: Vec<AnyElement> = model::rule_errors(&self.project.rules)
            .iter()
            .map(rule_problem_row)
            .collect();
        let blocked = !problems.is_empty();

        let list = v_flex()
            .w(px(250.))
            .flex_shrink_0()
            .h_full()
            .min_h_0()
            // Five wrapped titles are taller than a short centre pane, and
            // without this the list overflowed under the example band.
            .overflow_y_scrollbar()
            .gap_1()
            .p_2()
            .children(SECTIONS.iter().enumerate().map(|(index, (title, detail))| {
                ListItem::new(format!("rule-section-{index}"))
                    .child(
                        v_flex()
                            .w_full()
                            .min_w_0()
                            .child(h_flex().w_full().child(*title))
                            .child(Label::new(*detail)),
                    )
                    .selected(index == section)
                    .on_click(cx.listener(move |this, _event, _window, cx| {
                        this.rules_section = index;
                        cx.notify();
                    }))
                    .into_any_element()
            }));

        let editor = v_flex()
            .flex_1()
            .min_w_0()
            .h_full()
            .overflow_y_scrollbar()
            .child(self.rules_editor(section, cx));

        v_flex()
            .size_full()
            .min_w_0()
            .child(style::page_header(
                "Mapping Rules",
                vec![
                    Button::new("rules-preview")
                        .label("Preview Changes")
                        .icon(IconName::Eye)
                        .outline()
                        .tooltip("Count what the current rules would produce, without touching the model")
                        .on_click(cx.listener(|this, _event, window, cx| {
                            this.preview_rules(window, cx);
                        }))
                        .into_any_element(),
                    Button::new("rules-apply")
                        .label("Apply and Regenerate")
                        .icon(IconName::Sparkles)
                        .primary()
                        .disabled(blocked)
                        .tooltip(if blocked {
                            "Fix the invalid prefix or package first"
                        } else {
                            "Rebuild interfaces, data elements and data types from these rules"
                        })
                        .on_click(|_event, window, cx| {
                            window.dispatch_action(Box::new(GenerateInterfaces), cx);
                        })
                        .into_any_element(),
                ]
            ))
            .children(problems)
            .child(
                h_flex()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .items_stretch()
                    .child(list)
                    .child(editor),
            )
            .child(
                h_flex()
                    .w_full()
                    .flex_shrink_0()
                    .items_center()
                    .gap_3()
                    .px_3()
                    .py_1()
                    .child(
                        h_flex()
                            .child(Label::new("EXAMPLE")),
                    )
                    .child(
                        h_flex()
                            .flex_1()
                            .min_w_0()
                            .text_xs()
                            .overflow_hidden()
                            .text_ellipsis()
                            .whitespace_nowrap()
                            .child(model::rule_preview_example(&self.project)),
                    ),
            )
            .into_any_element()
    }

    fn rules_editor(&mut self, section: usize, cx: &mut Context<Self>) -> AnyElement {
        // `rule_options` answers the three choice rules in section order.
        let impact = self.rule_impact();
        let empty: Vec<(String, String, bool)> = Vec::new();
        let rows = impact.get(section).map(|(_, rows)| rows).unwrap_or(&empty);
        let rules = &self.project.rules;
        let body: Vec<AnyElement> = match section {
            0 => {
                let current = GROUPING
                    .iter()
                    .position(|(value, _, _)| *value == rules.grouping);
                vec![
                    field(
                        "Group signals into",
                        GROUPING
                            .iter()
                            .find(|(value, _, _)| Some(*value) == current.map(|i| GROUPING[i].0))
                            .map(|(_, label, detail)| format!("{label} — {detail}"))
                            .as_deref()
                            .unwrap_or(""),
                        RadioGroup::horizontal("rule-grouping")
                            .selected_index(current)
                            .children(GROUPING.iter().map(|(value, label, _)| {
                                Radio::new(format!("{value:?}")).label(*label)
                            }))
                            .on_click(cx.listener(|this, index: &usize, _window, cx| {
                                if let Some((value, _, _)) = GROUPING.get(*index) {
                                    this.begin_edit("interface grouping rule");
                                    this.project.rules.grouping = *value;
                                    this.touch_rules(cx);
                                }
                            }))
                            .into_any_element(),
                    ),
                    field(
                        "Interface prefix",
                        "Kept short so names stay readable in System Composer.",
                        div()
                            .w(px(220.))
                            .child(Input::new(&self.prefix_input).small())
                            .into_any_element(),
                    ),
                    field(
                        "Package",
                        "Where interfaces and types are placed on export.",
                        div()
                            .w(px(320.))
                            .child(Input::new(&self.package_input).small())
                            .into_any_element(),
                    ),
                    field(
                        "On this matrix",
                        "What each grouping choice gives here, from a trial generation.",
                        impact_rows(rows),
                    ),
                ]
            }
            1 => {
                let current = NAMING.iter().position(|(value, _)| *value == rules.naming);
                vec![
                    field(
                        "Data element name",
                        "Renaming later keeps the link to the source signal.",
                        RadioGroup::horizontal("rule-naming")
                            .selected_index(current)
                            .children(NAMING.iter().map(|(value, label)| {
                                Radio::new(format!("{value:?}")).label(*label)
                            }))
                            .on_click(cx.listener(|this, index: &usize, _window, cx| {
                                if let Some((value, _)) = NAMING.get(*index) {
                                    this.begin_edit("data element naming rule");
                                    this.project.rules.naming = *value;
                                    this.touch_rules(cx);
                                }
                            }))
                            .into_any_element(),
                    ),
                    info("Example", &model::rule_preview_example(&self.project), cx),
                    field(
                        "On this matrix",
                        "The name the first data element gets under each choice.",
                        impact_rows(rows),
                    ),
                ]
            }
            2 => {
                let current = TYPE_MAPPING
                    .iter()
                    .position(|(value, _)| *value == rules.type_mapping);
                vec![
                    field(
                        "Type source",
                        "A type is never invented: an unconfirmed one is marked Needs Review.",
                        RadioGroup::horizontal("rule-type")
                            .selected_index(current)
                            .children(TYPE_MAPPING.iter().map(|(value, label)| {
                                Radio::new(format!("{value:?}")).label(*label)
                            }))
                            .on_click(cx.listener(|this, index: &usize, _window, cx| {
                                if let Some((value, _)) = TYPE_MAPPING.get(*index) {
                                    this.begin_edit("data type mapping rule");
                                    this.project.rules.type_mapping = *value;
                                    this.touch_rules(cx);
                                }
                            }))
                            .into_any_element(),
                    ),
                    field(
                        "Duplicate signals",
                        "Skipped duplicates stay Unmapped and are reported.",
                        Checkbox::new("rule-duplicates")
                            .label("Skip duplicate signal definitions")
                            .checked(rules.skip_duplicate_signals)
                            .on_click(cx.listener(|this, on: &bool, _window, cx| {
                                this.begin_edit("skip-duplicate-signals");
                                this.project.rules.skip_duplicate_signals = *on;
                                this.touch_rules(cx);
                            }))
                            .into_any_element(),
                    ),
                    field(
                        "On this matrix",
                        "How many types each choice makes, and how many stay unconfirmed.",
                        impact_rows(rows),
                    ),
                ]
            }
            3 => {
                let scope = export_scope(&self.project);
                let mut rows = vec![
                    info("Scope", &scope, cx),
                    info(
                        "Scope",
                        "Export follows the signals each selected ECU sends or receives, then collects the interfaces, data elements and types they need.",
                        cx,
                    ),
                ];
                for ecu in self.project.comm.ecus.clone() {
                    let on = self.project.export_ecus.is_empty()
                        || self.project.export_ecus.contains(&ecu.id);
                    let ecu_id = ecu.id;
                    rows.push(
                        h_flex()
                            .w_full()
                            .flex_shrink_0()
                            .items_center()
                            .gap_3()
                            .child(
                                Checkbox::new(("export-ecu", ecu_id as usize))
                                    .label(ecu.name.clone())
                                    .checked(on)
                                    .on_click(cx.listener(move |this, on: &bool, window, cx| {
                                        this.set_export_ecu(ecu_id, *on, window, cx);
                                    })),
                            )
                            .into_any_element(),
                    );
                }
                rows
            }
            _ => {
                let mut rows = vec![info(
                    "Scope",
                    "Generation reads the signals of a PDU only while that PDU is switched on. What a PDU is for comes from the matrix; this tool never decides it from the name.",
                    cx,
                )];
                let mut pdus = self.project.comm.pdus.clone();
                pdus.sort_by(|left, right| left.name.cmp(&right.name));
                for pdu in pdus {
                    let id = pdu.id;
                    let sender = match pdu.sender {
                        u32::MAX => "no sender in the matrix".to_string(),
                        sender => self
                            .project
                            .comm
                            .ecu(sender)
                            .map(|ecu| format!("sent by {}", ecu.name))
                            .unwrap_or_else(|| "sender not in the matrix".into()),
                    };
                    rows.push(
                        h_flex()
                            .w_full()
                            .flex_shrink_0()
                            .items_center()
                            .gap_3()
                            .child(
                                Checkbox::new(("rule-pdu", id as usize))
                                    .label(pdu.name.clone())
                                    .checked(self.project.rules.includes(id))
                                    .on_click(cx.listener(move |this, on: &bool, _window, cx| {
                                        this.set_pdu_inclusion(id, *on, cx);
                                    })),
                            )
                            .child(style::hint(format!(
                                "{} signal(s), {}",
                                pdu.signals.len(),
                                sender
                            )))
                            .into_any_element(),
                    );
                }
                rows
            }
        };

        v_flex()
            .w_full()
            .gap_3()
            .p_3()
            .child(
                v_flex()
                    .gap_1()
                    .child(h_flex().child(SECTIONS[section].0))
                    .child(style::hint(SECTIONS[section].1)),
            )
            .children(body)
            .into_any_element()
    }

    fn preview_rules(&mut self, window: &mut Window, cx: &mut Context<Workbench>) {
        let report = model::preview_generation(&self.project);
        let decisions = report
            .lines
            .iter()
            .filter(|line| line.issue() != Issue::Ok)
            .count();
        self.project.generation = Some(report.clone());
        self.project.log(
            Phase::Generation,
            format!("{} Model unchanged.", report.headline()),
        );
        let note = if report.blocked() {
            Notification::error(format!(
                "{} The Apply button stays disabled until the rule inputs are valid.",
                report.headline()
            ))
        } else {
            Notification::info(format!(
                "{} {decisions} line(s) would need a decision — details in the Generation Log.",
                report.headline()
            ))
        };
        window.push_notification(note.title("Preview of mapping rules"), cx);
        self.bottom_tab = 2;
        self.show_problems = true;
        self.refresh_all(window, cx);
    }

    // ------------------------------------------------------------------
    // Export preview
    // ------------------------------------------------------------------
}
