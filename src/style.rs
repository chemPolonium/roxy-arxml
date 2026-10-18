//! Shared pieces, each built from GPUI Component's own widgets so the look is
//! whatever the component library and theme define. Nothing here paints a
//! colour, a border or a font size of its own.

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::empty::{
    Empty, EmptyDescription, EmptyHeader, EmptyMedia, EmptyMediaVariant, EmptyTitle,
};
use gpui_kit::component::label::Label;
use gpui_kit::component::separator::Separator;
use gpui_kit::component::tag::Tag;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _};
use gpui_kit::{
    AnyElement, App, ClickEvent, ElementId, IntoElement, ParentElement, SharedString, Styled as _,
    Window, div,
};

use crate::model::{Issue, Severity};

/// What a state means, not how it looks: every variant maps onto a built-in
/// `Tag` variant.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Neutral,
    Accent,
    Success,
    Warning,
    Danger,
    Muted,
}

impl Tone {
    pub fn of_issue(issue: Issue) -> Self {
        match issue {
            Issue::Ok => Self::Success,
            Issue::Warning => Self::Warning,
            Issue::Error => Self::Danger,
        }
    }

    pub fn of_severity(severity: Severity) -> Self {
        match severity {
            Severity::Error => Self::Danger,
            Severity::Warning => Self::Warning,
            Severity::Info => Self::Muted,
        }
    }

    /// The theme colour behind a state; every widget that needs a bare colour
    /// mark takes it from here instead of a hard-coded value.
    pub fn color(self, cx: &App) -> gpui_kit::Hsla {
        let theme = cx.theme();
        match self {
            Self::Success => theme.success,
            Self::Warning => theme.warning,
            Self::Danger => theme.danger,
            Self::Accent => theme.accent,
            Self::Neutral | Self::Muted => theme.muted_foreground,
        }
    }

    fn tag(self) -> Tag {
        match self {
            Self::Success => Tag::success(),
            Self::Warning => Tag::warning(),
            Self::Danger => Tag::danger(),
            Self::Accent => Tag::info(),
            Self::Neutral | Self::Muted => Tag::secondary(),
        }
    }

    pub fn icon(self) -> IconName {
        match self {
            Self::Success => IconName::CircleCheck,
            Self::Warning => IconName::TriangleAlert,
            Self::Danger => IconName::CircleX,
            Self::Muted => IconName::Info,
            Self::Neutral | Self::Accent => IconName::CircleDot,
        }
    }
}

/// A state word, drawn by `Tag` outlined so it never fills a whole row.
pub fn pill(text: impl Into<SharedString>, tone: Tone) -> AnyElement {
    tone.tag().outline().child(text.into()).into_any_element()
}

/// A state marker with no text, for tree nodes and narrow columns.
pub fn marker(tone: Tone, cx: &App) -> AnyElement {
    Icon::new(tone.icon())
        .size_3()
        .text_color(tone.color(cx))
        .into_any_element()
}

/// Pane caption, e.g. `PROJECT` / `PROPERTIES`.
pub fn caption(text: impl Into<SharedString>) -> AnyElement {
    Label::new(text).into_any_element()
}

/// A one-line explanation in the library's secondary text style.
pub fn hint(text: impl Into<SharedString>) -> AnyElement {
    Label::new(text).into_any_element()
}

/// A clickable reference to another object.
///
/// Deliberately without text decoration: an ARXML identifier carries its own `_`
/// on the baseline, and an underline under it reads as one doubled line. The
/// object's own kind glyph - the same one the Project Explorer and the page tabs
/// use - says what it is, the library's ghost button gives the hover feedback the
/// theme's link colour cannot (this theme's `link` is a grey, not a blue), and
/// the tooltip names where the click goes. The box stops at the end of the name,
/// so the rest of the cell stays the row's.
pub fn reference(
    id: impl Into<ElementId>,
    icon: IconName,
    text: impl Into<SharedString>,
    where_to: impl Into<SharedString>,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    let text: SharedString = text.into();
    let tip = format!("Open {text} in {}", where_to.into());
    Button::new(id)
        .ghost()
        .xsmall()
        .icon(icon)
        .label(text)
        .tooltip(tip)
        .on_click(on_click)
        .into_any_element()
}

/// The one command a report row can carry out by itself. A clickable cell is a
/// clickable cell, so this is the same ghost button the object references use.
pub fn apply_fix(
    id: impl Into<ElementId>,
    fix: crate::model::Fix,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    Button::new(id)
        .ghost()
        .xsmall()
        .icon(match fix {
            crate::model::Fix::ConfirmType(_) => IconName::CircleCheck,
            crate::model::Fix::ResetElement(_) => IconName::RefreshCw,
        })
        .label(fix.label())
        .tooltip(fix.tooltip())
        .on_click(on_click)
        .into_any_element()
}

/// The chip saying the loaded model is sample data rather than a parsed file.
pub fn mock_chip() -> AnyElement {
    Tag::warning()
        .outline()
        .child(Icon::new(IconName::FlaskConical).size_3())
        .child("MOCK MODEL")
        .into_any_element()
}

/// One line of a log pane.
pub fn log_line(text: impl Into<SharedString>) -> AnyElement {
    Label::new(text).into_any_element()
}

pub fn divider() -> AnyElement {
    Separator::vertical().into_any_element()
}

/// Page heading: the page name, its purpose, and the actions belonging to it.
pub fn page_header(
    title: impl Into<SharedString>,
    description: impl Into<SharedString>,
    actions: Vec<AnyElement>,
) -> AnyElement {
    div()
        .w_full()
        .flex_shrink_0()
        .child(
            div()
                .flex()
                .w_full()
                .items_center()
                .justify_between()
                .gap_2()
                .px_3()
                .py_1()
                .child(
                    div()
                        .min_w_0()
                        .child(Label::new(title).secondary(description)),
                )
                .child(
                    div()
                        .flex()
                        .flex_shrink_0()
                        .items_center()
                        .gap_2()
                        .children(actions),
                ),
        )
        .child(Separator::horizontal())
        .into_any_element()
}

/// The empty state, built from `Empty`.
pub fn empty_state(
    title: impl Into<SharedString>,
    description: impl Into<SharedString>,
    action: Option<AnyElement>,
) -> AnyElement {
    let empty = Empty::new().header(
        EmptyHeader::new()
            .media(
                EmptyMedia::new()
                    .with_variant(EmptyMediaVariant::Icon)
                    .child(Icon::new(IconName::FileSearch).size_4()),
            )
            .title(EmptyTitle::new().child(title.into()))
            .description(EmptyDescription::new().child(description.into())),
    );
    match action {
        Some(action) => empty.child(action).into_any_element(),
        None => empty.into_any_element(),
    }
}
