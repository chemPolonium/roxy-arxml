//! API-level tests: the frontend contract must be exercised without a browser.

use axum::Router;
use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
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
        serde_json::from_slice(&bytes)
            .unwrap_or_else(|_| Value::String(String::from_utf8_lossy(&bytes).into_owned()))
    };
    (status, value)
}

fn app() -> Router {
    router(AppState::new())
}

async fn inspect_rows(app: &Router, kind: &str, id: u64) -> Vec<Value> {
    let (status, body) = call(
        app,
        Method::POST,
        "/api/inspect",
        json!({"kind": kind, "id": id}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    body["groups"]
        .as_array()
        .expect("groups")
        .iter()
        .flat_map(|group| group["rows"].as_array().into_iter().flatten())
        .cloned()
        .collect()
}

fn inspect_row<'a>(rows: &'a [Value], label: &str) -> &'a Value {
    rows.iter()
        .find(|row| row["label"] == label)
        .unwrap_or_else(|| panic!("{label} row"))
}

#[test]
fn a_wildcard_listener_opens_the_loopback_workbench() {
    assert_eq!(
        super::browser_url("0.0.0.0:2011".parse().expect("address")),
        "http://127.0.0.1:2011/"
    );
    assert_eq!(
        super::browser_url("127.0.0.1:3010".parse().expect("address")),
        "http://127.0.0.1:3010/"
    );
}

#[tokio::test]
async fn a_matrix_larger_than_the_json_default_limit_can_be_imported() {
    let app = app();
    let padding = format!("<!--{}-->", "x".repeat(2_200_000));
    let text =
        crate::import_tests::append::FIRST.replace("</AUTOSAR>", &format!("{padding}</AUTOSAR>"));
    let data = BASE64.encode(text);
    assert!(data.len() > 2 * 1024 * 1024);
    let (status, body) = call(
        &app,
        Method::POST,
        "/api/import",
        json!({"files": [{"name": "large.arxml", "data": data}]}),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["counts"]["signals"], 1, "{body}");
}

#[tokio::test]
async fn a_signal_range_can_be_stated_and_cleared_through_the_api() {
    let app = app();
    let (status, state) = call(&app, Method::POST, "/api/sample", Value::Null).await;
    assert_eq!(status, StatusCode::OK);
    let id = state["comm"]["signals"][0]["id"]
        .as_u64()
        .expect("signal id");
    let (status, state) = call(
        &app,
        Method::POST,
        "/api/matrix/update",
        json!({"kind": "Signal", "id": id, "edit": {"min": null, "max": null}}),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{state}");
    let signal = state["comm"]["signals"]
        .as_array()
        .unwrap()
        .iter()
        .find(|signal| signal["id"].as_u64() == Some(id))
        .expect("the signal");
    assert!(signal["min"].is_null(), "{signal}");
    assert!(signal["max"].is_null(), "{signal}");

    let (status, state) = call(
        &app,
        Method::POST,
        "/api/matrix/update",
        json!({"kind": "Signal", "id": id, "edit": {"min": -5, "max": 5}}),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{state}");
    let signal = state["comm"]["signals"]
        .as_array()
        .unwrap()
        .iter()
        .find(|signal| signal["id"].as_u64() == Some(id))
        .expect("the signal");
    assert_eq!(signal["min"], -5.0, "{signal}");
    assert_eq!(signal["max"], 5.0, "{signal}");
}

#[tokio::test]
async fn arxml_files_can_be_appended_through_the_api() {
    let app = app();
    let first = BASE64.encode(crate::import_tests::append::FIRST);
    let (status, body) = call(
        &app,
        Method::POST,
        "/api/import",
        json!({"files": [{"name": "comfort.arxml", "data": first}]}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["counts"]["signals"], 1, "{body}");

    let second = BASE64.encode(crate::import_tests::append::SECOND);
    let (status, body) = call(
        &app,
        Method::POST,
        "/api/import/add",
        json!({"files": [{"name": "body.arxml", "data": second}]}),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["counts"]["signals"], 2, "{body}");
    assert_eq!(body["counts"]["pdus"], 2, "{body}");
    assert_eq!(body["counts"]["ecus"], 2, "{body}");
    assert_eq!(
        body["source_file"].as_str(),
        Some("comfort.arxml + body.arxml")
    );
    assert!(
        body["logs"]
            .as_array()
            .is_some_and(|logs| logs.iter().any(|line| line["text"]
                .as_str()
                .is_some_and(|text| text.contains("Appended files: body.arxml")))),
        "{body}"
    );
}

#[tokio::test]
async fn traceability_reaches_from_a_signal_to_its_interface_material() {
    let app = app();
    let (status, _) = call(&app, Method::POST, "/api/sample", Value::Null).await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = call(&app, Method::POST, "/api/generate", Value::Null).await;
    assert_eq!(status, StatusCode::OK);
    let (status, rows) = call(&app, Method::GET, "/api/traceability", Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{rows}");
    let engine = rows
        .as_array()
        .and_then(|rows| rows.iter().find(|row| row["signal_name"] == "EngineSpeed"))
        .expect("EngineSpeed trace");
    assert_eq!(engine["pdu"], "EngineStatus");
    assert_eq!(engine["frame"], "EngineStatus");
    assert_eq!(engine["network"], "CanPt");
    assert_eq!(engine["interface_name"], "EngineStatus");
    assert_eq!(engine["element_name"], "EngineSpeed");
    assert_eq!(engine["data_type_name"], "EngineSpeed");
    assert_eq!(engine["status"], "Mapped");
    assert_eq!(engine["exported"], true);
}

#[tokio::test]
async fn a_mapping_baseline_reports_change_impact_through_the_api() {
    let app = app();
    let (status, _) = call(&app, Method::POST, "/api/sample", Value::Null).await;
    assert_eq!(status, StatusCode::OK);
    let (status, generated) = call(&app, Method::POST, "/api/generate", Value::Null).await;
    assert_eq!(status, StatusCode::OK);
    let (status, diff) = call(&app, Method::POST, "/api/baseline", Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{diff}");
    assert_eq!(diff["changed"], 0);
    assert!(diff["unchanged"].as_u64().unwrap_or(0) > 0);

    let data_type = generated["model"]["types"]
        .as_array()
        .and_then(|types| types.first())
        .expect("the sample has a generated type");
    let id = data_type["id"].as_u64().expect("type id");
    let name = data_type["name"].as_str().expect("type name");
    let base_type = data_type["impl_type"].as_str().expect("impl type");
    let (status, _) = call(
        &app,
        Method::POST,
        "/api/data-type/update",
        json!({
            "id": id,
            "name": format!("{name}Changed"),
            "base_type": base_type,
            "unit": data_type["unit"],
            "factor": data_type["factor"].as_f64().unwrap_or(1.0),
            "offset": data_type["offset"].as_f64().unwrap_or(0.0),
        }),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, plan) = call(&app, Method::GET, "/api/export-plan", Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{plan}");
    assert!(
        plan["baseline"]["changed"].as_u64().unwrap_or(0) > 0,
        "{plan}"
    );
}

#[tokio::test]
async fn network_traffic_is_computed_from_the_matrix() {
    let app = app();
    let (status, _) = call(&app, Method::POST, "/api/sample", Value::Null).await;
    assert_eq!(status, StatusCode::OK);
    let (status, report) = call(&app, Method::GET, "/api/network-load", Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{report}");
    let canpt = report["networks"]
        .as_array()
        .and_then(|networks| networks.iter().find(|network| network["name"] == "CanPt"))
        .expect("CanPt traffic");
    assert_eq!(canpt["nominal_rate"], 500_000);
    assert!(canpt["cyclic_frames"].as_u64().unwrap_or(0) > 0, "{canpt}");
    assert!(
        canpt["utilization_percent"].as_f64().unwrap_or(0.0) > 0.0,
        "{canpt}"
    );
    assert!(
        canpt["frames"]
            .as_array()
            .is_some_and(|frames| frames.iter().any(|frame| frame["name"] == "EngineStatus")),
        "{canpt}"
    );
}

#[tokio::test]
async fn a_can_network_can_be_exported_as_dbc_through_the_api() {
    let app = app();
    let (status, sample) = call(&app, Method::POST, "/api/sample", Value::Null).await;
    assert_eq!(status, StatusCode::OK);
    let network = sample["comm"]["networks"]
        .as_array()
        .and_then(|networks| networks.iter().find(|network| network["medium"] == "CAN"))
        .and_then(|network| network["id"].as_u64())
        .expect("the sample has a CAN network");
    let (status, file) = call(
        &app,
        Method::POST,
        "/api/export-dbc",
        json!({"network": network}),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{file}");
    let content = file["content"].as_str().expect("DBC content");
    assert!(content.contains("BO_ "), "{content}");
    assert!(content.contains("SG_ EngineSpeed"), "{content}");
    assert!(file["report"]["frames"].as_u64().unwrap_or(0) > 0);
    assert!(!file["filename"].as_str().unwrap_or_default().is_empty());

    let ethernet = sample["comm"]["networks"]
        .as_array()
        .and_then(|networks| {
            networks
                .iter()
                .find(|network| network["medium"] == "Ethernet")
        })
        .and_then(|network| network["id"].as_u64())
        .expect("the sample has an Ethernet network");
    let (status, blocked) = call(
        &app,
        Method::POST,
        "/api/export-dbc",
        json!({"network": ethernet}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(blocked["content"].as_str(), Some(""));
    assert_eq!(
        blocked["report"]["lines"]
            .as_array()
            .and_then(|lines| lines.iter().find(|line| line["kind"] == "Blocked"))
            .and_then(|line| line["code"].as_str()),
        Some("RXA-3400")
    );
}

#[tokio::test]
async fn an_exported_interface_file_can_be_compared_through_the_api() {
    let app = app();
    let (status, _) = call(&app, Method::POST, "/api/sample", Value::Null).await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = call(&app, Method::POST, "/api/generate", Value::Null).await;
    assert_eq!(status, StatusCode::OK);
    let (status, exported) = call(&app, Method::POST, "/api/export", Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{exported}");
    let text = exported["content"].as_str().expect("export content");
    let (status, diff) = call(
        &app,
        Method::POST,
        "/api/interfaces/compare",
        json!({"file_name": "interfaces.arxml", "text": text}),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{diff}");
    assert_eq!(diff["missing"], 0, "{diff}");
    assert_eq!(diff["extra"], 0, "{diff}");
    assert_eq!(diff["changed"], 0, "{diff}");
    assert_eq!(
        diff["matching"].as_u64(),
        diff["model_interfaces"].as_u64(),
        "{diff}"
    );
    let (status, _) = call(
        &app,
        Method::POST,
        "/api/interfaces/compare",
        json!({"file_name": "component.arxml", "text": "<AUTOSAR/>"}),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn a_swc_file_can_be_compared_against_the_ecu_port_map() {
    let app = app();
    let (status, _) = call(&app, Method::POST, "/api/sample", Value::Null).await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = call(&app, Method::POST, "/api/generate", Value::Null).await;
    assert_eq!(status, StatusCode::OK);
    // One component with one sender-receiver port the sample really expects.
    let text = concat!(
        r#"<AUTOSAR xmlns="http://autosar.org/schema/r4.0"><AR-PACKAGES><AR-PACKAGE>"#,
        r#"<SHORT-NAME>Pkg</SHORT-NAME><ELEMENTS>"#,
        r#"<APPLICATION-SW-COMPONENT-TYPE><SHORT-NAME>EngineControl</SHORT-NAME><PORTS>"#,
        r#"<P-PORT-PROTOTYPE><SHORT-NAME>EngineStatusTx</SHORT-NAME>"#,
        r#"<PORT-INTERFACE-TREF DEST="SENDER-RECEIVER-INTERFACE">/Pkg/Interfaces/EngineStatus</PORT-INTERFACE-TREF>"#,
        r#"</P-PORT-PROTOTYPE></PORTS></APPLICATION-SW-COMPONENT-TYPE>"#,
        r#"</ELEMENTS></AR-PACKAGE></AR-PACKAGES></AUTOSAR>"#
    );
    let (status, diff) = call(
        &app,
        Method::POST,
        "/api/swc/compare",
        json!({"file_name": "swc.arxml", "text": text}),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{diff}");
    assert!(diff["model_ports"].as_u64().unwrap_or(0) > 1, "{diff}");
    assert_eq!(diff["matching"], 1, "{diff}");
    assert!(diff["missing"].as_u64().unwrap_or(0) > 1, "{diff}");
    let matched = diff["entries"]
        .as_array()
        .expect("entries")
        .iter()
        .find(|entry| entry["interface"] == "EngineStatus" && entry["ecu"] == "EngineControl")
        .expect("the EngineStatus port row");
    assert_eq!(matched["status"], "Match", "{matched}");
    assert_eq!(matched["direction"], "Tx", "{matched}");
    let (status, error) = call(
        &app,
        Method::POST,
        "/api/swc/compare",
        json!({"file_name": "matrix.arxml", "text": "<AUTOSAR/>"}),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(
        error
            .as_str()
            .unwrap_or_default()
            .contains("APPLICATION-SW-COMPONENT-TYPE"),
        "{error}"
    );
}

#[tokio::test]
async fn the_sample_can_be_loaded_and_generated_from_the_api() {
    let app = app();
    let (status, sample) = call(&app, Method::POST, "/api/sample", Value::Null).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(sample["counts"]["signals"], 55);
    assert_eq!(sample["mock"], true);

    let (status, generated) = call(&app, Method::POST, "/api/generate", Value::Null).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(generated["counts"]["interfaces"], 14);
    assert_eq!(generated["counts"]["elements"], 55);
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
async fn the_communication_matrix_pairs_every_frame_sender_with_every_receiver() {
    let app = app();
    let (status, sample) = call(&app, Method::POST, "/api/sample", Value::Null).await;
    assert_eq!(status, StatusCode::OK);
    let ecus = sample["comm"]["ecus"].as_array().expect("ecus");
    let ecu_id = |name: &str| {
        ecus.iter().find(|ecu| ecu["name"] == name).expect("ecu")["id"]
            .as_u64()
            .expect("id")
    };
    let frames = sample["comm"]["frames"].as_array().expect("frames");
    let frame_name = |id: u64| {
        frames
            .iter()
            .find(|frame| frame["id"] == id)
            .expect("frame")["name"]
            .as_str()
            .expect("name")
            .to_string()
    };
    let links = sample["communication_matrix"]["links"]
        .as_array()
        .expect("links");
    let messages = |sender: u64, receiver: u64| -> Vec<String> {
        let link = links
            .iter()
            .find(|link| {
                link["sender"].as_u64() == Some(sender)
                    && link["receiver"].as_u64() == Some(receiver)
            })
            .expect("link");
        link["messages"]
            .as_array()
            .expect("messages")
            .iter()
            .map(|message| frame_name(message["frame"].as_u64().expect("frame")))
            .collect()
    };

    assert_eq!(links.len(), 13);
    assert_eq!(
        messages(ecu_id("EngineControl"), ecu_id("ClusterDisplay")),
        ["EngineStatus", "DiagResponse"]
    );
    assert_eq!(
        messages(ecu_id("SafetyController"), ecu_id("ClusterDisplay")),
        ["WheelSpeed", "HighVoltageStatus", "SensorContainer"]
    );
    assert_eq!(
        messages(ecu_id("BodyControl"), ecu_id("ClusterDisplay")),
        ["DoorLayout", "LockStatus", "BodyCommand"]
    );
    assert!(links.iter().all(|link| link["sender"] != link["receiver"]));
    let camera_frame = frames
        .iter()
        .find(|frame| frame["name"] == "CameraStatus")
        .expect("CameraStatus frame")["id"]
        .as_u64()
        .expect("id");
    let camera_pdu = sample["comm"]["pdus"]
        .as_array()
        .expect("pdus")
        .iter()
        .find(|pdu| pdu["name"] == "CameraStatus")
        .expect("CameraStatus PDU")["id"]
        .as_u64()
        .expect("id");
    let camera_message = links
        .iter()
        .flat_map(|link| link["messages"].as_array().expect("messages"))
        .find(|message| message["frame"].as_u64() == Some(camera_frame))
        .expect("CameraStatus message");
    assert_eq!(
        camera_message["pdus"],
        json!([camera_pdu]),
        "the frame carries its PDU in the matrix payload"
    );

    let (status, _) = call(
        &app,
        Method::POST,
        "/api/matrix/update",
        json!({"kind": "Pdu", "id": camera_pdu, "edit": {"receivers": []}}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (_, updated) = call(&app, Method::GET, "/api/state", Value::Null).await;
    let lacks_camera = |link: &Value| {
        !link["messages"]
            .as_array()
            .expect("messages")
            .iter()
            .any(|message| message["frame"].as_u64() == Some(camera_frame))
    };
    assert!(
        updated["communication_matrix"]["links"]
            .as_array()
            .expect("links")
            .iter()
            .all(lacks_camera),
        "a frame whose PDU has no receiver must leave the matrix"
    );
    assert!(
        updated["communication_matrix"]["without_receiver"]
            .as_array()
            .expect("without_receiver")
            .iter()
            .any(|id| id.as_u64() == Some(camera_frame)),
        "a frame with no receiver must be reported instead of disappearing"
    );
}

#[tokio::test]
async fn a_signal_receives_through_its_pdu_only() {
    let app = app();
    let (_, sample) = call(&app, Method::POST, "/api/sample", Value::Null).await;
    let signal = sample["comm"]["signals"]
        .as_array()
        .expect("signals")
        .iter()
        .find(|signal| signal["name"] == "EngineTemperature")
        .expect("EngineTemperature");
    let signal_id = signal["id"].as_u64().expect("id");
    let pdu = sample["comm"]["pdus"]
        .as_array()
        .expect("pdus")
        .iter()
        .find(|pdu| pdu["id"] == signal["pdu"])
        .expect("EngineStatus");
    let pdu_id = pdu["id"].as_u64().expect("id");
    let pdu_receivers: Vec<String> = pdu["receivers"]
        .as_array()
        .expect("receivers")
        .iter()
        .map(|id| {
            sample["comm"]["ecus"]
                .as_array()
                .expect("ecus")
                .iter()
                .find(|ecu| ecu["id"] == *id)
                .expect("ecu")["name"]
                .as_str()
                .expect("name")
                .to_string()
        })
        .collect();

    let rows = inspect_rows(&app, "Signal", signal_id).await;
    let receiver_names = |rows: &[Value]| -> Vec<String> {
        inspect_row(rows, "Receivers")["value"]["Refs"]
            .as_array()
            .expect("refs")
            .iter()
            .map(|item| item[0].as_str().expect("name").to_string())
            .collect()
    };
    assert_eq!(receiver_names(&rows), pdu_receivers);
    assert!(
        rows.iter().all(|row| row["label"] != "System receivers"),
        "a Signal is an ISignal and has no receiver list outside its PDU"
    );

    let cluster = sample["comm"]["ecus"]
        .as_array()
        .expect("ecus")
        .iter()
        .find(|ecu| ecu["name"] == "ClusterDisplay")
        .expect("ClusterDisplay")["id"]
        .clone();
    let (status, _) = call(
        &app,
        Method::POST,
        "/api/matrix/update",
        json!({"kind": "Pdu", "id": pdu_id, "edit": {"receivers": [cluster]}}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let rows = inspect_rows(&app, "Signal", signal_id).await;
    assert_eq!(
        receiver_names(&rows),
        ["ClusterDisplay"],
        "editing the PDU changes the ISignal's receivers"
    );
}

#[tokio::test]
async fn signal_layouts_cannot_overlap_or_leave_the_pdu() {
    let app = app();
    let (_, sample) = call(&app, Method::POST, "/api/sample", Value::Null).await;
    let signal = sample["comm"]["signals"]
        .as_array()
        .expect("signals")
        .iter()
        .find(|signal| signal["name"] == "EngineTemperature")
        .expect("EngineTemperature");
    let signal_id = signal["id"].as_u64().expect("id");
    let pdu_id = signal["pdu"].as_u64().expect("pdu");
    assert_eq!(signal["start_bit"], 16);
    assert_eq!(signal["length"], 8);

    let (status, _) = call(
        &app,
        Method::POST,
        "/api/matrix/update",
        json!({"kind": "Signal", "id": signal_id, "edit": {"start_bit": 8, "length": 8}}),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::BAD_REQUEST,
        "bits 8..16 overlap EngineSpeed at 0..16"
    );
    let (_, after) = call(&app, Method::GET, "/api/state", Value::Null).await;
    let stored = after["comm"]["signals"]
        .as_array()
        .expect("signals")
        .iter()
        .find(|signal| signal["id"] == signal_id)
        .expect("signal");
    assert_eq!(stored["start_bit"], 16, "a refused edit must not move it");

    let (status, _) = call(
        &app,
        Method::POST,
        "/api/matrix/create",
        json!({"kind": "Signal", "edit": {
            "name": "OverlapSignal",
            "pdu": pdu_id,
            "start_bit": 0,
            "length": 8
        }}),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::BAD_REQUEST,
        "a new signal may not overlap EngineSpeed"
    );
    let (_, after) = call(&app, Method::GET, "/api/state", Value::Null).await;
    assert!(
        after["comm"]["signals"]
            .as_array()
            .expect("signals")
            .iter()
            .all(|signal| signal["name"] != "OverlapSignal"),
        "a refused create must be rolled back"
    );

    let (status, _) = call(
        &app,
        Method::POST,
        "/api/matrix/create",
        json!({"kind": "Signal", "edit": {
            "name": "OverflowSignal",
            "pdu": pdu_id,
            "start_bit": 60,
            "length": 8
        }}),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::BAD_REQUEST,
        "bits 60..68 do not fit the 8-byte PDU"
    );

    let (status, created) = call(
        &app,
        Method::POST,
        "/api/matrix/create",
        json!({"kind": "Signal", "edit": {
            "name": "TailSignal",
            "pdu": pdu_id,
            "start_bit": 56,
            "length": 8
        }}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(
        created["project"]["comm"]["signals"]
            .as_array()
            .expect("signals")
            .iter()
            .any(|signal| signal["name"] == "TailSignal"),
        "a non-overlapping signal that fits must be accepted"
    );
}

#[tokio::test]
async fn can_fd_is_a_frame_flag_on_a_can_fd_network() {
    let app = app();
    let (_, sample) = call(&app, Method::POST, "/api/sample", Value::Null).await;
    let frame = sample["comm"]["frames"]
        .as_array()
        .expect("frames")
        .iter()
        .find(|frame| frame["name"] == "HighVoltageStatus")
        .expect("HighVoltageStatus");
    let frame_id = frame["id"].as_u64().expect("id");
    assert_eq!(frame["length"], 24);
    assert_eq!(frame["can_fd"], true);

    let (status, _) = call(
        &app,
        Method::POST,
        "/api/matrix/update",
        json!({"kind": "Frame", "id": frame_id, "edit": {"can_fd": false}}),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::BAD_REQUEST,
        "a 24-byte classic CAN frame is invalid"
    );
    let (_, after) = call(&app, Method::GET, "/api/state", Value::Null).await;
    let stored = after["comm"]["frames"]
        .as_array()
        .expect("frames")
        .iter()
        .find(|frame| frame["id"] == frame_id)
        .expect("frame");
    assert_eq!(stored["can_fd"], true, "a refused edit must not clear FD");

    let (status, updated) = call(
        &app,
        Method::POST,
        "/api/matrix/update",
        json!({"kind": "Frame", "id": frame_id, "edit": {"can_fd": true, "length": 24}}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let stored = updated["comm"]["frames"]
        .as_array()
        .expect("frames")
        .iter()
        .find(|frame| frame["id"] == frame_id)
        .expect("frame");
    assert_eq!(stored["can_fd"], true);

    let engine = sample["comm"]["frames"]
        .as_array()
        .expect("frames")
        .iter()
        .find(|frame| frame["name"] == "EngineStatus")
        .expect("EngineStatus");
    let engine_id = engine["id"].as_u64().expect("id");
    let (status, _) = call(
        &app,
        Method::POST,
        "/api/matrix/update",
        json!({"kind": "Frame", "id": engine_id, "edit": {"can_fd": true}}),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::BAD_REQUEST,
        "a classic CAN network cannot carry an FD frame"
    );
    let (status, _) = call(
        &app,
        Method::POST,
        "/api/matrix/update",
        json!({"kind": "Frame", "id": engine_id, "edit": {"length": 12}}),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::BAD_REQUEST,
        "a classic CAN frame is limited to 8 bytes"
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
        !sample["comm"]["units"]
            .as_array()
            .expect("units")
            .is_empty(),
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
    assert!(
        saved["comm"]["compu_methods"]
            .as_array()
            .expect("methods")
            .iter()
            .any(|method| method["name"] == "RpmTimesTwo" && method["unit"] == unit_id)
    );
}

#[tokio::test]
async fn merging_units_moves_references_and_removes_the_source() {
    let app = app();
    let (_, sample) = call(&app, Method::POST, "/api/sample", Value::Null).await;
    let units = sample["comm"]["units"].as_array().expect("units");
    let source = units
        .iter()
        .find(|unit| unit["short_name"] == "Bar")
        .expect("the sample Bar unit")["id"]
        .as_u64()
        .expect("source id");
    let target = units
        .iter()
        .find(|unit| unit["short_name"] == "Nm")
        .expect("the sample Nm unit")["id"]
        .as_u64()
        .expect("target id");

    let (status, merged) = call(
        &app,
        Method::POST,
        "/api/units/merge",
        json!({ "source": source, "target": target }),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let units = merged["comm"]["units"].as_array().expect("units");
    assert!(
        units.iter().all(|unit| unit["id"] != source),
        "the source unit must be removed"
    );
    assert!(
        units.iter().any(|unit| unit["id"] == target),
        "the target unit must stay"
    );
    assert!(
        merged["comm"]["compu_methods"]
            .as_array()
            .expect("methods")
            .iter()
            .all(|method| method["unit"] != source),
        "no computation method may still point at the removed unit"
    );
}

#[tokio::test]
async fn a_signal_selects_a_base_type_from_the_catalog() {
    let app = app();
    let (_, sample) = call(&app, Method::POST, "/api/sample", Value::Null).await;
    let base = sample["comm"]["base_types"]
        .as_array()
        .expect("base types")
        .iter()
        .find(|base| base["name"] == "sint8")
        .expect("the platform catalog");
    let base_id = base["id"].as_u64().expect("base type id");
    assert_eq!(base["size"], 8);
    assert_eq!(base["encoding"], "2C");

    let rows = inspect_rows(&app, "BaseType", base_id).await;
    assert_eq!(
        inspect_row(&rows, "Platform type")["value"]["Text"],
        json!("sint8")
    );

    let signal = sample["comm"]["signals"]
        .as_array()
        .expect("signals")
        .iter()
        .find(|signal| signal["length"] == 2)
        .expect("a narrow signal");
    let signal_id = signal["id"].as_u64().expect("signal id");
    let (status, _) = call(
        &app,
        Method::POST,
        "/api/matrix/update",
        json!({"kind": "Signal", "id": signal_id, "edit": {"base_type": base_id}}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (_, after) = call(&app, Method::GET, "/api/state", Value::Null).await;
    let stored = after["comm"]["signals"]
        .as_array()
        .expect("signals")
        .iter()
        .find(|signal| signal["id"] == signal_id)
        .expect("the signal");
    assert_eq!(stored["base_type"], "sint8");
    assert_eq!(stored["signed"], true);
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
                "start_bit": 56,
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
    let pdu = sample["comm"]["pdus"][2]["id"].clone();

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
                "start_bit": 16,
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
            "edit": {"name": "AuxSignal2", "start_bit": 16, "length": 16}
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
    assert_eq!(signal["start_bit"], 16);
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
    let compu = rows
        .iter()
        .find(|row| row["label"] == "Compu method")
        .expect("Compu method row");
    assert_eq!(
        compu["value"]["Ref"]["target"]["kind"], "CompuMethod",
        "the compu method name must be a link"
    );
    let derived = body["groups"]
        .as_array()
        .expect("groups")
        .iter()
        .find(|group| group["title"] == "Derived From")
        .expect("Derived From group");
    assert!(
        !derived["rows"].as_array().expect("derived rows").is_empty()
            && derived["rows"]
                .as_array()
                .expect("derived rows")
                .iter()
                .all(|row| row["value"]["Ref"]["target"]["kind"] == "Signal"),
        "a type must link back to the signals it was derived from: {derived}"
    );
}

#[tokio::test]
async fn the_inspector_links_names_to_the_objects_they_name() {
    let app = app();
    let (_, sample) = call(&app, Method::POST, "/api/sample", Value::Null).await;

    let signal = sample["comm"]["signals"]
        .as_array()
        .expect("signals")
        .iter()
        .find(|signal| signal["name"] == "EngineSpeed")
        .expect("EngineSpeed");
    let rows = inspect_rows(&app, "Signal", signal["id"].as_u64().expect("id")).await;
    assert_eq!(
        inspect_row(&rows, "Frame")["value"]["Ref"]["target"]["kind"],
        "Frame",
        "the frame name must be a link"
    );
    assert_eq!(
        inspect_row(&rows, "Unit")["value"]["Ref"]["target"]["kind"],
        "Unit",
        "the unit name must be a link"
    );
    assert_eq!(
        inspect_row(&rows, "Compu method")["value"]["Ref"]["target"]["kind"],
        "CompuMethod",
        "the signal's encoding method must be a link"
    );
    let senders = &inspect_row(&rows, "Senders")["value"]["Refs"];
    assert!(
        senders.is_array(),
        "Senders must be one link per ECU: {}",
        inspect_row(&rows, "Senders")["value"]
    );
    assert!(
        senders
            .as_array()
            .expect("senders")
            .iter()
            .all(|item| item[1]["kind"] == "Ecu")
    );

    let pdu = sample["comm"]["pdus"]
        .as_array()
        .expect("pdus")
        .iter()
        .find(|pdu| pdu["name"] == "EngineStatus")
        .expect("EngineStatus");
    let rows = inspect_rows(&app, "Pdu", pdu["id"].as_u64().expect("id")).await;
    let receivers = &inspect_row(&rows, "Receivers")["value"];
    assert!(
        receivers["Refs"].is_array() || *receivers == json!("Empty"),
        "PDU receivers must be links: {receivers}"
    );
    if receivers["Refs"].is_array() {
        assert!(
            receivers["Refs"]
                .as_array()
                .expect("receivers")
                .iter()
                .all(|item| item[1]["kind"] == "Ecu")
        );
    }
    assert!(
        rows.iter()
            .any(|row| row["value"]["Ref"]["target"]["kind"] == "Signal"),
        "a PDU's signals must be links"
    );

    let frame = sample["comm"]["frames"]
        .as_array()
        .expect("frames")
        .iter()
        .find(|frame| frame["name"] == "EngineStatus")
        .expect("EngineStatus frame");
    let rows = inspect_rows(&app, "Frame", frame["id"].as_u64().expect("id")).await;
    let frame_names = |label: &str| -> Vec<String> {
        inspect_row(&rows, label)["value"]["Refs"]
            .as_array()
            .expect("refs")
            .iter()
            .map(|item| item[0].as_str().expect("name").to_string())
            .collect()
    };
    assert_eq!(frame_names("Senders"), ["EngineControl"]);
    assert_eq!(
        frame_names("Receivers"),
        ["TransmissionControl", "ClusterDisplay"],
        "a frame's receivers are the receivers of its PDU"
    );

    let ecu = sample["comm"]["ecus"]
        .as_array()
        .expect("ecus")
        .iter()
        .find(|ecu| ecu["name"] == "EngineControl")
        .expect("EngineControl");
    let rows = inspect_rows(&app, "Ecu", ecu["id"].as_u64().expect("id")).await;
    assert!(
        inspect_row(&rows, "Networks")["value"]["Refs"].is_array(),
        "an ECU's networks must be links"
    );

    let network = &sample["comm"]["networks"].as_array().expect("networks")[0];
    let rows = inspect_rows(&app, "Network", network["id"].as_u64().expect("id")).await;
    assert!(
        inspect_row(&rows, "ECUs")["value"]["Refs"].is_array(),
        "a network's ECUs must be links"
    );
}

#[tokio::test]
async fn an_ecu_can_be_placed_on_networks() {
    let app = app();
    let (_, sample) = call(&app, Method::POST, "/api/sample", Value::Null).await;
    let ecu = sample["comm"]["ecus"]
        .as_array()
        .expect("ecus")
        .iter()
        .find(|ecu| ecu["name"] == "EngineControl")
        .expect("EngineControl");
    let ecu_id = ecu["id"].as_u64().expect("id");
    let networks = sample["comm"]["networks"].as_array().expect("networks");
    let first = networks[0]["id"].as_u64().expect("network id");
    let second = networks[1]["id"].as_u64().expect("network id");

    let (status, body) = call(
        &app,
        Method::POST,
        "/api/matrix/update",
        json!({"kind": "Ecu", "id": ecu_id, "edit": {"networks": [first, second]}}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let updated = body["comm"]["ecus"]
        .as_array()
        .expect("ecus")
        .iter()
        .find(|ecu| ecu["id"] == ecu_id)
        .expect("the ECU");
    assert_eq!(updated["networks"], json!([first, second]));
    for id in [first, second] {
        let network = body["comm"]["networks"]
            .as_array()
            .expect("networks")
            .iter()
            .find(|network| network["id"] == id)
            .expect("a network");
        assert!(
            network["ecus"]
                .as_array()
                .expect("network ECUs")
                .contains(&json!(ecu_id)),
            "network {id} must list the ECU it carries"
        );
    }

    let (status, body) = call(
        &app,
        Method::POST,
        "/api/matrix/update",
        json!({"kind": "Ecu", "id": ecu_id, "edit": {"networks": [first]}}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let network = body["comm"]["networks"]
        .as_array()
        .expect("networks")
        .iter()
        .find(|network| network["id"] == second)
        .expect("the second network");
    assert!(
        !network["ecus"]
            .as_array()
            .expect("network ECUs")
            .contains(&json!(ecu_id)),
        "removing a network from the ECU must remove it from the network too"
    );
}

#[tokio::test]
async fn a_hand_edited_data_element_survives_regeneration() {
    let app = app();
    call(&app, Method::POST, "/api/sample", Value::Null).await;
    let (_, generated) = call(&app, Method::POST, "/api/generate", Value::Null).await;
    let element = generated["model"]["elements"].as_array().expect("elements")[0].clone();
    let id = element["id"].as_u64().expect("id");
    let interface_id = element["interface_id"].as_u64().expect("interface");
    let current_type = element["data_type"].as_u64();
    let type_id = generated["model"]["types"]
        .as_array()
        .expect("types")
        .iter()
        .map(|data_type| data_type["id"].as_u64().expect("type id"))
        .find(|candidate| Some(*candidate) != current_type)
        .expect("a second data type");

    let (status, body) = call(
        &app,
        Method::POST,
        "/api/element/update",
        json!({
            "id": id,
            "name": "HandEditedElement",
            "data_type": type_id,
            "comment": "Reviewed by hand"
        }),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let updated = body["model"]["elements"]
        .as_array()
        .expect("elements")
        .iter()
        .find(|candidate| candidate["id"] == id)
        .expect("the edited element");
    assert_eq!(updated["name"], "HandEditedElement");
    assert_eq!(updated["data_type"], json!(type_id));
    assert_eq!(updated["note"], "Reviewed by hand");
    assert_eq!(updated["status"], "Modified");

    let (_, regenerated) = call(&app, Method::POST, "/api/generate", Value::Null).await;
    let kept = regenerated["model"]["elements"]
        .as_array()
        .expect("elements")
        .iter()
        .find(|candidate| candidate["id"] == id)
        .expect("the kept element");
    assert_eq!(kept["name"], "HandEditedElement");
    assert_eq!(kept["data_type"], json!(type_id));
    assert_eq!(kept["note"], "Reviewed by hand");
    assert_eq!(kept["status"], "Modified");
    assert!(
        regenerated["generation"]["lines"]
            .as_array()
            .expect("report lines")
            .iter()
            .any(|line| line["code"] == "RXA-2205"),
        "regeneration must report the kept hand edit"
    );

    let sibling = generated["model"]["elements"]
        .as_array()
        .expect("elements")
        .iter()
        .find(|candidate| candidate["id"] != id && candidate["interface_id"] == interface_id)
        .expect("another element in the same interface");
    let (status, _) = call(
        &app,
        Method::POST,
        "/api/element/update",
        json!({"id": id, "name": sibling["name"]}),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::BAD_REQUEST,
        "a duplicate data element name in one interface must be refused"
    );
}

#[tokio::test]
async fn selecting_a_compu_method_copies_its_encoding_to_the_signal() {
    let app = app();
    let (_, sample) = call(&app, Method::POST, "/api/sample", Value::Null).await;
    let signal = sample["comm"]["signals"]
        .as_array()
        .expect("signals")
        .iter()
        .find(|signal| signal["name"] == "EngineSpeed")
        .expect("EngineSpeed");
    let signal_id = signal["id"].as_u64().expect("id");
    let current_method = signal["compu_method"].as_u64();
    let method = sample["comm"]["compu_methods"]
        .as_array()
        .expect("compu methods")
        .iter()
        .find(|method| {
            method["id"].as_u64() != current_method
                && method["factor"]
                    .as_f64()
                    .is_some_and(|factor| factor != 1.0)
        })
        .expect("a scaled method");
    let method_id = method["id"].as_u64().expect("method id");
    let unit_id = method["unit"].as_u64().expect("the method has a unit");
    let unit = sample["comm"]["units"]
        .as_array()
        .expect("units")
        .iter()
        .find(|unit| unit["id"].as_u64() == Some(unit_id))
        .expect("the unit");

    let (status, body) = call(
        &app,
        Method::POST,
        "/api/matrix/update",
        json!({"kind": "Signal", "id": signal_id, "edit": {"compu_method": method_id}}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let updated = body["comm"]["signals"]
        .as_array()
        .expect("signals")
        .iter()
        .find(|candidate| candidate["id"] == signal_id)
        .expect("the signal");
    assert_eq!(updated["compu_method"], json!(method_id));
    assert_eq!(updated["factor"], method["factor"]);
    assert_eq!(updated["offset"], method["offset"]);
    assert_eq!(updated["unit"], unit["display_name"]);
    assert_eq!(updated["values"], method["values"]);
}

#[tokio::test]
async fn a_network_can_assign_its_ecus() {
    let app = app();
    let (_, sample) = call(&app, Method::POST, "/api/sample", Value::Null).await;
    let network = sample["comm"]["networks"].as_array().expect("networks")[0].clone();
    let network_id = network["id"].as_u64().expect("id");
    let ecus = sample["comm"]["ecus"].as_array().expect("ecus");
    let first = ecus[0]["id"].as_u64().expect("id");
    let second = ecus[1]["id"].as_u64().expect("id");

    let (status, body) = call(
        &app,
        Method::POST,
        "/api/matrix/update",
        json!({"kind": "Network", "id": network_id, "edit": {"ecus": [first, second]}}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let updated = body["comm"]["networks"]
        .as_array()
        .expect("networks")
        .iter()
        .find(|network| network["id"] == network_id)
        .expect("the network");
    assert_eq!(updated["ecus"], json!([first, second]));
    for id in [first, second] {
        let ecu = body["comm"]["ecus"]
            .as_array()
            .expect("ecus")
            .iter()
            .find(|ecu| ecu["id"] == id)
            .expect("an ECU");
        assert!(
            ecu["networks"]
                .as_array()
                .expect("ECU networks")
                .contains(&json!(network_id)),
            "ECU {id} must name the network it was assigned to"
        );
    }

    let (status, body) = call(
        &app,
        Method::POST,
        "/api/matrix/update",
        json!({"kind": "Network", "id": network_id, "edit": {"ecus": [first]}}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let released = body["comm"]["ecus"]
        .as_array()
        .expect("ecus")
        .iter()
        .find(|ecu| ecu["id"] == second)
        .expect("the released ECU");
    assert!(
        !released["networks"]
            .as_array()
            .expect("ECU networks")
            .contains(&json!(network_id)),
        "removing an ECU from the network must remove the network from the ECU too"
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

#[tokio::test]
async fn system_signal_fanout_and_signal_state_are_editable_through_the_api() {
    let app = app();
    let (_, sample) = call(&app, Method::POST, "/api/sample", Value::Null).await;
    let comm = &sample["comm"];
    let signals = comm["signals"].as_array().expect("signals");
    let first = &signals[0];
    let first_id = first["id"].as_u64().expect("first signal id");
    let first_pdu = first["pdu"].as_u64().expect("first PDU");
    let first_length = first["length"].as_u64().expect("first length");
    let pdu_length = comm["pdus"]
        .as_array()
        .expect("PDUs")
        .iter()
        .find(|pdu| pdu["id"] == first_pdu)
        .and_then(|pdu| pdu["length"].as_u64())
        .expect("first PDU length")
        * 8;
    let occupied: Vec<(u64, u64)> = signals
        .iter()
        .filter(|signal| signal["pdu"] == first_pdu)
        .map(|signal| {
            let start = signal["start_bit"].as_u64().unwrap();
            (start, start + signal["length"].as_u64().unwrap())
        })
        .collect();
    let update_bit = (0..pdu_length)
        .find(|bit| {
            !occupied
                .iter()
                .any(|(start, end)| start <= bit && bit < end)
        })
        .expect("a free bit in the PDU");
    let second = signals
        .iter()
        .find(|signal| signal["pdu"] != first_pdu)
        .expect("a signal in another PDU");
    let second_id = second["id"].as_u64().expect("second signal id");

    let (status, updated) = call(
        &app,
        Method::POST,
        "/api/matrix/update",
        json!({
            "kind": "Signal",
            "id": first_id,
            "edit": {
                "init_value": 5,
                "update_bit": update_bit,
                "system_signal": "SharedLogical"
            }
        }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{updated}");
    let first_system = updated["comm"]["signals"]
        .as_array()
        .expect("signals")
        .iter()
        .find(|signal| signal["id"] == first_id)
        .and_then(|signal| signal["system_signal"].as_u64())
        .expect("the explicit SystemSignal");
    assert_eq!(first_length, first["length"].as_u64().unwrap());
    assert_eq!(
        updated["comm"]["system_signals"]
            .as_array()
            .expect("system signals")
            .iter()
            .find(|system| system["id"] == first_system)
            .map(|system| system["name"].clone()),
        Some(json!("SharedLogical"))
    );

    let (status, updated) = call(
        &app,
        Method::POST,
        "/api/matrix/update",
        json!({
            "kind": "Signal",
            "id": second_id,
            "edit": {"system_signal": "SharedLogical"}
        }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{updated}");
    let instances = updated["comm"]["signals"]
        .as_array()
        .expect("signals")
        .iter()
        .filter(|signal| signal["system_signal"] == first_system)
        .count();
    assert_eq!(instances, 2, "two I-Signals share one SystemSignal");

    let frame = &sample["comm"]["frames"][0];
    let frame_id = frame["id"].as_u64().expect("frame id");
    let (status, updated) = call(
        &app,
        Method::POST,
        "/api/matrix/update",
        json!({
            "kind": "Frame",
            "id": frame_id,
            "edit": {
                "pdu_start_position": 0,
                "pdu_byte_order": "MostSignificantFirst"
            }
        }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{updated}");
    let written = updated["comm"]["frames"]
        .as_array()
        .expect("frames")
        .iter()
        .find(|frame| frame["id"] == frame_id)
        .expect("the edited frame");
    assert_eq!(written["pdu_start_position"], 0);
    assert_eq!(written["pdu_byte_order"], "MostSignificantFirst");
}

#[tokio::test]
async fn a_pure_ethernet_matrix_can_be_built_and_saved_from_scratch() {
    let app = app();
    let (status, created) = call(
        &app,
        Method::POST,
        "/api/matrix/create",
        json!({"kind": "Network", "edit": {
            "name": "Eth",
            "cluster": "Ethernet, 100000000 bit/s",
            "medium": "Ethernet",
            "vlans": [3],
            "physical_layer": "Base100T1"
        }}),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{created}");
    let network = created["id"].as_u64().expect("network id");

    let (_, created) = call(
        &app,
        Method::POST,
        "/api/matrix/create",
        json!({"kind": "Ecu", "edit": {"name": "A"}}),
    )
    .await;
    let a = created["id"].as_u64().expect("ECU A");
    let (_, created) = call(
        &app,
        Method::POST,
        "/api/matrix/create",
        json!({"kind": "Ecu", "edit": {"name": "B"}}),
    )
    .await;
    let b = created["id"].as_u64().expect("ECU B");
    for ecu in [a, b] {
        let (status, updated) = call(
            &app,
            Method::POST,
            "/api/matrix/update",
            json!({"kind": "Ecu", "id": ecu, "edit": {
                "networks": [network],
                "vlan_configs": [{"network": network, "vlans": [3], "default_vlan": 3}]
            }}),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{updated}");
    }

    let (_, created) = call(
        &app,
        Method::POST,
        "/api/matrix/create",
        json!({"kind": "Pdu", "edit": {"name": "P", "length": 8}}),
    )
    .await;
    let pdu = created["id"].as_u64().expect("PDU");
    let (status, created) = call(
        &app,
        Method::POST,
        "/api/matrix/create",
        json!({"kind": "Signal", "edit": {
            "name": "S", "pdu": pdu, "start_bit": 0, "length": 8
        }}),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{created}");
    let (status, updated) = call(
        &app,
        Method::POST,
        "/api/matrix/update",
        json!({"kind": "Pdu", "id": pdu, "edit": {
            "senders": [a],
            "receivers": [b]
        }}),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{updated}");

    let (status, created) = call(
        &app,
        Method::POST,
        "/api/soad/socket",
        json!({
            "name": "AepA",
            "network": network,
            "vlan_id": 3,
            "ecu": a,
            "ip_address": "10.0.0.1",
            "network_mask": "255.255.255.0",
            "address_source": "FIXED",
            "transport": "UDP",
            "port": 5000
        }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{created}");
    let client = created["id"].as_u64().expect("client socket");
    let (status, created) = call(
        &app,
        Method::POST,
        "/api/soad/socket",
        json!({
            "name": "AepB",
            "network": network,
            "vlan_id": 3,
            "ecu": b,
            "ip_address": "10.0.0.2",
            "network_mask": "255.255.255.0",
            "address_source": "FIXED",
            "transport": "UDP",
            "port": 5000
        }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{created}");
    let server = created["id"].as_u64().expect("server socket");

    let (status, created) = call(
        &app,
        Method::POST,
        "/api/soad/bundle",
        json!({
            "name": "Bundle",
            "network": network,
            "vlan_id": 3,
            "client": client,
            "server": server,
            "pdus": [{"pdu": pdu, "header_id": 7, "routing_groups": ["/Test/Group"]}]
        }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{created}");
    let bundle = created["id"].as_u64().expect("bundle");

    let (_, state) = call(&app, Method::GET, "/api/state", Value::Null).await;
    assert!(
        state["communication_matrix"]["links"]
            .as_array()
            .expect("links")
            .iter()
            .any(|link| link["sender"] == a
                && link["receiver"] == b
                && link["messages"]
                    .as_array()
                    .expect("messages")
                    .iter()
                    .any(|message| message["bundle"] == bundle)),
        "the SoAd bundle must appear as a matrix message: {state}"
    );
    assert!(
        !state["diagnostics"]
            .as_array()
            .expect("diagnostics")
            .iter()
            .any(|item| item["code"] == "RXA-1153" || item["code"] == "RXA-1154"),
        "the from-scratch SoAd definition must be consistent: {state}"
    );

    let (status, file) = call(&app, Method::POST, "/api/matrix/save", Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{file}");
    let content = file["content"].as_str().expect("matrix ARXML");
    assert!(content.contains("<SO-AD-CONFIG>"), "{content}");
    assert!(content.contains("<COMM-CONNECTORS>"), "{content}");
    assert!(content.contains("<I-PDU-PORT-REFS>"), "{content}");
    assert!(content.contains("<SO-AD-ROUTING-GROUP>"), "{content}");

    let back = crate::arxml::parse_all(&[("scratch.arxml".to_string(), content.to_string())])
        .expect("read the written matrix");
    assert_eq!(back.comm.socket_addresses.len(), 2);
    assert_eq!(back.comm.soad_bundles.len(), 1);
    let back_pdu = back
        .comm
        .pdus
        .iter()
        .find(|pdu| pdu.name == "P")
        .expect("PDU P")
        .id;
    let back_a = back
        .comm
        .ecus
        .iter()
        .find(|ecu| ecu.name == "A")
        .expect("ECU A")
        .id;
    let back_b = back
        .comm
        .ecus
        .iter()
        .find(|ecu| ecu.name == "B")
        .expect("ECU B")
        .id;
    assert!(back.comm.pdu_senders(back_pdu).contains(&back_a));
    assert!(back.comm.pdu_receivers(back_pdu).contains(&back_b));
    assert!(
        back.comm.soad_diagnostics().is_empty(),
        "{:?}",
        back.comm.soad_diagnostics()
    );
}

#[tokio::test]
async fn an_ecu_extract_can_be_exported_through_the_api() {
    let app = app();
    let (_, sample) = call(&app, Method::POST, "/api/sample", Value::Null).await;
    let ecu = sample["comm"]["ecus"]
        .as_array()
        .expect("ecus")
        .iter()
        .find(|ecu| ecu["name"] == "EngineControl")
        .expect("EngineControl")["id"]
        .as_u64()
        .expect("id");
    let (status, file) = call(
        &app,
        Method::POST,
        "/api/matrix/save-ecu",
        json!({ "ecu": ecu }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{file}");
    assert!(file["filename"].as_str().unwrap_or("").contains("Extract"));
    let content = file["content"].as_str().expect("ECU Extract ARXML");
    assert!(content.contains("EngineControl"));
    assert!(
        !content.contains("DoorLayout"),
        "the body CAN frame is out of scope"
    );
    assert_eq!(
        crate::export::check_references(content),
        Vec::<String>::new()
    );
}

#[tokio::test]
async fn a_project_can_be_saved_and_reopened_through_the_api() {
    let app = app();
    let (status, sample) = call(&app, Method::POST, "/api/sample", Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{sample}");

    let (status, _) = call(
        &app,
        Method::POST,
        "/api/rules",
        json!({
            "rules": {
                "grouping": "PerFrame",
                "naming": "KeepSignalName",
                "type_mapping": "Conservative",
                "package": "/ApplicationDataTypes",
                "interface_prefix": "Proj",
                "skip_duplicate_signals": true,
                "excluded_pdus": []
            }
        }),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, generated) = call(&app, Method::POST, "/api/generate", Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{generated}");
    let interfaces = generated["model"]["interfaces"]
        .as_array()
        .expect("interfaces")
        .len();
    assert!(interfaces > 0);

    let (status, file) = call(&app, Method::POST, "/api/project/save", Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{file}");
    let filename = file["filename"].as_str().expect("project filename");
    assert!(filename.ends_with(".raproj"), "{filename}");
    let content = file["content"].as_str().expect("project content");
    assert!(
        content.contains(&format!(
            "\"format_version\": {}",
            crate::project::FORMAT_VERSION
        )),
        "{content}"
    );
    assert!(content.contains("\"domains\""), "{content}");
    assert!(
        content.contains("\"interface_prefix\": \"Proj\""),
        "{content}"
    );

    // Replace the live project, then open the saved file over it.
    let (status, _) = call(&app, Method::POST, "/api/sample", Value::Null).await;
    assert_eq!(status, StatusCode::OK);
    let (status, opened) = call(
        &app,
        Method::POST,
        "/api/project/open",
        json!({ "file_name": filename, "text": content }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{opened}");
    assert_eq!(opened["rules"]["interface_prefix"], "Proj");
    assert_eq!(
        opened["model"]["interfaces"]
            .as_array()
            .expect("interfaces after open")
            .len(),
        interfaces
    );
    assert_eq!(opened["can_undo"], false);
    assert_eq!(opened["can_redo"], false);

    let (status, _) = call(
        &app,
        Method::POST,
        "/api/project/open",
        json!({ "file_name": "bad.raproj", "text": "{" }),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn a_flexray_matrix_is_written_as_arxml() {
    let app = app();
    let (status, network) = call(
        &app,
        Method::POST,
        "/api/matrix/create",
        json!({
            "kind": "Network",
            "edit": {
                "name": "FlexBus",
                "medium": "FlexRay",
                "cluster": "FlexRay, 10000000 bit/s",
                "flexray_cluster": {
                    "bit_rate": 10000000,
                    "cycle_length_us": 5000,
                    "static_slot_count": 32,
                    "static_slot_length_us": 105,
                    "mini_slot_count": 100,
                    "mini_slot_length_us": 15,
                    "symbol_window_us": 40,
                    "nit_us": 100,
                    "payload_length_static": 32,
                    "channels": "Ab",
                    "coldstart_attempts": 2,
                    "cycle_count_max": 63
                }
            }
        }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{network}");
    let network_id = network["id"].as_u64().expect("network id");
    let (status, ecu) = call(
        &app,
        Method::POST,
        "/api/matrix/create",
        json!({
            "kind": "Ecu",
            "edit": {"name": "FlexEcu", "networks": [network_id]}
        }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{ecu}");
    let ecu_id = ecu["id"].as_u64().expect("ecu id");

    let (status, frame) = call(
        &app,
        Method::POST,
        "/api/matrix/create",
        json!({
            "kind": "Frame",
            "edit": {
                "name": "FlexFrame",
                "network": network_id,
                "length": 64,
                "senders": [ecu_id],
                "flexray_frame": {
                    "slot_id": 10,
                    "base_cycle": 0,
                    "cycle_repetition": 2,
                    "channel": "Ab",
                    "payload_preamble": false,
                    "message_id": null
                }
            }
        }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{frame}");
    let frame_id = frame["id"].as_u64().expect("frame id");

    let (status, pdu) = call(
        &app,
        Method::POST,
        "/api/matrix/create",
        json!({"kind": "Pdu", "edit": {
            "name": "FlexPdu", "length": 16, "sender": ecu_id
        }}),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{pdu}");
    let pdu_id = pdu["id"].as_u64().expect("pdu id");
    let (status, pdu2) = call(
        &app,
        Method::POST,
        "/api/matrix/create",
        json!({"kind": "Pdu", "edit": {
            "name": "FlexPdu2", "length": 16, "sender": ecu_id
        }}),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{pdu2}");
    let pdu2_id = pdu2["id"].as_u64().expect("second pdu id");

    let (status, updated) = call(
        &app,
        Method::POST,
        "/api/matrix/update",
        json!({
            "kind": "Frame",
            "id": frame_id,
            "edit": {
                "frame_pdus": [
                    {"pdu": pdu_id, "start_position": 0, "byte_order": "LeastSignificantFirst"},
                    {"pdu": pdu2_id, "start_position": 128, "byte_order": "LeastSignificantFirst"}
                ]
            }
        }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{updated}");
    assert_eq!(
        updated["comm"]["frames"][0]["pdus"]
            .as_array()
            .expect("frame PDU mappings")
            .len(),
        2,
        "{updated}"
    );
    for (name, pdu_id) in [("FlexSignal", pdu_id), ("FlexSignal2", pdu2_id)] {
        let (status, _) = call(
            &app,
            Method::POST,
            "/api/matrix/create",
            json!({"kind": "Signal", "edit": {
                "name": name, "pdu": pdu_id, "start_bit": 0,
                "length": 16, "factor": 1, "offset": 0
            }}),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
    }

    // A second frame in the dynamic segment: slot 100 is above the cluster's
    // 60 static slots, so FIBEX must emit a dynamic frame triggering.
    let (status, pdu3) = call(
        &app,
        Method::POST,
        "/api/matrix/create",
        json!({"kind": "Pdu", "edit": {
            "name": "FlexPduDyn", "length": 32, "sender": ecu_id
        }}),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{pdu3}");
    let pdu3_id = pdu3["id"].as_u64().expect("dynamic pdu id");
    let (status, dynamic_frame) = call(
        &app,
        Method::POST,
        "/api/matrix/create",
        json!({
            "kind": "Frame",
            "edit": {
                "name": "FlexFrameDyn",
                "network": network_id,
                "length": 32,
                "senders": [ecu_id],
                "flexray_frame": {
                    "slot_id": 100,
                    "base_cycle": 0,
                    "cycle_repetition": 1,
                    "channel": "A",
                    "payload_preamble": false,
                    "message_id": 7
                },
                "frame_pdus": [
                    {"pdu": pdu3_id, "start_position": 0, "byte_order": "LeastSignificantFirst"}
                ]
            }
        }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{dynamic_frame}");
    let (status, _) = call(
        &app,
        Method::POST,
        "/api/matrix/create",
        json!({"kind": "Signal", "edit": {
            "name": "FlexSignalDyn", "pdu": pdu3_id, "start_bit": 0,
            "length": 16, "factor": 1, "offset": 0
        }}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    let (status, file) = call(&app, Method::POST, "/api/matrix/save", Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{file}");
    let content = file["content"].as_str().expect("matrix ARXML");
    assert!(!content.is_empty(), "{file}");
    assert!(
        !file["report"]["lines"]
            .as_array()
            .expect("report lines")
            .iter()
            .any(|line| line["kind"] == "Blocked"),
        "{file}"
    );
    assert!(content.contains("<FLEXRAY-CLUSTER>"), "{content}");
    assert!(content.contains("<FLEXRAY-FRAME>"), "{content}");
    assert!(content.contains("<SLOT-ID>10</SLOT-ID>"), "{content}");
    assert!(content.contains("<SLOT-ID>100</SLOT-ID>"), "{content}");
    assert_eq!(
        content.matches("<PDU-TO-FRAME-MAPPING>").count(),
        3,
        "{content}"
    );
    assert!(content.contains("FlexPdu2"), "{content}");
    assert!(
        content.contains("<FLEXRAY-COMMUNICATION-CONTROLLER>"),
        "{content}"
    );
    assert!(
        content.contains("<FLEXRAY-COMMUNICATION-CONNECTOR>"),
        "{content}"
    );

    let (status, fibex) = call(
        &app,
        Method::POST,
        "/api/export-fibex",
        json!({"network": network_id}),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{fibex}");
    assert!(
        fibex["filename"]
            .as_str()
            .is_some_and(|name| name.ends_with(".xml")),
        "{fibex}"
    );
    let fibex = fibex["content"].as_str().expect("FIBEX");
    assert!(fibex.contains("<fx:FIBEX VERSION=\"3.1.0\""), "{fibex}");
    assert!(fibex.contains("<fx:CLUSTER"), "{fibex}");
    assert!(fibex.contains("<fx:ECUS>"), "{fibex}");
    assert!(fibex.contains("<fx:CONTROLLER"), "{fibex}");
    assert!(fibex.contains("<fx:OUTPUT-PORT"), "{fibex}");
    assert!(
        fibex.contains("<ho:SHORT-NAME>FlexFrame</ho:SHORT-NAME>"),
        "{fibex}"
    );
    assert!(fibex.contains("<fx:PDU ID=\"Pdu_FlexPdu\">"), "{fibex}");
    assert!(fibex.contains("<fx:PDU ID=\"Pdu_FlexPdu2\">"), "{fibex}");
    assert!(
        fibex.contains("<fx:SIGNAL ID=\"Signal_FlexSignal\">"),
        "{fibex}"
    );
    assert!(
        fibex.contains("<fx:SIGNAL ID=\"Signal_FlexSignal2\">"),
        "{fibex}"
    );
    assert!(fibex.contains("FlexFrameDyn"), "{fibex}");
    assert!(
        fibex.contains("<fx:ABSOLUTELY-SCHEDULED-TIMING>"),
        "{fibex}"
    );
    assert!(fibex.contains("<fx:SLOT-ID>100</fx:SLOT-ID>"), "{fibex}");
    roxmltree::Document::parse(fibex).expect("FIBEX must be well-formed XML");

    let (status, state) = call(
        &app,
        Method::POST,
        "/api/schema",
        json!({"schema": "r4-3-1"}),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{state}");
    let (status, arxml) = call(&app, Method::POST, "/api/matrix/save", Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{arxml}");
    let content = arxml["content"].as_str().expect("AUTOSAR 4.3.1 matrix");
    assert!(content.contains("AUTOSAR_00044.xsd"), "{content}");
    assert!(
        content.contains("<CHANNEL-NAME>CHANNEL-A</CHANNEL-NAME>"),
        "{content}"
    );
    assert!(
        content.contains("<CHANNEL-NAME>CHANNEL-B</CHANNEL-NAME>"),
        "{content}"
    );

    // The written matrix has to read back as the same FlexRay cluster, frame
    // schedule and ECU membership; a one-way writer is not enough for a
    // round trip through a supplier file.
    let data = BASE64.encode(content);
    let (status, read) = call(
        &app,
        Method::POST,
        "/api/import",
        json!({"files": [{"name": "roundtrip.arxml", "data": data}]}),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{read}");
    assert_eq!(read["counts"]["networks"], 1, "{read}");
    assert_eq!(read["counts"]["frames"], 2, "{read}");
    let network = &read["comm"]["networks"][0];
    assert_eq!(network["medium"], "FlexRay", "{network}");
    assert_eq!(network["flexray"]["bit_rate"], 10000000, "{network}");
    assert_eq!(network["flexray"]["cycle_length_us"], 5000, "{network}");
    assert_eq!(network["flexray"]["static_slot_count"], 32, "{network}");
    assert_eq!(
        network["flexray"]["static_slot_length_us"], 105,
        "{network}"
    );
    assert_eq!(network["flexray"]["mini_slot_count"], 100, "{network}");
    assert_eq!(network["flexray"]["mini_slot_length_us"], 15, "{network}");
    assert_eq!(network["flexray"]["symbol_window_us"], 40, "{network}");
    assert_eq!(network["flexray"]["nit_us"], 100, "{network}");
    assert_eq!(network["flexray"]["payload_length_static"], 32, "{network}");
    assert_eq!(network["flexray"]["channels"], "Ab", "{network}");
    let frame = read["comm"]["frames"]
        .as_array()
        .expect("frames")
        .iter()
        .find(|frame| frame["name"] == "FlexFrame")
        .expect("the FlexRay frame");
    assert_eq!(frame["length"], 64, "{frame}");
    assert_eq!(frame["flexray"]["slot_id"], 10, "{frame}");
    assert_eq!(frame["flexray"]["base_cycle"], 0, "{frame}");
    assert_eq!(frame["flexray"]["cycle_repetition"], 2, "{frame}");
    assert_eq!(frame["flexray"]["channel"], "Ab", "{frame}");
    assert_eq!(frame["network"], 0, "{frame}");
    let ecu = read["comm"]["ecus"]
        .as_array()
        .expect("ecus")
        .iter()
        .find(|ecu| ecu["name"] == "FlexEcu")
        .expect("the FlexRay ECU");
    assert_eq!(ecu["networks"], json!([0]), "{ecu}");

    // A second frame in static slot 10 overlaps FlexFrame in cycle 0 on channel
    // A. The schedule check is cross-frame, so the editor accepts the frame but
    // both writers must refuse the file and name the conflict.
    let (status, clash) = call(
        &app,
        Method::POST,
        "/api/matrix/create",
        json!({
            "kind": "Frame",
            "edit": {
                "name": "FlexFrameClash",
                "network": 0,
                "length": 64,
                "flexray_frame": {
                    "slot_id": 10,
                    "base_cycle": 0,
                    "cycle_repetition": 1,
                    "channel": "A",
                    "payload_preamble": false,
                    "message_id": null
                }
            }
        }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{clash}");
    let (status, validated) = call(&app, Method::POST, "/api/validate", Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{validated}");
    assert!(
        validated["diagnostics"]
            .as_array()
            .expect("diagnostics")
            .iter()
            .any(|row| row["code"] == "RXA-2106" && row["severity"] == "Error"),
        "{validated}"
    );
    let (status, blocked) = call(&app, Method::POST, "/api/matrix/save", Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{blocked}");
    assert_eq!(blocked["content"], "", "{blocked}");
    assert!(
        blocked["report"]["lines"]
            .as_array()
            .expect("report lines")
            .iter()
            .any(|line| line["kind"] == "Blocked" && line["code"] == "RXA-2106"),
        "{blocked}"
    );
    let (status, blocked) = call(
        &app,
        Method::POST,
        "/api/export-fibex",
        json!({"network": 0}),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{blocked}");
    assert_eq!(blocked["content"], "", "{blocked}");
    assert!(
        blocked["report"]["lines"]
            .as_array()
            .expect("report lines")
            .iter()
            .any(|line| line["kind"] == "Blocked" && line["code"] == "RXA-2106"),
        "{blocked}"
    );
}

#[tokio::test]
async fn a_gateway_signal_mapping_can_be_saved_through_the_api() {
    let app = app();
    let (status, sample) = call(&app, Method::POST, "/api/sample", Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{sample}");
    let route = &sample["comm"]["gateway_routes"][0];
    let source_pdu = route["source_pdu"].as_u64().expect("source PDU");
    let target_pdu = route["target_pdu"].as_u64().expect("target PDU");
    let signals = sample["comm"]["signals"].as_array().expect("signals");
    let source_signal = signals
        .iter()
        .find(|signal| signal["pdu"].as_u64() == Some(source_pdu))
        .expect("source signal")["id"]
        .as_u64()
        .expect("source signal id");
    let target_signal = signals
        .iter()
        .find(|signal| signal["pdu"].as_u64() == Some(target_pdu))
        .expect("target signal")["id"]
        .as_u64()
        .expect("target signal id");

    let (status, state) = call(
        &app,
        Method::POST,
        "/api/gateway",
        json!({
            "id": route["id"],
            "gateway": route["gateway"],
            "source_network": route["source_network"],
            "source_pdu": route["source_pdu"],
            "target_network": route["target_network"],
            "target_pdu": route["target_pdu"],
            "signal_mappings": [{
                "source": source_signal,
                "target": target_signal,
                "factor": 0.5,
                "offset": 1.0
            }]
        }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{state}");
    let saved = &state["project"]["comm"]["gateway_routes"][0]["signal_mappings"][0];
    assert_eq!(saved["source"], source_signal);
    assert_eq!(saved["target"], target_signal);
    assert_eq!(saved["factor"], 0.5);
    assert_eq!(saved["offset"], 1.0);
}

#[tokio::test]
async fn a_supplier_change_can_be_merged_field_by_field_through_the_api() {
    let app = app();
    let (status, _) = call(&app, Method::POST, "/api/sample", Value::Null).await;
    assert_eq!(status, StatusCode::OK);
    let (status, matrix) = call(&app, Method::POST, "/api/matrix/save", Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{matrix}");
    let content = matrix["content"].as_str().expect("matrix ARXML");
    let old = "02:00:00:00:00:03";
    let new = "02:00:00:00:00:0C";
    assert!(
        content.contains(old),
        "the sample writes its MACs: {content}"
    );
    let supplier = content.replace(old, new);
    let files = json!([{ "name": "supplier.arxml", "data": BASE64.encode(&supplier) }]);

    let (status, diff) = call(
        &app,
        Method::POST,
        "/api/import/compare",
        json!({ "files": files }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{diff}");
    let row = diff["rows"]
        .as_array()
        .expect("rows")
        .iter()
        .find(|row| {
            row["kind"] == "ECU"
                && row["fields"].as_array().is_some_and(|fields| {
                    fields
                        .iter()
                        .any(|field| field["label"] == "MAC" && field["after"] == new)
                })
        })
        .expect("the changed ECU is a field diff")
        .clone();
    assert_eq!(row["status"], "Changed", "{row}");
    let name = row["name"].as_str().expect("ECU name").to_string();
    let mac = row["fields"]
        .as_array()
        .expect("fields")
        .iter()
        .find(|field| field["label"] == "MAC")
        .expect("the MAC field");
    assert_eq!(mac["before"], old, "{mac}");
    assert_eq!(mac["mergeable"], true, "{mac}");

    let (status, state) = call(
        &app,
        Method::POST,
        "/api/import/merge",
        json!({
            "files": files,
            "rows": [{ "kind": "ECU", "name": name, "fields": ["MAC"] }]
        }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{state}");
    let ecu = state["comm"]["ecus"]
        .as_array()
        .expect("ecus")
        .iter()
        .find(|ecu| ecu["name"] == name)
        .expect("the merged ECU");
    assert_eq!(ecu["ethernet_mac"], new, "{ecu}");
}

#[tokio::test]
async fn the_schema_release_can_be_switched_for_matrix_and_interface_exports() {
    let app = app();
    let (status, _) = call(&app, Method::POST, "/api/sample", Value::Null).await;
    assert_eq!(status, StatusCode::OK);

    let (status, state) = call(
        &app,
        Method::POST,
        "/api/schema",
        json!({ "schema": "r23-11" }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{state}");
    assert_eq!(state["schema"], "r23-11");

    let (status, matrix) = call(&app, Method::POST, "/api/matrix/save", Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{matrix}");
    assert!(
        matrix["content"]
            .as_str()
            .expect("matrix ARXML")
            .contains("AUTOSAR_00052.xsd"),
        "{}",
        matrix["content"]
    );

    let (status, export) = call(&app, Method::POST, "/api/export", Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{export}");
    assert!(
        export["content"]
            .as_str()
            .expect("interface ARXML")
            .contains("AUTOSAR_00052.xsd"),
        "{}",
        export["content"]
    );

    let (status, state) = call(
        &app,
        Method::POST,
        "/api/schema",
        json!({ "schema": "r4-3-1" }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{state}");
    assert_eq!(state["schema"], "r4-3-1");
    let (status, matrix) = call(&app, Method::POST, "/api/matrix/save", Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{matrix}");
    assert!(
        matrix["content"]
            .as_str()
            .expect("matrix ARXML")
            .contains("AUTOSAR_00044.xsd"),
        "{}",
        matrix["content"]
    );

    let (status, state) = call(
        &app,
        Method::POST,
        "/api/schema",
        json!({ "schema": "r21-11" }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{state}");
    assert_eq!(state["schema"], "r21-11");
}

#[tokio::test]
async fn an_ecu_dbc_can_be_exported_through_the_api() {
    let app = app();
    let (_, sample) = call(&app, Method::POST, "/api/sample", Value::Null).await;
    let ecu = sample["comm"]["ecus"]
        .as_array()
        .expect("ecus")
        .iter()
        .find(|ecu| ecu["name"] == "EngineControl")
        .expect("EngineControl")["id"]
        .as_u64()
        .expect("id");
    let (status, file) = call(
        &app,
        Method::POST,
        "/api/export-dbc-ecu",
        json!({ "ecu": ecu, "network": 0 }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{file}");
    assert!(
        file["filename"]
            .as_str()
            .unwrap_or("")
            .contains("EngineControl")
    );
    let content = file["content"].as_str().expect("DBC");
    assert!(content.contains("BO_ 416"));
    assert!(content.contains("EngineStatus"));
}
