//! Reading FlexRay clusters, schedules and ECU attachment.

use super::*;
use crate::model::{EcuId, FlexRayChannels, FrameId, NetworkId};

/// The shape Vector AUTOSAR Explorer writes: the triggerings live inside the
/// physical channels, cycle multiplexing uses the symbolic spelling, and the
/// ECU attachment is stated by the channel's `COMM-CONNECTORS`.
const FLEXRAY: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<AUTOSAR xmlns="http://autosar.org/schema/r4.0" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" xsi:schemaLocation="http://autosar.org/schema/r4.0 AUTOSAR_00044.xsd">
  <AR-PACKAGES>
    <AR-PACKAGE><SHORT-NAME>New_FlexrayCluster</SHORT-NAME><ELEMENTS>
      <FLEXRAY-CLUSTER><SHORT-NAME>RefCluster</SHORT-NAME>
        <FLEXRAY-CLUSTER-VARIANTS><FLEXRAY-CLUSTER-CONDITIONAL>
          <BAUDRATE>10000000</BAUDRATE>
          <PHYSICAL-CHANNELS>
            <FLEXRAY-PHYSICAL-CHANNEL><SHORT-NAME>FlexrayChannelA</SHORT-NAME>
              <COMM-CONNECTORS>
                <COMMUNICATION-CONNECTOR-REF-CONDITIONAL><COMMUNICATION-CONNECTOR-REF DEST="FLEXRAY-COMMUNICATION-CONNECTOR">/ECU_INSTANCES/RefSender/ConnA</COMMUNICATION-CONNECTOR-REF></COMMUNICATION-CONNECTOR-REF-CONDITIONAL>
                <COMMUNICATION-CONNECTOR-REF-CONDITIONAL><COMMUNICATION-CONNECTOR-REF DEST="FLEXRAY-COMMUNICATION-CONNECTOR">/ECU_INSTANCES/RefReceiver/ConnA</COMMUNICATION-CONNECTOR-REF></COMMUNICATION-CONNECTOR-REF-CONDITIONAL>
              </COMM-CONNECTORS>
              <FRAME-TRIGGERINGS>
                <FLEXRAY-FRAME-TRIGGERING><SHORT-NAME>FT_A</SHORT-NAME>
                  <FRAME-REF DEST="FLEXRAY-FRAME">/FRAME/RefFrame</FRAME-REF>
                  <ABSOLUTELY-SCHEDULED-TIMINGS><FLEXRAY-ABSOLUTELY-SCHEDULED-TIMING>
                    <COMMUNICATION-CYCLE><CYCLE-REPETITION>
                      <BASE-CYCLE>2</BASE-CYCLE><CYCLE-REPETITION>CYCLE-REPETITION-4</CYCLE-REPETITION>
                    </CYCLE-REPETITION></COMMUNICATION-CYCLE>
                    <SLOT-ID>10</SLOT-ID>
                  </FLEXRAY-ABSOLUTELY-SCHEDULED-TIMING></ABSOLUTELY-SCHEDULED-TIMINGS>
                </FLEXRAY-FRAME-TRIGGERING>
              </FRAME-TRIGGERINGS>
              <CHANNEL-NAME>CHANNEL-A</CHANNEL-NAME>
            </FLEXRAY-PHYSICAL-CHANNEL>
            <FLEXRAY-PHYSICAL-CHANNEL><SHORT-NAME>FlexrayChannelB</SHORT-NAME>
              <FRAME-TRIGGERINGS>
                <FLEXRAY-FRAME-TRIGGERING><SHORT-NAME>FT_B</SHORT-NAME>
                  <FRAME-REF DEST="FLEXRAY-FRAME">/FRAME/RefFrame</FRAME-REF>
                  <ABSOLUTELY-SCHEDULED-TIMINGS><FLEXRAY-ABSOLUTELY-SCHEDULED-TIMING>
                    <COMMUNICATION-CYCLE><CYCLE-REPETITION>
                      <BASE-CYCLE>2</BASE-CYCLE><CYCLE-REPETITION>CYCLE-REPETITION-4</CYCLE-REPETITION>
                    </CYCLE-REPETITION></COMMUNICATION-CYCLE>
                    <SLOT-ID>10</SLOT-ID>
                  </FLEXRAY-ABSOLUTELY-SCHEDULED-TIMING></ABSOLUTELY-SCHEDULED-TIMINGS>
                </FLEXRAY-FRAME-TRIGGERING>
              </FRAME-TRIGGERINGS>
              <CHANNEL-NAME>CHANNEL-B</CHANNEL-NAME>
            </FLEXRAY-PHYSICAL-CHANNEL>
          </PHYSICAL-CHANNELS>
          <PROTOCOL-NAME>Flexray</PROTOCOL-NAME>
          <CYCLE>0.005</CYCLE>
          <CYCLE-COUNT-MAX>63</CYCLE-COUNT-MAX>
          <COLD-START-ATTEMPTS>8</COLD-START-ATTEMPTS>
          <MACRO-PER-CYCLE>5000</MACRO-PER-CYCLE>
          <MACROTICK-DURATION>1E-06</MACROTICK-DURATION>
          <MINISLOT-DURATION>10</MINISLOT-DURATION>
          <NETWORK-IDLE-TIME>44</NETWORK-IDLE-TIME>
          <NUMBER-OF-MINISLOTS>129</NUMBER-OF-MINISLOTS>
          <NUMBER-OF-STATIC-SLOTS>60</NUMBER-OF-STATIC-SLOTS>
          <PAYLOAD-LENGTH-STATIC>16</PAYLOAD-LENGTH-STATIC>
          <STATIC-SLOT-DURATION>61</STATIC-SLOT-DURATION>
          <SYMBOL-WINDOW>4</SYMBOL-WINDOW>
        </FLEXRAY-CLUSTER-CONDITIONAL></FLEXRAY-CLUSTER-VARIANTS>
      </FLEXRAY-CLUSTER>
    </ELEMENTS></AR-PACKAGE>
    <AR-PACKAGE><SHORT-NAME>FRAME</SHORT-NAME><ELEMENTS>
      <FLEXRAY-FRAME><SHORT-NAME>RefFrame</SHORT-NAME><FRAME-LENGTH>32</FRAME-LENGTH>
        <PDU-TO-FRAME-MAPPINGS><PDU-TO-FRAME-MAPPING><SHORT-NAME>PF</SHORT-NAME>
          <PDU-REF DEST="I-SIGNAL-I-PDU">/PDUS/RefPdu</PDU-REF>
        </PDU-TO-FRAME-MAPPING></PDU-TO-FRAME-MAPPINGS>
      </FLEXRAY-FRAME>
    </ELEMENTS></AR-PACKAGE>
    <AR-PACKAGE><SHORT-NAME>PDUS</SHORT-NAME><ELEMENTS>
      <I-SIGNAL-I-PDU><SHORT-NAME>RefPdu</SHORT-NAME><LENGTH>16</LENGTH>
        <I-SIGNAL-TO-PDU-MAPPINGS><I-SIGNAL-TO-I-PDU-MAPPING><SHORT-NAME>M</SHORT-NAME>
          <I-SIGNAL-REF DEST="I-SIGNAL">/ISignal/RefSignal</I-SIGNAL-REF>
          <START-POSITION>0</START-POSITION>
        </I-SIGNAL-TO-I-PDU-MAPPING></I-SIGNAL-TO-PDU-MAPPINGS>
      </I-SIGNAL-I-PDU>
      <I-SIGNAL-I-PDU-GROUP><SHORT-NAME>G_Tx</SHORT-NAME><COMMUNICATION-DIRECTION>OUT</COMMUNICATION-DIRECTION>
        <I-SIGNAL-I-PDUS><I-SIGNAL-I-PDU-REF-CONDITIONAL><I-SIGNAL-I-PDU-REF DEST="I-SIGNAL-I-PDU">/PDUS/RefPdu</I-SIGNAL-I-PDU-REF></I-SIGNAL-I-PDU-REF-CONDITIONAL></I-SIGNAL-I-PDUS>
      </I-SIGNAL-I-PDU-GROUP>
      <I-SIGNAL-I-PDU-GROUP><SHORT-NAME>G_Rx</SHORT-NAME><COMMUNICATION-DIRECTION>IN</COMMUNICATION-DIRECTION>
        <I-SIGNAL-I-PDUS><I-SIGNAL-I-PDU-REF-CONDITIONAL><I-SIGNAL-I-PDU-REF DEST="I-SIGNAL-I-PDU">/PDUS/RefPdu</I-SIGNAL-I-PDU-REF></I-SIGNAL-I-PDU-REF-CONDITIONAL></I-SIGNAL-I-PDUS>
      </I-SIGNAL-I-PDU-GROUP>
    </ELEMENTS></AR-PACKAGE>
    <AR-PACKAGE><SHORT-NAME>ISignal</SHORT-NAME><ELEMENTS>
      <I-SIGNAL><SHORT-NAME>RefSignal</SHORT-NAME><LENGTH>16</LENGTH></I-SIGNAL>
    </ELEMENTS></AR-PACKAGE>
    <AR-PACKAGE><SHORT-NAME>ECU_INSTANCES</SHORT-NAME><ELEMENTS>
      <ECU-INSTANCE><SHORT-NAME>RefSender</SHORT-NAME>
        <ASSOCIATED-COM-I-PDU-GROUP-REFS><ASSOCIATED-COM-I-PDU-GROUP-REF DEST="I-SIGNAL-I-PDU-GROUP">/PDUS/G_Tx</ASSOCIATED-COM-I-PDU-GROUP-REF></ASSOCIATED-COM-I-PDU-GROUP-REFS>
        <CONNECTORS><FLEXRAY-COMMUNICATION-CONNECTOR><SHORT-NAME>ConnA</SHORT-NAME>
          <ECU-COMM-PORT-INSTANCES><FRAME-PORT><SHORT-NAME>FP_Tx</SHORT-NAME><COMMUNICATION-DIRECTION>OUT</COMMUNICATION-DIRECTION></FRAME-PORT></ECU-COMM-PORT-INSTANCES>
        </FLEXRAY-COMMUNICATION-CONNECTOR></CONNECTORS>
      </ECU-INSTANCE>
      <ECU-INSTANCE><SHORT-NAME>RefReceiver</SHORT-NAME>
        <ASSOCIATED-COM-I-PDU-GROUP-REFS><ASSOCIATED-COM-I-PDU-GROUP-REF DEST="I-SIGNAL-I-PDU-GROUP">/PDUS/G_Rx</ASSOCIATED-COM-I-PDU-GROUP-REF></ASSOCIATED-COM-I-PDU-GROUP-REFS>
        <CONNECTORS><FLEXRAY-COMMUNICATION-CONNECTOR><SHORT-NAME>ConnA</SHORT-NAME>
          <ECU-COMM-PORT-INSTANCES><FRAME-PORT><SHORT-NAME>FP_Rx</SHORT-NAME><COMMUNICATION-DIRECTION>IN</COMMUNICATION-DIRECTION></FRAME-PORT></ECU-COMM-PORT-INSTANCES>
        </FLEXRAY-COMMUNICATION-CONNECTOR></CONNECTORS>
      </ECU-INSTANCE>
    </ELEMENTS></AR-PACKAGE>
  </AR-PACKAGES>
</AUTOSAR>
"#;

#[test]
fn a_flexray_cluster_is_read_with_its_timing() {
    let import = read(FLEXRAY);
    let comm = &import.comm;
    assert_eq!(comm.networks.len(), 1, "{:?}", codes(&import));
    let network = &comm.networks[0];
    assert_eq!(network.name, "RefCluster");
    assert_eq!(network.medium, "FlexRay");
    let cluster = network.flexray.as_ref().expect("the cluster timing");
    assert_eq!(cluster.bit_rate, 10_000_000);
    assert_eq!(cluster.cycle_length_us, 5000);
    assert_eq!(cluster.static_slot_count, 60);
    // AUTOSAR states the durations in macroticks; one macrotick is 1 µs here.
    assert_eq!(cluster.static_slot_length_us, 61);
    assert_eq!(cluster.mini_slot_count, 129);
    assert_eq!(cluster.mini_slot_length_us, 10);
    assert_eq!(cluster.symbol_window_us, 4);
    assert_eq!(cluster.nit_us, 44);
    assert_eq!(cluster.payload_length_static, 16);
    assert_eq!(cluster.coldstart_attempts, 8);
    assert_eq!(cluster.cycle_count_max, 63);
    assert_eq!(
        cluster.channels,
        FlexRayChannels::Ab,
        "both physical channels carry the cluster"
    );
}

#[test]
fn a_flexray_frame_reads_its_slot_and_cycle_multiplexing() {
    let import = read(FLEXRAY);
    let comm = &import.comm;
    assert_eq!(comm.frames.len(), 1, "{:?}", codes(&import));
    let frame = &comm.frames[0];
    assert_eq!(frame.name, "RefFrame");
    assert_eq!(frame.length, 32);
    assert_eq!(frame.network, NetworkId(0));
    let schedule = frame.flexray.as_ref().expect("the FlexRay schedule");
    assert_eq!(schedule.slot_id, 10);
    assert_eq!(schedule.base_cycle, 2);
    assert_eq!(
        schedule.cycle_repetition, 4,
        "CYCLE-REPETITION-4 means every fourth cycle"
    );
    assert_eq!(
        schedule.channel,
        FlexRayChannels::Ab,
        "the same frame triggered on A and B is one A/B frame"
    );
    assert_eq!(
        comm.pdu_frame(comm.pdus[0].id),
        Some(FrameId(0)),
        "the PDU is mapped to the frame"
    );
    let name_of = |id: EcuId| comm.ecu(id).map(|ecu| ecu.name.clone()).unwrap_or_default();
    assert_eq!(
        comm.pdu_relation_receivers(comm.pdus[0].id)
            .into_iter()
            .map(name_of)
            .collect::<Vec<_>>(),
        vec!["RefReceiver".to_string()],
        "the IN PDU group names the receiver"
    );
    assert_eq!(
        comm.pdu_relation_senders(comm.pdus[0].id)
            .into_iter()
            .map(name_of)
            .collect::<Vec<_>>(),
        vec!["RefSender".to_string()],
        "the OUT PDU group names the sender"
    );
}

#[test]
fn the_physically_attached_ecus_join_the_flexray_network() {
    let import = read(FLEXRAY);
    let comm = &import.comm;
    assert_eq!(comm.ecus.len(), 2);
    for ecu in &comm.ecus {
        assert_eq!(
            comm.networks_of_ecu(ecu.id),
            vec![NetworkId(0)],
            "{} is attached through the channel COMM-CONNECTORS",
            ecu.name
        );
    }
    assert!(
        !import
            .diagnostics
            .iter()
            .any(|d| d.severity != Severity::Info),
        "a complete FlexRay matrix must read without warnings: {:?}",
        codes(&import)
    );
}
