//! The Overview page: what the project holds and what to do next.

use super::*;

impl Workbench {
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
}
