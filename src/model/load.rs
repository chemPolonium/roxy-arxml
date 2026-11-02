//! First-order network traffic estimates from the matrix's frame lengths and
//! cycle times.
//!
//! This is a payload estimate, not a certified bus-load measurement: CAN frame
//! overhead, bit stuffing, arbitration phases, gateway forwarding and retries
//! are not included. It is still enough to spot a network whose periodic payload
//! already exceeds the link, or one whose cycle times make the load worth a
//! closer CANoe/CANalyzer measurement.

use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum TrafficStatus {
    Ok,
    High,
    Over,
    Unknown,
}

#[derive(Clone, Debug, Serialize)]
pub struct FrameTraffic {
    pub key: Key,
    pub name: String,
    pub length: u32,
    pub cycle_ms: Option<u32>,
    pub periodic: bool,
    pub frames_per_second: f64,
    pub bytes_per_second: f64,
    pub share_percent: Option<f64>,
    /// Wire bits including the protocol overhead this estimator models.
    pub bus_bits: Option<u64>,
    pub bus_share_percent: Option<f64>,
    pub can_id: Option<u32>,
    pub extended: bool,
    pub bus_time_ms: Option<f64>,
}

#[derive(Clone, Debug, Serialize)]
pub struct NetworkTraffic {
    pub key: Key,
    pub name: String,
    pub medium: String,
    pub can_fd: bool,
    pub nominal_rate: Option<u64>,
    pub data_rate: Option<u64>,
    /// Bytes per second the payload can occupy, using the rate named in
    /// `capacity_basis`.
    pub capacity_bytes_per_second: Option<f64>,
    pub capacity_basis: String,
    pub frame_count: usize,
    pub cyclic_frames: usize,
    pub event_frames: usize,
    pub standard_ids: usize,
    pub extended_ids: usize,
    pub longest_frame: Option<String>,
    pub longest_frame_ms: Option<f64>,
    pub payload_bytes_per_second: f64,
    pub utilization_percent: Option<f64>,
    /// Classic CAN/Ethernet bus estimate. CAN FD leaves this empty because the
    /// data-phase bit timing and BRS placement are not modeled.
    pub estimated_bus_load_percent: Option<f64>,
    pub load_basis: String,
    pub status: TrafficStatus,
    pub frames: Vec<FrameTraffic>,
    pub notes: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct GatewayTraffic {
    pub name: String,
    pub networks: Vec<String>,
    pub sent_frames: usize,
    pub received_frames: usize,
}

#[derive(Clone, Debug, Serialize)]
pub struct TrafficReport {
    pub networks: Vec<NetworkTraffic>,
    pub gateways: Vec<GatewayTraffic>,
    pub total_frames: usize,
    pub notes: Vec<String>,
}

pub fn plan_traffic(project: &Project) -> TrafficReport {
    let mut networks = vec![];
    let mut total_frames = 0;
    for network in &project.comm.networks {
        let nominal_rate = parse_rate(&network.cluster);
        let (rate, basis) = if network.medium.eq_ignore_ascii_case("Ethernet") {
            let phy = network
                .physical_layer
                .and_then(EthernetPhysicalLayer::speed_bps);
            (
                phy.or(nominal_rate),
                if phy.is_some() {
                    "PHY rate, PDU payload"
                } else {
                    "cluster rate, PDU payload"
                }
                .to_string(),
            )
        } else if network.can_fd {
            (
                network.data_rate.or(nominal_rate),
                if network.data_rate.is_some() {
                    "data phase, payload".to_string()
                } else {
                    "nominal rate, data phase not stated".to_string()
                },
            )
        } else {
            (nominal_rate, "nominal rate, payload".to_string())
        };
        let capacity = rate.map(|rate| rate as f64 / 8.0);
        let ethernet = network.medium.eq_ignore_ascii_case("Ethernet");
        let bus_rate = if ethernet {
            rate
        } else if network.can_fd {
            None
        } else {
            nominal_rate
        };
        let load_basis = if ethernet {
            "bus load, PDU payload + 38 B Ethernet overhead"
        } else if network.can_fd {
            "payload only; CAN FD data-phase bus timing not modeled"
        } else {
            "bus load, frame bits without stuffing"
        };
        let mut frames = vec![];
        let mut payload = 0.0;
        let mut bus_bits_per_second = 0.0;
        let mut bus_known = true;
        let mut cyclic = 0;
        let mut standard_ids = 0;
        let mut extended_ids = 0;
        let mut longest_frame: Option<String> = None;
        let mut longest_frame_ms: Option<f64> = None;
        for frame in project
            .comm
            .frames
            .iter()
            .filter(|frame| frame.network == network.id)
        {
            let periodic = frame.cycle_ms.is_some_and(|cycle| cycle > 0);
            let frames_per_second = frame
                .cycle_ms
                .filter(|cycle| *cycle > 0)
                .map(|cycle| 1000.0 / f64::from(cycle))
                .unwrap_or(0.0);
            let bytes_per_second = f64::from(frame.length) * frames_per_second;
            if periodic {
                cyclic += 1;
                payload += bytes_per_second;
            }
            let share_percent = capacity
                .filter(|capacity| *capacity > 0.0 && periodic)
                .map(|capacity| bytes_per_second / capacity * 100.0);
            let bus_bits = if ethernet {
                Some((u64::from(frame.length) + 38) * 8)
            } else if network.can_fd {
                None
            } else {
                Some(if frame.extended { 67 } else { 47 } + u64::from(frame.length) * 8)
            };
            if periodic {
                match bus_bits {
                    Some(bits) => bus_bits_per_second += bits as f64 * frames_per_second,
                    None => bus_known = false,
                }
            }
            let bus_share_percent = bus_rate
                .filter(|rate| *rate > 0 && periodic)
                .zip(bus_bits)
                .map(|(rate, bits)| bits as f64 * frames_per_second / rate as f64 * 100.0);
            let bus_time_ms = bus_rate
                .filter(|rate| *rate > 0)
                .zip(bus_bits)
                .map(|(rate, bits)| bits as f64 / rate as f64 * 1000.0);
            if !ethernet {
                if frame.extended {
                    extended_ids += 1;
                } else {
                    standard_ids += 1;
                }
            }
            if let Some(ms) = bus_time_ms
                && longest_frame_ms.is_none_or(|current| ms > current)
            {
                longest_frame_ms = Some(ms);
                longest_frame = Some(frame.name.clone());
            }
            frames.push(FrameTraffic {
                key: Key::new(Kind::Frame, frame.id),
                name: frame.name.clone(),
                length: frame.length,
                cycle_ms: frame.cycle_ms,
                periodic,
                frames_per_second,
                bytes_per_second,
                share_percent,
                bus_bits,
                bus_share_percent,
                can_id: (!ethernet).then_some(frame.can_id),
                extended: frame.extended,
                bus_time_ms,
            });
        }
        frames.sort_by(|left, right| left.name.cmp(&right.name));
        let event = frames.len().saturating_sub(cyclic);
        total_frames += frames.len();
        let utilization = capacity
            .filter(|capacity| *capacity > 0.0 && cyclic > 0)
            .map(|capacity| payload / capacity * 100.0);
        let estimated_bus_load = bus_rate
            .filter(|rate| *rate > 0 && cyclic > 0 && bus_known)
            .map(|rate| bus_bits_per_second / rate as f64 * 100.0);
        let status = match estimated_bus_load.or(utilization) {
            None => TrafficStatus::Unknown,
            Some(value) if value > 100.0 => TrafficStatus::Over,
            Some(value) if value >= 80.0 => TrafficStatus::High,
            Some(_) => TrafficStatus::Ok,
        };
        let mut notes = vec![];
        if capacity.is_none() {
            notes.push(
                "No usable link rate is available, so utilization cannot be estimated.".into(),
            );
        }
        if cyclic == 0 {
            notes.push(
                "No frame states a positive cycle time; event traffic is not part of this periodic estimate."
                    .into(),
            );
        }
        if ethernet {
            notes.push(
                "Ethernet bus load adds 38 B per frame (preamble/SFD, header, FCS, IFG) to the PDU length."
                    .into(),
            );
        } else if network.can_fd {
            notes.push(
                "CAN FD payload uses the data-phase rate; bus load is not modeled because it needs arbitration/data bit timing and BRS placement."
                    .into(),
            );
        } else {
            notes.push(
                "CAN bus load uses 47/67 + 8N bits (standard/extended) including IFS; bit stuffing and retries are not included, so the real load can be higher."
                    .into(),
            );
        }
        networks.push(NetworkTraffic {
            key: Key::new(Kind::Network, network.id),
            name: network.name.clone(),
            medium: network.medium.clone(),
            can_fd: network.can_fd,
            nominal_rate,
            data_rate: network.data_rate,
            capacity_bytes_per_second: capacity,
            capacity_basis: basis,
            frame_count: frames.len(),
            cyclic_frames: cyclic,
            event_frames: event,
            standard_ids,
            extended_ids,
            longest_frame,
            longest_frame_ms,
            payload_bytes_per_second: payload,
            utilization_percent: utilization,
            estimated_bus_load_percent: estimated_bus_load,
            load_basis: load_basis.to_string(),
            status,
            frames,
            notes,
        });
    }
    let mut gateways = vec![];
    for ecu in &project.comm.ecus {
        let ecu_networks = project.comm.networks_of_ecu(ecu.id);
        if ecu_networks.len() < 2 {
            continue;
        }
        let mut sent_frames = 0;
        let mut received_frames = 0;
        for frame in &project.comm.frames {
            if !ecu_networks.contains(&frame.network) {
                continue;
            }
            let senders = project.comm.frame_relation_senders(frame.id);
            if senders.contains(&ecu.id) {
                sent_frames += 1;
            }
            if let Some(pdu) = project.comm.frame_pdu_id(frame.id)
                && project.comm.pdu_receivers(pdu).contains(&ecu.id)
            {
                received_frames += 1;
            }
        }
        if sent_frames + received_frames == 0 {
            continue;
        }
        let mut names: Vec<String> = ecu_networks
            .iter()
            .filter_map(|id| project.comm.network(*id))
            .map(|network| network.name.clone())
            .collect();
        names.sort();
        gateways.push(GatewayTraffic {
            name: ecu.name.clone(),
            networks: names,
            sent_frames,
            received_frames,
        });
    }
    gateways.sort_by(|left, right| left.name.cmp(&right.name));
    TrafficReport {
        networks,
        gateways,
        total_frames,
        notes: vec![
            "This is a first-order traffic estimate, not a certified bus-load measurement.".into(),
            "Classic CAN uses frame bits without stuffing; Ethernet adds 38 B per frame; CAN FD is payload-only because its data-phase timing is not modeled.".into(),
            "Gateway forwarding, retries and bit stuffing are not included. Use CANoe/CANalyzer or a timing model for a release decision.".into(),
        ],
    }
}

/// `CAN, 500000 bit/s`, `CAN FD, 500 kbit/s`, `Ethernet, 100 Mbit/s`.
fn parse_rate(text: &str) -> Option<u64> {
    let tokens: Vec<&str> = text
        .split(|ch: char| ch.is_whitespace() || ch == ',')
        .filter(|token| !token.is_empty())
        .collect();
    for (index, token) in tokens.iter().enumerate() {
        let Some(head) = token.strip_suffix("bit/s") else {
            continue;
        };
        let previous = index
            .checked_sub(1)
            .and_then(|index| tokens.get(index).copied());
        let (text, factor) = if let Some(number) = head.strip_suffix('k') {
            (number, 1_000.0)
        } else if let Some(number) = head.strip_suffix('K') {
            (number, 1_000.0)
        } else if let Some(number) = head.strip_suffix('m') {
            (number, 1_000_000.0)
        } else if let Some(number) = head.strip_suffix('M') {
            (number, 1_000_000.0)
        } else {
            (head, 1.0)
        };
        let Some(text) = (!text.is_empty()).then_some(text).or(previous) else {
            continue;
        };
        if let Ok(value) = text.parse::<f64>()
            && value.is_finite()
            && value > 0.0
        {
            return Some((value * factor) as u64);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mock;

    fn sample() -> Project {
        mock::sample(None)
    }

    #[test]
    fn the_sample_can_network_uses_its_nominal_rate_and_cycle_times() {
        let project = sample();
        let report = plan_traffic(&project);
        let network = report
            .networks
            .iter()
            .find(|network| network.name == "CanPt")
            .expect("CanPt");
        assert_eq!(network.nominal_rate, Some(500_000));
        assert!(network.cyclic_frames > 0);
        assert!(network.payload_bytes_per_second > 0.0);
        let engine = network
            .frames
            .iter()
            .find(|frame| frame.name == "EngineStatus")
            .expect("EngineStatus");
        assert_eq!(engine.cycle_ms, Some(10));
        assert_eq!(engine.frames_per_second, 100.0);
        assert_eq!(engine.bytes_per_second, 800.0);
        let share = engine.share_percent.expect("capacity");
        assert!((share - 1.28).abs() < 1e-9, "{share}");
        assert_eq!(engine.bus_bits, Some(111));
        let bus_share = engine.bus_share_percent.expect("bus rate");
        assert!((bus_share - 2.22).abs() < 1e-9, "{bus_share}");
        assert_eq!(engine.can_id, Some(416));
        assert!(!engine.extended);
        let bus_time = engine.bus_time_ms.expect("bus time");
        assert!((bus_time - 0.222).abs() < 1e-9, "{bus_time}");
        assert_eq!(network.standard_ids, 4);
        assert_eq!(network.extended_ids, 0);
        assert_eq!(network.longest_frame.as_deref(), Some("EngineStatus"));
        assert!(
            network.estimated_bus_load_percent.expect("bus load")
                > network.utilization_percent.expect("payload load")
        );
        let can_fd = report
            .networks
            .iter()
            .find(|network| network.name == "CanFd")
            .expect("CanFd");
        assert!(can_fd.utilization_percent.is_some());
        assert!(
            can_fd.estimated_bus_load_percent.is_none(),
            "CAN FD bus timing is not modeled"
        );
    }

    #[test]
    fn an_extended_frame_uses_the_longer_classic_overhead() {
        let mut project = sample();
        let frame = project
            .comm
            .frames
            .iter_mut()
            .find(|frame| frame.name == "EngineStatus" && frame.network == NetworkId(0))
            .expect("EngineStatus");
        frame.extended = true;
        let report = plan_traffic(&project);
        let engine = report
            .networks
            .iter()
            .find(|network| network.name == "CanPt")
            .expect("CanPt")
            .frames
            .iter()
            .find(|frame| frame.name == "EngineStatus")
            .expect("EngineStatus");
        assert_eq!(engine.bus_bits, Some(67 + 64));
    }

    #[test]
    fn a_network_without_a_rate_is_unknown() {
        let mut project = sample();
        let network = project
            .comm
            .networks
            .iter_mut()
            .find(|network| network.name == "CanBd")
            .expect("CanBd");
        network.cluster = "CAN".into();
        let report = plan_traffic(&project);
        let network = report
            .networks
            .iter()
            .find(|network| network.name == "CanBd")
            .expect("CanBd");
        assert_eq!(network.status, TrafficStatus::Unknown);
        assert!(network.capacity_bytes_per_second.is_none());
        assert!(network.utilization_percent.is_none());
    }

    #[test]
    fn a_multi_network_ecu_is_listed_as_a_gateway_candidate() {
        let project = sample();
        let report = plan_traffic(&project);
        let engine = report
            .gateways
            .iter()
            .find(|gateway| gateway.name == "EngineControl")
            .expect("EngineControl spans two CAN networks");
        assert!(engine.networks.contains(&"CanPt".to_string()));
        assert!(engine.networks.contains(&"CanFd".to_string()));
        assert!(engine.sent_frames > 0);
        assert!(engine.received_frames > 0);
    }

    #[test]
    fn an_ethernet_cluster_rate_is_used_when_the_phy_is_missing() {
        let mut project = sample();
        let network = project
            .comm
            .networks
            .iter_mut()
            .find(|network| network.medium.eq_ignore_ascii_case("Ethernet"))
            .expect("the sample has Ethernet");
        network.physical_layer = None;
        network.cluster = "Ethernet, 100000000 bit/s".into();
        let report = plan_traffic(&project);
        let ethernet = report
            .networks
            .iter()
            .find(|network| network.name == "EthBackbone")
            .expect("EthBackbone");
        assert_eq!(ethernet.capacity_bytes_per_second, Some(12_500_000.0));
        assert!(ethernet.capacity_basis.contains("cluster rate"));
    }

    #[test]
    fn a_payload_above_capacity_is_over() {
        let mut project = sample();
        let frame = project
            .comm
            .frames
            .iter_mut()
            .find(|frame| frame.name == "EngineStatus" && frame.network == NetworkId(0))
            .expect("EngineStatus");
        frame.length = 64;
        frame.cycle_ms = Some(1);
        let report = plan_traffic(&project);
        let network = report
            .networks
            .iter()
            .find(|network| network.name == "CanPt")
            .expect("CanPt");
        assert_eq!(network.status, TrafficStatus::Over);
        assert!(
            network
                .utilization_percent
                .is_some_and(|value| value > 100.0)
        );
    }

    #[test]
    fn a_kbit_rate_is_scaled_to_bits() {
        assert_eq!(parse_rate("CAN, 500 kbit/s"), Some(500_000));
        assert_eq!(parse_rate("CAN, 2 Mbit/s"), Some(2_000_000));
        assert_eq!(parse_rate("CAN, 500000 bit/s"), Some(500_000));
        assert_eq!(parse_rate("CAN"), None);
    }
}
