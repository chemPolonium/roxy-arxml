//! The three non-grid pages: Overview, Mapping Rules and Export Preview.

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariant, ButtonVariants as _};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::description_list::{DescriptionItem, DescriptionList};
use gpui_kit::component::group_box::GroupBox;
use gpui_kit::component::input::Input;
use gpui_kit::component::label::Label;
use gpui_kit::component::list::ListItem;
use gpui_kit::component::notification::Notification;
use gpui_kit::component::radio::{Radio, RadioGroup};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Sizable as _, WindowExt as _, h_flex, v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, Context, IntoElement, ParentElement, SharedString, Styled as _, Window, div,
    px,
};

use crate::app::{ExportArxml, GenerateInterfaces, Page, SaveProject, ValidateModel, Workbench};
use crate::model::{
    self, ExportPlan, Grouping, Issue, Key, Kind, Naming, Phase, Project, Severity, TypeMapping,
};
use crate::style::{self, Tone};

const GROUPING: &[(Grouping, &str, &str)] = &[
    (
        Grouping::PerFrame,
        "Per frame",
        "One interface per frame the PDU is carried in.",
    ),
    (
        Grouping::PerSendingEcu,
        "Per sending ECU",
        "One interface per ECU that sends the PDU.",
    ),
    (
        Grouping::PerNetwork,
        "Per network",
        "One interface per network the frame belongs to.",
    ),
    (
        Grouping::PerSignalGroup,
        "Per signal group",
        "One interface per declared signal group; others fall back to one interface.",
    ),
    (
        Grouping::SingleInterface,
        "Single interface",
        "Everything into one sender-receiver interface.",
    ),
];

const NAMING: &[(Naming, &str)] = &[
    (Naming::KeepSignalName, "Keep signal name"),
    (Naming::UpperCamel, "Upper camel case"),
    (Naming::PrefixEcu, "Prefix sending ECU"),
];

const TYPE_MAPPING: &[(TypeMapping, &str)] = &[
    (TypeMapping::Conservative, "Flag the guessed type"),
    (TypeMapping::WithApplicationTypes, "Accept the guessed type"),
];

const SECTIONS: [(&str, &str); 5] = [
    (
        "Interface grouping",
        "Which signals share one sender-receiver interface.",
    ),
    (
        "Data element naming",
        "How a signal name becomes a data element name.",
    ),
    (
        "Data type mapping",
        "How a bit length and its scaling choose a data type.",
    ),
    (
        "ECU export filtering",
        "Which ECUs are written; dependencies are always collected.",
    ),
    (
        "Signal selection",
        "Which PDUs generation may read; excluded ones are reported signal by signal.",
    ),
];

impl Workbench {
    // ------------------------------------------------------------------
    // Overview
    // ------------------------------------------------------------------

    pub fn render_overview(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let counts = self.project.counts();
        let (errors, warnings) = self.project.problem_counts();
        let empty = self.project.is_empty();

        let status = if empty {
            ("Nothing loaded yet", Tone::Muted)
        } else if self.project.mock {
            (
                "Loaded as the built-in sample model, not read from a file",
                Tone::Warning,
            )
        } else {
            ("Parsed from ARXML", Tone::Success)
        };

        let mut cards = vec![
            (
                "Input",
                vec![
                    (
                        "File".into(),
                        self.project
                            .source_file
                            .clone()
                            .unwrap_or_else(|| "no file imported".into()),
                    ),
                    ("Project".into(), self.project.name.clone()),
                ],
                Some(status),
            ),
            (
                "Communication model",
                vec![
                    ("ECUs".into(), counts.ecus.to_string()),
                    ("Networks".into(), counts.networks.to_string()),
                    ("Frames".into(), counts.frames.to_string()),
                    ("PDUs".into(), counts.pdus.to_string()),
                    ("Signals".into(), counts.signals.to_string()),
                    ("Signal groups".into(), counts.groups.to_string()),
                ],
                None,
            ),
            (
                "Interface model",
                vec![
                    ("Interfaces".into(), counts.interfaces.to_string()),
                    ("Data elements".into(), counts.elements.to_string()),
                    ("Data types".into(), counts.types.to_string()),
                    ("Stage".into(), self.project.stage.label().into()),
                ],
                None,
            ),
            (
                "Last generation",
                match self.project.generation.as_ref() {
                    Some(report) => vec![
                        ("At".into(), report.stamp.clone()),
                        ("Result".into(), report.headline()),
                        (
                            "Written".into(),
                            if report.applied {
                                "yes, this is the model".into()
                            } else {
                                "no — preview only".into()
                            },
                        ),
                        ("Rules".into(), report.rules_digest()),
                    ],
                    None => vec![(
                        "Result".into(),
                        "not run yet — use Generate Interfaces".into(),
                    )],
                },
                None,
            ),
            (
                "Open problems",
                vec![
                    ("Errors".into(), errors.to_string()),
                    ("Warnings".into(), warnings.to_string()),
                    (
                        "Last export".into(),
                        self.project
                            .last_export
                            .clone()
                            .unwrap_or_else(|| "never".into()),
                    ),
                ],
                None,
            ),
        ];
        if empty {
            cards.truncate(1);
        }

        v_flex()
            .size_full()
            .min_w_0()
            .child(style::page_header(
                "Overview",
                Page::Overview.description(),
                vec![if self.project.mock {
                    style::mock_chip()
                } else {
                    div().into_any_element()
                }],
            ))
            .child(
                div().flex_1().min_h_0().overflow_y_scrollbar().child(
                    v_flex()
                        .w_full()
                        .gap_3()
                        .p_3()
                        .child(
                            h_flex().w_full().flex_wrap().gap_3().children(
                                cards.into_iter().map(|(title, rows, note)| {
                                    overview_card(title, rows, note, cx)
                                }),
                            ),
                        )
                        .child(self.next_steps(cx)),
                ),
            )
            .into_any_element()
    }

    fn next_steps(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let counts = self.project.counts();
        let step = |id: &'static str,
                    label: &'static str,
                    icon: IconName,
                    detail: &'static str,
                    run: &'static str,
                    cx: &mut Context<Self>| {
            h_flex()
                .w_full()
                .flex_shrink_0()
                .items_center()
                .gap_3()
                .child(
                    Button::new(id)
                        .label(label)
                        .icon(icon)
                        .outline()
                        .on_click(cx.listener(move |this, _event, window, cx| {
                            this.run_named(run, window, cx);
                        })),
                )
                .child(style::hint(detail))
                .into_any_element()
        };

        let steps: Vec<AnyElement> = if self.project.is_empty() {
            vec![
                step(
                    "step-import",
                    "Import a communication matrix",
                    IconName::Download,
                    crate::app::IMPORT_HINT,
                    "import",
                    cx,
                ),
                step(
                    "step-sample",
                    "Load the sample model",
                    IconName::FlaskConical,
                    "27 signals, 8 PDUs, 8 frames, 4 ECUs, with the rough edges a real matrix has.",
                    "sample",
                    cx,
                ),
            ]
        } else if counts.elements == 0 {
            let mut steps = vec![step(
                "step-generate",
                "Generate the interface model",
                IconName::Sparkles,
                "Applies the current mapping rules to every signal in the matrix.",
                "generate",
                cx,
            )];
            if self.project.generation.is_some() {
                steps.push(step(
                    "step-report",
                    "Read why nothing was generated",
                    IconName::FileSearch,
                    "The report lists every signal the rules left out, and the reason for each.",
                    "generation-report",
                    cx,
                ));
            }
            steps
        } else {
            vec![
                step(
                    "step-report",
                    "Read the generation report",
                    IconName::FileSearch,
                    "What the rules made, what they skipped, and what they left for you to decide.",
                    "generation-report",
                    cx,
                ),
                step(
                    "step-validate",
                    "Validate the model",
                    IconName::CircleCheck,
                    "Checks references, conflicts and unconfirmed data types.",
                    "validate",
                    cx,
                ),
                step(
                    "step-export",
                    "Review the export preview",
                    IconName::Upload,
                    "Shows what would be written for the selected ECUs, and what is missing.",
                    "export-preview",
                    cx,
                ),
                step(
                    "step-save",
                    "Save the project",
                    IconName::Save,
                    "Writes rules, interface model and traceability to a .roxyproj file.",
                    "save",
                    cx,
                ),
            ]
        };

        v_flex()
            .w_full()
            .gap_2()
            .child(style::caption("NEXT STEP"))
            .children(steps)
            .into_any_element()
    }

    /// One entry point for the overview buttons, so each button only names the
    /// command it runs.
    pub fn run_named(&mut self, name: &str, window: &mut Window, cx: &mut Context<Workbench>) {
        match name {
            "import" => self.import(window, cx),
            "sample" => self.load_sample(None, window, cx),
            "generate" => window.dispatch_action(Box::new(GenerateInterfaces), cx),
            "validate" => window.dispatch_action(Box::new(ValidateModel), cx),
            "export" => window.dispatch_action(Box::new(ExportArxml), cx),
            "export-preview" => self.show_page(Page::ExportPreview, window, cx),
            "generation-report" => self.show_report(window, cx),
            "save" => window.dispatch_action(Box::new(SaveProject), cx),
            "rules" => self.show_page(Page::MappingRules, window, cx),
            _ => {}
        }
    }

    // ------------------------------------------------------------------
    // Mapping rules
    // ------------------------------------------------------------------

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
                Page::MappingRules.description(),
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

    pub fn render_export(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let plan = self.plan();
        let blocked = plan.is_blocked();
        let plan_again = plan.clone();

        let left = v_flex()
            .w(px(260.))
            .flex_shrink_0()
            .h_full()
            .gap_3()
            .p_3()
            .border_r_1()
            .border_color(cx.theme().border)
            .child(
                v_flex()
                    .gap_1()
                    .child(style::caption("TARGET ECUS"))
                    .children(self.project.comm.ecus.iter().map(|ecu| {
                        let on = plan_touches(&plan, &self.project, ecu.id);
                        let ecu_id = ecu.id;
                        Checkbox::new(("preview-ecu", ecu_id as usize))
                            .label(ecu.name.clone())
                            .checked(on)
                            .on_click(cx.listener(move |this, on: &bool, window, cx| {
                                this.set_export_ecu(ecu_id, *on, window, cx);
                            }))
                            .into_any_element()
                    })),
            )
            .child(
                v_flex()
                    .gap_1()
                    .child(style::caption("OUTPUT"))
                    .child(
                        h_flex()
                            .w_full()
                            .text_xs()
                            .overflow_hidden()
                            .text_ellipsis()
                            .whitespace_nowrap()
                            .child(
                                self.export_path
                                    .as_ref()
                                    .map(|path| path.display().to_string())
                                    .unwrap_or_else(|| {
                                        "not chosen yet — pick a file when you export".into()
                                    }),
                            ),
                    )
                    .child(
                        Button::new("export-choose")
                            .label("Choose file…")
                            .icon(IconName::FilePlus)
                            .outline()
                            .small()
                            .tooltip("Pick where the export should be written")
                            .on_click(cx.listener(|this, _event, window, cx| {
                                this.choose_export_path(window, cx);
                            })),
                    ),
            );

        let sections = v_flex()
            .flex_1()
            .min_w_0()
            .h_full()
            .overflow_y_scrollbar()
            .child(collection(
                format!(
                    "To export · {} interfaces, {} data elements, {} data types",
                    plan.interfaces.len(),
                    plan.elements.len(),
                    plan.types.len()
                ),
                plan.interfaces
                    .iter()
                    .map(|item| {
                        (
                            item.key,
                            item.name.clone(),
                            item.detail.clone(),
                            Tone::Accent,
                        )
                    })
                    .chain(plan.elements.iter().map(|item| {
                        (
                            item.key,
                            item.name.clone(),
                            item.detail.clone(),
                            Tone::Success,
                        )
                    }))
                    .chain(plan.types.iter().map(|item| {
                        (
                            item.key,
                            item.name.clone(),
                            item.detail.clone(),
                            Tone::Neutral,
                        )
                    }))
                    .collect(),
                cx,
            ))
            .child(collection(
                format!("Excluded · {}", plan.excluded.len()),
                plan.excluded
                    .iter()
                    .map(|(key, name, reason, _action)| {
                        (*key, name.clone(), reason.clone(), Tone::Muted)
                    })
                    .collect(),
                cx,
            ))
            .child(collection(
                format!("Unresolved · {}", plan.blockers.len()),
                plan.blockers
                    .iter()
                    .map(|diagnostic| {
                        (
                            diagnostic.object.unwrap_or(Key::new(Kind::Rule, 0)),
                            diagnostic.code.clone(),
                            diagnostic.message.clone(),
                            if diagnostic.severity == Severity::Error {
                                Tone::Danger
                            } else {
                                Tone::Warning
                            },
                        )
                    })
                    .collect(),
                cx,
            ));

        v_flex()
            .size_full()
            .min_w_0()
            .child(style::page_header(
                "Export Preview",
                Page::ExportPreview.description(),
                vec![
                    if blocked {
                        style::pill("Blocked by errors", Tone::Danger)
                    } else {
                        style::pill("Ready", Tone::Success)
                    },
                    Button::new("export-refresh")
                        .label("Refresh")
                        .icon(IconName::RefreshCw)
                        .ghost()
                        .tooltip("Recompute the dependency closure from the current model")
                        .on_click(cx.listener(|this, _event, window, cx| {
                            this.project
                                .log(Phase::Export, "Recomputed the export plan.");
                            this.refresh_all(window, cx);
                        }))
                        .into_any_element(),
                    Button::new("export-write")
                        .label(if blocked {
                            "Export anyway…"
                        } else {
                            "Export ARXML"
                        })
                        .icon(IconName::Upload)
                        .with_variant(if blocked {
                            ButtonVariant::Danger
                        } else {
                            ButtonVariant::Primary
                        })
                        .disabled(self.project.model.elements.is_empty())
                        .tooltip(if blocked {
                            "Errors remain; exporting now writes an incomplete model"
                        } else {
                            "Write the selected objects and their dependencies"
                        })
                        .on_click(cx.listener(move |this, _event, window, cx| {
                            if blocked {
                                this.confirm_blocked_export(&plan_again, window, cx);
                            } else {
                                this.write_export(window, cx);
                            }
                        }))
                        .into_any_element(),
                ],
            ))
            .child(
                h_flex()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .items_stretch()
                    .child(left)
                    .child(sections),
            )
            .into_any_element()
    }

    /// An export with known errors must be an explicit decision, never silent.
    fn confirm_blocked_export(
        &mut self,
        plan: &ExportPlan,
        window: &mut Window,
        cx: &mut Context<Workbench>,
    ) {
        let errors = plan
            .blockers
            .iter()
            .filter(|diagnostic| diagnostic.severity == Severity::Error)
            .count();
        // The button calls back through the view handle: an action dispatched
        // from a dialog stays inside the dialog's node tree.
        let workbench = cx.entity();
        window.open_dialog(cx, move |dialog, _window, _cx| {
            let workbench = workbench.clone();
            dialog
                .title("Export with unresolved errors?")
                .child(
                    v_flex()
                        .gap_2()
                        .child(format!(
                            "{errors} blocking error(s) remain. The file would miss the objects those data elements depend on."
                        ))
                        .child(style::hint(
                            "Fixing them first is usually a data type or a renamed data element.",
                        )),
                )
                .footer(
                    gpui_kit::component::dialog::DialogFooter::new()
                        .child(gpui_kit::component::dialog::DialogClose::new().trigger(|button| {
                            button.label("Cancel")
                        }))
                        .child(
                            gpui_kit::component::dialog::DialogAction::new().child(
                                Button::new("do-export")
                                    .label("Export anyway")
                                    .danger()
                                    .on_click(move |_event, window, cx| {
                                        window.close_dialog(cx);
                                        workbench.clone().update(cx, |this, cx| {
                                            this.write_export(window, cx);
                                        });
                                    }),
                            ),
                        ),
                )
        });
    }

    fn choose_export_path(&mut self, window: &mut Window, cx: &mut Context<Workbench>) {
        let suggested = crate::export::default_name(&self.project.name);
        match rfd::FileDialog::new()
            .set_title("Choose the ARXML file to write")
            .add_filter("AUTOSAR ARXML", &["arxml"])
            .set_file_name(suggested)
            .save_file()
        {
            Some(path) => {
                self.export_path = Some(path.clone());
                self.status = format!("Export target set to {}", path.display()).into();
                self.project.log(
                    Phase::Export,
                    format!("Export target set to {}.", path.display()),
                );
                let _ = window;
                cx.notify();
            }
            None => {
                self.status = "Export target unchanged".into();
                cx.notify();
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Small pieces
// ---------------------------------------------------------------------------

/// What the ECU selection means in the operator's terms. An empty selection is not
/// "nothing" — it is every ECU in the matrix — so say which of the two is on screen.
pub(crate) fn export_scope(project: &Project) -> String {
    let total = project.comm.ecus.len();
    if project.export_ecus.is_empty() {
        return format!(
            "Exporting all {total} ECUs in the matrix. Untick one to narrow it; at least one must stay ticked."
        );
    }
    let names: Vec<String> = project
        .export_ecus
        .iter()
        .filter_map(|id| project.comm.ecu(*id))
        .map(|ecu| ecu.name.clone())
        .collect();
    format!(
        "Exporting {} of {total} ECUs: {}.",
        names.len(),
        names.join(", ")
    )
}

fn overview_card(
    title: &'static str,
    rows: Vec<(String, String)>,
    note: Option<(&'static str, Tone)>,
    _cx: &App,
) -> AnyElement {
    GroupBox::new()
        .id(title)
        .title(Label::new(title))
        .when_some(note, |card, (text, tone)| {
            card.child(style::pill(text, tone))
        })
        .child(
            DescriptionList::vertical()
                .columns(1)
                .label_width(px(120.))
                .children(
                    rows.into_iter()
                        .map(|(label, value)| DescriptionItem::new(label).value(value)),
                ),
        )
        .w(px(340.))
        .flex_shrink_0()
        .into_any_element()
}

/// One line per choice of a rule, showing what it would produce on the matrix
/// that is loaded. The current choice is marked; the numbers come from a trial
/// generation, so they match what `Generate Interfaces` then reports.
fn impact_rows(rows: &[(String, String, bool)]) -> AnyElement {
    if rows.is_empty() {
        return Label::new("Import a matrix to compare the choices.").into_any_element();
    }
    v_flex()
        .w_full()
        .gap_1()
        .children(rows.iter().map(|(name, result, current)| {
            h_flex()
                .w_full()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .min_w_0()
                        .overflow_hidden()
                        .text_ellipsis()
                        .whitespace_nowrap()
                        .child(style::caption(name.clone())),
                )
                .when(*current, |row| {
                    row.child(style::pill("current", Tone::Accent))
                })
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .overflow_hidden()
                        .text_ellipsis()
                        .whitespace_nowrap()
                        .child(style::hint(result.clone())),
                )
        }))
        .into_any_element()
}

fn field(label: &'static str, detail: &str, control: AnyElement) -> AnyElement {
    v_flex()
        .w_full()
        .flex_shrink_0()
        .gap_2()
        .child(Label::new(label).secondary(detail))
        .child(control)
        .into_any_element()
}

/// A rule input that stops generation, shown above the editors.
fn rule_problem_row(diagnostic: &model::Diagnostic) -> AnyElement {
    let action = diagnostic
        .suggested_action
        .as_deref()
        .map(|action| format!(" {action}"))
        .unwrap_or_default();
    h_flex()
        .w_full()
        .flex_shrink_0()
        .items_center()
        .gap_2()
        .px_3()
        .py_1()
        .child(style::pill("BLOCKS GENERATION", Tone::Danger))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(style::hint(format!("{}{action}", diagnostic.message))),
        )
        .into_any_element()
}

fn info(label: &'static str, text: &str, _cx: &App) -> AnyElement {
    GroupBox::new()
        .id(format!("info-{label}"))
        .title(Label::new(label))
        .child(Label::new(text.to_string()))
        .into_any_element()
}

fn collection(title: String, items: Vec<(Key, String, String, Tone)>, cx: &App) -> AnyElement {
    let rows: Vec<AnyElement> = if items.is_empty() {
        vec![Label::new("Nothing here.").into_any_element()]
    } else {
        items
            .into_iter()
            .take(400)
            .map(|(_key, name, detail, tone)| {
                h_flex()
                    .w_full()
                    .flex_shrink_0()
                    .items_center()
                    .gap_2()
                    .child(style::marker(tone, cx))
                    .child(
                        div()
                            .w(px(220.))
                            .flex_shrink_0()
                            .overflow_hidden()
                            .text_ellipsis()
                            .whitespace_nowrap()
                            .child(name),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .text_ellipsis()
                            .whitespace_nowrap()
                            .child(Label::new(detail)),
                    )
                    .into_any_element()
            })
            .collect()
    };

    GroupBox::new()
        .id(SharedString::from(title.clone()))
        .title(Label::new(title))
        .children(rows)
        .into_any_element()
}

/// True when the ECU sends or receives any signal that is in the plan.
fn plan_touches(plan: &ExportPlan, project: &Project, ecu: u32) -> bool {
    if project.export_ecus.is_empty() {
        return true;
    }
    project.export_ecus.contains(&ecu)
        || plan
            .elements
            .iter()
            .any(|item| element_reaches(item.key, project, ecu))
}

fn element_reaches(key: Key, project: &Project, ecu: u32) -> bool {
    let Some(element) = project.model.element(key.id) else {
        return false;
    };
    let Some(signal) = element.source_signal.and_then(|id| project.comm.signal(id)) else {
        return false;
    };
    project
        .comm
        .pdu(signal.pdu)
        .is_some_and(|pdu| pdu.sender == ecu || pdu.receivers.contains(&ecu))
}
