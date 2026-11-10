//! FlexRay scheduling: the cross-frame checks the frame editor cannot make.

use super::*;

fn flexray_project(mini_slots: u16) -> Project {
    let mut project = crate::mock::sample(None);
    let id = NetworkId(project.comm.networks.len() as u32);
    project.comm.networks.push(Network {
        id,
        name: "FlexBus".into(),
        cluster: "FlexRay, 10000000 bit/s".into(),
        medium: "FlexRay".into(),
        can_fd: false,
        data_rate: None,
        vlans: vec![],
        physical_layer: None,
        flexray: Some(FlexRayCluster {
            mini_slot_count: mini_slots,
            ..Default::default()
        }),
    });
    project
}

fn add_frame(
    project: &mut Project,
    name: &str,
    slot: u16,
    base: u8,
    repetition: u8,
    channel: FlexRayChannels,
    message_id: Option<u16>,
) -> FrameId {
    let network = project.comm.networks.last().expect("a network").id;
    let id = FrameId(project.comm.frames.len() as u32);
    project.comm.frames.push(Frame {
        id,
        name: name.into(),
        can_id: 0,
        network,
        length: 64,
        cycle_ms: None,
        extended: false,
        can_fd: false,
        ethernet: None,
        flexray: Some(FlexRayFrame {
            slot_id: slot,
            base_cycle: base,
            cycle_repetition: repetition,
            channel,
            payload_preamble: false,
            message_id,
        }),
        vlan_id: None,
    });
    id
}

fn codes(project: &Project) -> Vec<&'static str> {
    flexray_schedule_issues(project)
        .into_iter()
        .map(|issue| issue.code)
        .collect()
}

fn flexray_network(project: &Project) -> NetworkId {
    project.comm.networks.last().expect("a network").id
}

/// Two frames in one slot that are both active in cycle 0 cannot share the
/// channel; the Problems row is an Error and both writers refuse to run.
#[test]
fn an_overlapping_static_slot_is_reported_and_blocks_both_writers() {
    let mut project = flexray_project(100);
    add_frame(&mut project, "FrameA", 10, 0, 2, FlexRayChannels::Ab, None);
    let conflicting = add_frame(&mut project, "FrameB", 10, 0, 2, FlexRayChannels::A, None);
    assert_eq!(codes(&project), ["RXA-2106"]);

    validate(&mut project);
    let row = project
        .diagnostics
        .iter()
        .find(|diagnostic| diagnostic.code == "RXA-2106")
        .expect("the conflict reaches Problems");
    assert_eq!(row.severity, Severity::Error);
    assert_eq!(row.phase, Phase::Validation);
    assert_eq!(row.object, Some(Key::new(Kind::Frame, conflicting.get())));
    assert!(
        row.message.contains("slot 10") && row.message.contains("FrameA"),
        "{}",
        row.message
    );

    let (content, report) = crate::matrix_write::arxml(&project);
    assert!(
        content.is_empty(),
        "a conflicted matrix must not be written"
    );
    assert!(
        report
            .lines
            .iter()
            .any(|line| line.kind == ReportKind::Blocked && line.code == "RXA-2106"),
        "{:?}",
        report.lines
    );

    let network = flexray_network(&project);
    let (content, report) = crate::fibex_export::fibex(&project, Some(network));
    assert!(content.is_empty(), "a conflicted FIBEX must not be written");
    assert!(
        report
            .lines
            .iter()
            .any(|line| line.kind == ReportKind::Blocked && line.code == "RXA-2106"),
        "{:?}",
        report.lines
    );
}

/// Cycle multiplexing is how two frames share one static slot: base 0 and
/// base 1 with repetition 2 never meet in the same cycle.
#[test]
fn a_multiplexed_slot_with_disjoint_cycles_is_not_a_conflict() {
    let mut project = flexray_project(100);
    add_frame(&mut project, "Even", 10, 0, 2, FlexRayChannels::Ab, None);
    add_frame(&mut project, "Odd", 10, 1, 2, FlexRayChannels::Ab, None);
    assert!(codes(&project).is_empty(), "{:?}", codes(&project));
}

/// A and B are separate physical channels; only a frame triggered on A+B
/// reaches both of them.
#[test]
fn one_slot_may_hold_one_frame_per_channel() {
    let mut project = flexray_project(100);
    add_frame(&mut project, "OnA", 10, 0, 1, FlexRayChannels::A, None);
    add_frame(&mut project, "OnB", 10, 0, 1, FlexRayChannels::B, None);
    assert!(codes(&project).is_empty(), "{:?}", codes(&project));

    add_frame(&mut project, "OnBoth", 10, 0, 1, FlexRayChannels::Ab, None);
    assert_eq!(codes(&project), ["RXA-2106", "RXA-2106"]);
}

#[test]
fn a_slot_outside_the_cluster_is_reported() {
    let mut project = flexray_project(100);
    add_frame(&mut project, "StaticOk", 32, 0, 1, FlexRayChannels::A, None);
    add_frame(
        &mut project,
        "DynamicOk",
        132,
        0,
        1,
        FlexRayChannels::A,
        None,
    );
    assert!(codes(&project).is_empty(), "{:?}", codes(&project));

    add_frame(&mut project, "TooFar", 133, 0, 1, FlexRayChannels::A, None);
    assert_eq!(codes(&project), ["RXA-2107"]);

    let mut project = flexray_project(0);
    add_frame(
        &mut project,
        "NoDynamic",
        33,
        0,
        1,
        FlexRayChannels::A,
        None,
    );
    assert_eq!(codes(&project), ["RXA-2107"]);
}

/// Message ID is the dynamic-segment filter, so a frame that sets it cannot
/// sit in the static segment.
#[test]
fn a_dynamic_frame_in_a_static_slot_is_reported() {
    let mut project = flexray_project(100);
    add_frame(
        &mut project,
        "DynamicOk",
        100,
        0,
        1,
        FlexRayChannels::A,
        Some(7),
    );
    assert!(codes(&project).is_empty(), "{:?}", codes(&project));

    add_frame(
        &mut project,
        "DynamicInStatic",
        10,
        0,
        1,
        FlexRayChannels::A,
        Some(7),
    );
    assert_eq!(codes(&project), ["RXA-2108"]);
}

/// The base cycle has to start inside the repetition window, and the
/// repetition has to be one of the FlexRay power-of-two values.
#[test]
fn a_cycle_window_must_sit_inside_its_repetition() {
    let mut project = flexray_project(100);
    add_frame(&mut project, "Ok", 10, 3, 8, FlexRayChannels::A, None);
    assert!(codes(&project).is_empty(), "{:?}", codes(&project));

    add_frame(
        &mut project,
        "BaseTooHigh",
        11,
        4,
        4,
        FlexRayChannels::A,
        None,
    );
    assert_eq!(codes(&project), ["RXA-2109"]);

    add_frame(
        &mut project,
        "BadRepetition",
        12,
        0,
        3,
        FlexRayChannels::A,
        None,
    );
    assert_eq!(codes(&project), ["RXA-2109", "RXA-2109"]);
}
