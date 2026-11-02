//! Tests for selecting individual new supplier objects.

use crate::arxml::{Import, parse_all};
use crate::model::Project;
use crate::supplier_add::apply_additions;

fn matrix(ecus: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
<AUTOSAR xmlns="http://autosar.org/schema/r4.0">
  <AR-PACKAGES>
    <AR-PACKAGE><SHORT-NAME>ECUs</SHORT-NAME><ELEMENTS>{ecus}</ELEMENTS></AR-PACKAGE>
    <AR-PACKAGE><SHORT-NAME>Signals</SHORT-NAME><ELEMENTS>
      <I-SIGNAL><SHORT-NAME>S</SHORT-NAME><LENGTH>8</LENGTH></I-SIGNAL>
      <I-SIGNAL-I-PDU><SHORT-NAME>P</SHORT-NAME><LENGTH>8</LENGTH>
        <I-SIGNAL-TO-PDU-MAPPINGS><I-SIGNAL-TO-I-PDU-MAPPING>
          <SHORT-NAME>M</SHORT-NAME>
          <I-SIGNAL-REF DEST="I-SIGNAL">/Signals/S</I-SIGNAL-REF>
          <START-POSITION>0</START-POSITION>
        </I-SIGNAL-TO-I-PDU-MAPPING></I-SIGNAL-TO-PDU-MAPPINGS>
      </I-SIGNAL-I-PDU>
    </ELEMENTS></AR-PACKAGE>
  </AR-PACKAGES>
</AUTOSAR>"#
    )
}

fn ecu(name: &str) -> String {
    format!("<ECU-INSTANCE><SHORT-NAME>{name}</SHORT-NAME></ECU-INSTANCE>")
}

fn read(text: &str) -> Import {
    parse_all(&[("supplier.arxml".to_string(), text.to_string())]).expect("parse")
}

#[test]
fn only_selected_new_objects_are_kept() {
    let current = read(&matrix(&ecu("E1")));
    let incoming = read(&matrix(&format!("{}{}{}", ecu("E1"), ecu("E2"), ecu("E3"))));
    let mut project = Project {
        name: "Merge".into(),
        comm: current.comm,
        ..Default::default()
    };
    let added = vec![
        ("ECU".to_string(), "E2".to_string()),
        ("ECU".to_string(), "E3".to_string()),
    ];
    let selected = vec![("ECU".to_string(), "E2".to_string())];
    assert_eq!(
        apply_additions(&mut project, &incoming, &added, &selected),
        Ok(1)
    );
    assert!(
        project.comm.ecus.iter().any(|item| item.name == "E2"),
        "the selected ECU is added"
    );
    assert!(
        project.comm.ecus.iter().all(|item| item.name != "E3"),
        "the unselected ECU is removed again"
    );
}

#[test]
fn a_selection_outside_the_added_set_is_refused() {
    let current = read(&matrix(&ecu("E1")));
    let incoming = read(&matrix(&ecu("E1")));
    let mut project = Project {
        comm: current.comm,
        ..Default::default()
    };
    assert!(
        apply_additions(
            &mut project,
            &incoming,
            &[],
            &[("ECU".to_string(), "E9".to_string())],
        )
        .is_err()
    );
}
