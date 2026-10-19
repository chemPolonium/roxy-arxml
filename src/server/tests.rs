//! API-level tests: the frontend contract must be exercised without a browser.

use axum::Router;
use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tower::ServiceExt;

use super::{AppState, router};

async fn call(app: &Router, method: Method, uri: &str, body: Value) -> (StatusCode, Value) {
    let request = Request::builder()
        .method(method)
        .uri(uri)
        .header("content-type", "application/json")
        .body(Body::from(if body.is_null() {
            String::new()
        } else {
            body.to_string()
        }))
        .expect("request");
    let response = app.clone().oneshot(request).await.expect("response");
    let status = response.status();
    let bytes = response
        .into_body()
        .collect()
        .await
        .expect("body")
        .to_bytes();
    let value = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes).unwrap_or(Value::Null)
    };
    (status, value)
}

fn app() -> Router {
    router(AppState::new())
}

#[test]
fn a_wildcard_listener_opens_the_loopback_workbench() {
    assert_eq!(
        super::browser_url("0.0.0.0:3000".parse().expect("address")),
        "http://127.0.0.1:3000/"
    );
    assert_eq!(
        super::browser_url("127.0.0.1:3010".parse().expect("address")),
        "http://127.0.0.1:3010/"
    );
}

#[tokio::test]
async fn the_sample_can_be_loaded_and_generated_from_the_api() {
    let app = app();
    let (status, sample) = call(&app, Method::POST, "/api/sample", Value::Null).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(sample["counts"]["signals"], 44);
    assert_eq!(sample["mock"], true);

    let (status, generated) = call(&app, Method::POST, "/api/generate", Value::Null).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(generated["counts"]["interfaces"], 10);
    assert_eq!(generated["counts"]["elements"], 44);
    assert!(
        generated["generation"]["lines"]
            .as_array()
            .expect("report lines")
            .iter()
            .all(|line| line["kind"] != "Conflict" && line["kind"] != "Blocked"),
        "the sample must generate without errors"
    );
}

#[tokio::test]
async fn the_export_endpoint_returns_a_checked_document() {
    let app = app();
    call(&app, Method::POST, "/api/sample", Value::Null).await;
    call(&app, Method::POST, "/api/generate", Value::Null).await;
    let (status, body) = call(&app, Method::POST, "/api/export", Value::Null).await;
    assert_eq!(status, StatusCode::OK);
    let content = body["content"].as_str().expect("ARXML body");
    assert!(content.contains("<SENDER-RECEIVER-INTERFACE>"));
    assert!(content.contains("<SHORT-NAME>EngineStatus</SHORT-NAME>"));
    assert_eq!(
        crate::export::check_references(content),
        Vec::<String>::new()
    );
}

#[tokio::test]
async fn undo_and_redo_move_the_whole_project_snapshot() {
    let app = app();
    call(&app, Method::POST, "/api/sample", Value::Null).await;
    let (status, created) = call(
        &app,
        Method::POST,
        "/api/matrix/create",
        json!({"kind": "Ecu", "edit": {"name": "UndoEcu"}}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(created["project"]["can_undo"], true);

    let (status, undone) = call(&app, Method::POST, "/api/undo", Value::Null).await;
    assert_eq!(status, StatusCode::OK);
    assert!(
        undone["comm"]["ecus"]
            .as_array()
            .expect("ECUs")
            .iter()
            .all(|ecu| ecu["name"] != "UndoEcu")
    );
    assert_eq!(undone["can_redo"], true);

    let (status, redone) = call(&app, Method::POST, "/api/redo", Value::Null).await;
    assert_eq!(status, StatusCode::OK);
    assert!(
        redone["comm"]["ecus"]
            .as_array()
            .expect("ECUs")
            .iter()
            .any(|ecu| ecu["name"] == "UndoEcu")
    );

    let (_, undone) = call(&app, Method::POST, "/api/undo", Value::Null).await;
    assert_eq!(undone["can_redo"], true);
    let (_, after_edit) = call(
        &app,
        Method::POST,
        "/api/matrix/create",
        json!({"kind": "Ecu", "edit": {"name": "FreshEcu"}}),
    )
    .await;
    assert_eq!(
        after_edit["project"]["can_redo"], false,
        "a new edit must drop the redo branch"
    );
}

#[tokio::test]
async fn units_and_compu_methods_are_first_class_catalog_entries() {
    let app = app();
    let (_, sample) = call(&app, Method::POST, "/api/sample", Value::Null).await;
    assert!(
        !sample["comm"]["units"].as_array().expect("units").is_empty(),
        "the sample's signal encodings must be catalogued"
    );
    assert!(
        !sample["comm"]["compu_methods"]
            .as_array()
            .expect("methods")
            .is_empty(),
        "the sample must expose computation methods"
    );

    let (status, saved) = call(
        &app,
        Method::POST,
        "/api/units",
        json!({
            "short_name": "RpmUnit",
            "long_name": "Revolutions per minute",
            "display_name": "rpm2",
            "factor_si_to_unit": 60,
            "offset_si_to_unit": 0
        }),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let unit = saved["comm"]["units"]
        .as_array()
        .expect("units")
        .iter()
        .find(|unit| unit["short_name"] == "RpmUnit")
        .expect("the new unit");
    let unit_id = unit["id"].as_u64().expect("unit id");

    let (status, saved) = call(
        &app,
        Method::POST,
        "/api/compu-methods",
        json!({
            "name": "RpmTimesTwo",
            "category": "Linear",
            "unit": unit_id,
            "factor": 2,
            "offset": 1,
            "values": []
        }),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(saved["comm"]["compu_methods"]
        .as_array()
        .expect("methods")
        .iter()
        .any(|method| method["name"] == "RpmTimesTwo" && method["unit"] == unit_id));
}

#[tokio::test]
async fn a_frame_can_be_remapped_and_its_sender_receivers_edited() {
    let app = app();
    let (_, sample) = call(&app, Method::POST, "/api/sample", Value::Null).await;
    let frame = &sample["comm"]["frames"][0];
    let pdu = sample["comm"]["pdus"][0]["id"].clone();
    let sender = sample["comm"]["ecus"][0]["id"].clone();
    let receiver = sample["comm"]["ecus"][1]["id"].clone();
    let (status, updated) = call(
        &app,
        Method::POST,
        "/api/matrix/update",
        json!({
            "kind": "Frame",
            "id": frame["id"],
            "edit": {
                "can_id": 0x123456,
                "extended": true,
                "frame_pdu": pdu,
                "sender": sender,
                "receivers": [receiver]
            }
        }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{updated}");
    let updated_frame = &updated["comm"]["frames"][0];
    assert_eq!(updated_frame["can_id"], 0x123456);
    assert_eq!(updated_frame["extended"], true);
    assert_eq!(updated_frame["pdu"], pdu);
    let updated_pdu = &updated["comm"]["pdus"][0];
    assert_eq!(updated_pdu["sender"], sender);
    assert_eq!(updated_pdu["receivers"], json!([receiver]));

    let (status, unmapped) = call(
        &app,
        Method::POST,
        "/api/matrix/update",
        json!({"kind": "Frame", "id": frame["id"], "edit": {"frame_pdu": null, "extended": false, "can_id": 0x100}}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(unmapped["comm"]["frames"][0]["pdu"], u32::MAX);
    assert_eq!(unmapped["comm"]["pdus"][0]["frame"], Value::Null);
}

#[tokio::test]
async fn an_enum_value_table_becomes_a_generated_texttable_type() {
    let app = app();
    let (_, sample) = call(&app, Method::POST, "/api/sample", Value::Null).await;
    let pdu = sample["comm"]["pdus"][0]["id"].clone();
    let (status, created) = call(
        &app,
        Method::POST,
        "/api/matrix/create",
        json!({
            "kind": "Signal",
            "edit": {
                "name": "EnumSignal",
                "pdu": pdu,
                "start_bit": 0,
                "length": 8,
                "factor": 1,
                "offset": 0,
                "min": 0,
                "max": 1,
                "values": [[0, "Off"], [1, "On"]]
            }
        }),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let signal = created["project"]["comm"]["signals"]
        .as_array()
        .expect("signals")
        .iter()
        .find(|signal| signal["name"] == "EnumSignal")
        .expect("the enum signal");
    assert_eq!(signal["values"], json!([[0, "Off"], [1, "On"]]));

    let (status, generated) = call(&app, Method::POST, "/api/generate", Value::Null).await;
    assert_eq!(status, StatusCode::OK);
    let element = generated["model"]["elements"]
        .as_array()
        .expect("elements")
        .iter()
        .find(|element| element["name"] == "EnumSignal")
        .expect("the generated element");
    let type_id = element["data_type"].as_u64().expect("type id");
    let data_type = generated["model"]["types"]
        .as_array()
        .expect("types")
        .iter()
        .find(|data_type| data_type["id"] == type_id)
        .expect("the generated type");
    assert_eq!(data_type["values"], json!([[0, "Off"], [1, "On"]]));

    let (status, _) = call(
        &app,
        Method::POST,
        "/api/matrix/update",
        json!({
            "kind": "Signal",
            "id": signal["id"],
            "edit": {"values": [[0, "Off"], [0, "On"]]}
        }),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::BAD_REQUEST,
        "a duplicate enum value must be refused"
    );
}

#[tokio::test]
async fn sender_selections_follow_the_frame_pdu_group_hierarchy() {
    let app = app();
    let (_, sample) = call(&app, Method::POST, "/api/sample", Value::Null).await;
    let frame = sample["comm"]["frames"]
        .as_array()
        .expect("frames")
        .iter()
        .find(|frame| frame["name"] == "WheelSpeed")
        .expect("WheelSpeed frame")
        .clone();
    let pdu = sample["comm"]["pdus"]
        .as_array()
        .expect("pdus")
        .iter()
        .find(|pdu| pdu["name"] == "WheelSpeed")
        .expect("WheelSpeed PDU")
        .clone();
    let group = sample["comm"]["groups"]
        .as_array()
        .expect("groups")
        .iter()
        .find(|group| group["name"] == "WheelSpeeds")
        .expect("WheelSpeeds group")
        .clone();
    let grouped_signal = sample["comm"]["signals"]
        .as_array()
        .expect("signals")
        .iter()
        .find(|signal| signal["name"] == "WheelSpeedFrontLeft")
        .expect("grouped signal")
        .clone();
    let free_signal = sample["comm"]["signals"]
        .as_array()
        .expect("signals")
        .iter()
        .find(|signal| signal["name"] == "EngineTemperature")
        .expect("free signal")
        .clone();

    let outside = call(
        &app,
        Method::POST,
        "/api/matrix/update",
        json!({"kind": "Pdu", "id": pdu["id"], "edit": {"senders": [0]}}),
    )
    .await;
    assert_eq!(
        outside.0,
        StatusCode::BAD_REQUEST,
        "a PDU sender outside the frame must be refused"
    );

    let pdu_ok = call(
        &app,
        Method::POST,
        "/api/matrix/update",
        json!({"kind": "Pdu", "id": pdu["id"], "edit": {"senders": [1, 4]}}),
    )
    .await;
    assert_eq!(pdu_ok.0, StatusCode::OK);
    assert_eq!(pdu_ok.1["comm"]["pdus"][6]["senders"], json!([1, 4]));

    let group_ok = call(
        &app,
        Method::POST,
        "/api/matrix/update",
        json!({"kind": "SignalGroup", "id": group["id"], "edit": {"senders": [1, 4]}}),
    )
    .await;
    assert_eq!(group_ok.0, StatusCode::OK);

    let grouped = call(
        &app,
        Method::POST,
        "/api/matrix/update",
        json!({"kind": "Signal", "id": grouped_signal["id"], "edit": {"senders": [1]}}),
    )
    .await;
    assert_eq!(
        grouped.0,
        StatusCode::BAD_REQUEST,
        "a grouped signal inherits its sender instead of overriding it"
    );

    let free = call(
        &app,
        Method::POST,
        "/api/matrix/update",
        json!({"kind": "Signal", "id": free_signal["id"], "edit": {"senders": [0]}}),
    )
    .await;
    assert_eq!(free.0, StatusCode::OK);

    let frame_bad = call(
        &app,
        Method::POST,
        "/api/matrix/update",
        json!({"kind": "Frame", "id": frame["id"], "edit": {"senders": [1]}}),
    )
    .await;
    assert_eq!(
        frame_bad.0,
        StatusCode::BAD_REQUEST,
        "a frame cannot drop a sender still used by its PDU"
    );
}

#[tokio::test]
async fn a_can_fd_network_is_a_can_network_with_a_data_rate() {
    let app = app();
    call(&app, Method::POST, "/api/sample", Value::Null).await;
    let (status, created) = call(
        &app,
        Method::POST,
        "/api/matrix/create",
        json!({
            "kind": "Network",
            "edit": {
                "name": "CanFdTest",
                "medium": "CAN",
                "cluster": "CAN, 500000 bit/s",
                "can_fd": true,
                "data_rate": 2000000
            }
        }),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let network = created["project"]["comm"]["networks"]
        .as_array()
        .expect("networks")
        .iter()
        .find(|network| network["name"] == "CanFdTest")
        .expect("the CAN FD network");
    assert_eq!(network["medium"], "CAN");
    assert_eq!(network["can_fd"], true);
    assert_eq!(network["data_rate"], 2_000_000);
}

#[tokio::test]
async fn an_ethernet_network_and_frame_can_be_created_through_the_api() {
    let app = app();
    call(&app, Method::POST, "/api/sample", Value::Null).await;
    let (status, created) = call(
        &app,
        Method::POST,
        "/api/matrix/create",
        json!({
            "kind": "Network",
            "edit": {
                "name": "EthTest",
                "medium": "Ethernet",
                "cluster": "Ethernet, 100000000 bit/s"
            }
        }),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let network_id = created["id"].as_u64().expect("network id");

    let (status, created) = call(
        &app,
        Method::POST,
        "/api/matrix/create",
        json!({
            "kind": "Frame",
            "edit": {
                "name": "CameraTest",
                "network": network_id,
                "length": 64,
                "cycle_ms": 10
            }
        }),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let frame = created["project"]["comm"]["frames"]
        .as_array()
        .expect("frames")
        .iter()
        .find(|frame| frame["name"] == "CameraTest")
        .expect("the Ethernet frame");
    assert_eq!(frame["length"], 64);
    assert_eq!(frame["can_id"], 0);
    assert_eq!(frame["ethernet"]["frame_type"], "IEEE802.3");
}

#[tokio::test]
async fn matrix_objects_can_be_created_and_updated_through_the_api() {
    let app = app();
    let (_, sample) = call(&app, Method::POST, "/api/sample", Value::Null).await;
    let pdu = sample["comm"]["pdus"][0]["id"].clone();

    let (status, created) = call(
        &app,
        Method::POST,
        "/api/matrix/create",
        json!({"kind": "Ecu", "edit": {"name": "AuxEcu"}}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let ecu_id = created["id"].as_u64().expect("the new ECU id");
    assert!(
        created["project"]["comm"]["ecus"]
            .as_array()
            .expect("ECUs")
            .iter()
            .any(|ecu| ecu["id"] == ecu_id && ecu["name"] == "AuxEcu")
    );

    let (status, created) = call(
        &app,
        Method::POST,
        "/api/matrix/create",
        json!({
            "kind": "Signal",
            "edit": {
                "name": "AuxSignal",
                "pdu": pdu,
                "start_bit": 0,
                "length": 8,
                "factor": 1,
                "offset": 0,
                "min": 0,
                "max": 255,
                "unit": "km/h"
            }
        }),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let signal_id = created["id"].as_u64().expect("the new signal id");

    let (status, updated) = call(
        &app,
        Method::POST,
        "/api/matrix/update",
        json!({
            "kind": "Signal",
            "id": signal_id,
            "edit": {"name": "AuxSignal2", "start_bit": 8, "length": 16}
        }),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let signal = updated["comm"]["signals"]
        .as_array()
        .expect("signals")
        .iter()
        .find(|signal| signal["id"] == signal_id)
        .expect("the edited signal");
    assert_eq!(signal["name"], "AuxSignal2");
    assert_eq!(signal["start_bit"], 8);
    assert_eq!(signal["length"], 16);
    assert_eq!(signal["unit"], "km/h");

    let (status, updated) = call(
        &app,
        Method::POST,
        "/api/matrix/update",
        json!({"kind": "Signal", "id": signal_id, "edit": {"unit": null}}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let signal = updated["comm"]["signals"]
        .as_array()
        .expect("signals")
        .iter()
        .find(|signal| signal["id"] == signal_id)
        .expect("the edited signal");
    assert!(
        signal["unit"].is_null(),
        "an explicit null must clear the unit"
    );
}

#[tokio::test]
async fn an_unknown_api_route_is_a_404_not_the_index_page() {
    let (status, _) = call(&app(), Method::GET, "/api/nope", Value::Null).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn the_inspector_returns_clickable_used_by_references() {
    let app = app();
    call(&app, Method::POST, "/api/sample", Value::Null).await;
    let (_, generated) = call(&app, Method::POST, "/api/generate", Value::Null).await;
    let type_id = generated["model"]["types"][0]["id"]
        .as_u64()
        .expect("a type id");
    let (status, body) = call(
        &app,
        Method::POST,
        "/api/inspect",
        json!({"kind": "DataType", "id": type_id}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let rows = body["groups"]
        .as_array()
        .expect("groups")
        .iter()
        .flat_map(|group| group["rows"].as_array().into_iter().flatten())
        .collect::<Vec<_>>();
    let used_by = rows
        .iter()
        .find(|row| row["label"] == "Used by")
        .expect("Used by row");
    assert!(
        used_by["value"]["Refs"].is_array(),
        "Used by must be a list of references: {used_by}"
    );
}

#[tokio::test]
async fn rules_are_updated_and_priced_on_the_current_matrix() {
    let app = app();
    call(&app, Method::POST, "/api/sample", Value::Null).await;
    let (status, body) = call(
        &app,
        Method::POST,
        "/api/rules",
        json!({
            "rules": {
                "grouping": "PerFrame",
                "naming": "KeepSignalName",
                "type_mapping": "Conservative",
                "package": "/ApplicationDataTypes",
                "interface_prefix": "",
                "skip_duplicate_signals": true,
                "excluded_pdus": []
            }
        }),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["rules"]["interface_prefix"], "");

    let (status, options) = call(&app, Method::GET, "/api/rules/options", Value::Null).await;
    assert_eq!(status, StatusCode::OK);
    assert!(
        !options["sections"].as_array().expect("sections").is_empty(),
        "the sample must price the rule choices"
    );
}
