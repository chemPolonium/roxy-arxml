//! Domain model. The UI reads this and never touches XML.
//!
//! The communication side (`Project::comm`) is what an ARXML import would fill in
//! Phase 1; the interface side (`Project::model`) is generated from it by rules.
//! `Project::mock` records that the communication data was hand-made rather than
//! parsed, and every screen that shows it says so.
//!
//! The model is split by responsibility:
//! - `Comm`, `IfModel` and `Project` (this file) hold the data.
//! - `rules` turns the mapping choices into the model's names and types.
//! - `generation` plans and applies a regeneration.
//! - `build` rebuilds the interface model while preserving hand edits.
//! - `report` is the vocabulary a generation reports its decisions in.
//! - `validate` checks the generated model against the matrix.
//! - `export` plans which objects an ARXML export writes.
//! - `properties` builds the inspector's rows.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;

pub mod behavior;
pub mod dictionary;
pub mod domains;
pub mod ids;
pub mod mapping;
pub mod ownership;
pub mod query;
pub mod software;
pub use domains::ProjectDomains;
pub use ids::*;

/// The system signal the writer adds only to carry an I-SIGNAL's physical
/// properties. Import reads the reference but does not invent a fan-out entry,
/// so a matrix that had no system signal still has none after a round trip.
pub const SYNTHETIC_SYSTEM_SIGNAL_MARKER: &str =
    "Roxy synthetic SYSTEM-SIGNAL: the matrix has no system signal for this I-SIGNAL.";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Kind {
    Ecu,
    Network,
    Frame,
    Pdu,
    Signal,
    SignalGroup,
    Interface,
    DataElement,
    DataType,
    BaseType,
    Unit,
    CompuMethod,
    Rule,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Key {
    pub kind: Kind,
    pub id: u32,
}

impl Key {
    pub fn new(kind: Kind, id: impl Into<u32>) -> Self {
        Self {
            kind,
            id: id.into(),
        }
    }
}

impl Kind {
    /// The kinds that make up the communication matrix the interfaces are generated
    /// from, as opposed to the interface model itself.
    pub fn is_matrix(self) -> bool {
        matches!(
            self,
            Kind::Ecu | Kind::Network | Kind::Frame | Kind::Pdu | Kind::Signal | Kind::SignalGroup
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum SchemaVersion {
    /// `AUTOSAR_00050.xsd`, R21-11. The default also accepted by older
    /// Vector tools.
    #[default]
    #[serde(rename = "r21-11")]
    R21_11,
    /// `AUTOSAR_00052.xsd`, R23-11.
    #[serde(rename = "r23-11")]
    R23_11,
    /// `AUTOSAR_00044.xsd`, AUTOSAR 4.3.1. Accepted by Vector CANoe 12.
    #[serde(rename = "r4-3-1")]
    R4_3_1,
}

impl SchemaVersion {
    pub fn file(self) -> &'static str {
        match self {
            Self::R21_11 => "AUTOSAR_00050.xsd",
            Self::R23_11 => "AUTOSAR_00052.xsd",
            Self::R4_3_1 => "AUTOSAR_00044.xsd",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::R21_11 => "R21-11",
            Self::R23_11 => "R23-11",
            Self::R4_3_1 => "R4.3.1",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ByteOrder {
    #[default]
    MostSignificantFirst,
    LeastSignificantFirst,
}

impl ByteOrder {
    pub fn label(self) -> &'static str {
        match self {
            Self::MostSignificantFirst => "Motorola",
            Self::LeastSignificantFirst => "Intel",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Issue {
    Ok,
    Warning,
    Error,
}

impl Issue {
    pub fn label(self) -> &'static str {
        match self {
            Self::Ok => "Valid",
            Self::Warning => "Needs Review",
            Self::Error => "Invalid",
        }
    }

    pub fn worse(self, other: Self) -> Self {
        if self == Self::Error || other == Self::Error {
            Self::Error
        } else if self == Self::Warning || other == Self::Warning {
            Self::Warning
        } else {
            Self::Ok
        }
    }

    /// Lower is more serious, so a queue of things to look at can be sorted.
    pub fn rank(self) -> u8 {
        match self {
            Self::Error => 0,
            Self::Warning => 1,
            Self::Ok => 2,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum GenStatus {
    Generated,
    Modified,
    Conflict,
    Orphaned,
}

impl GenStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Generated => "Generated",
            Self::Modified => "Modified",
            Self::Conflict => "Conflict",
            Self::Orphaned => "Orphaned",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum MapStatus {
    Mapped,
    Unmapped,
    Conflict,
}

impl MapStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Mapped => "Mapped",
            Self::Unmapped => "Unmapped",
            Self::Conflict => "Conflict",
        }
    }
}

// ---------------------------------------------------------------------------
// Communication model
// ---------------------------------------------------------------------------

fn find<T, Id: PartialEq>(items: &[T], id: Id, get: impl Fn(&T) -> Id) -> Option<&T> {
    items.iter().find(|item| get(*item) == id)
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Ecu {
    pub id: EcuId,
    pub name: String,
    /// Unicast EUI-48 address, normalized as `02-00-00-00-00-01`.
    #[serde(default)]
    pub ethernet_mac: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Network {
    pub id: NetworkId,
    pub name: String,
    /// Human-readable cluster text. For CAN it carries the nominal bit rate;
    /// `can_fd` and `data_rate` carry the optional data phase separately.
    pub cluster: String,
    pub medium: String,
    /// True when this CAN network also supports a CAN FD data phase.
    #[serde(default)]
    pub can_fd: bool,
    /// CAN FD data-phase bit rate in bit/s. `None` for classic CAN/Ethernet.
    #[serde(default)]
    pub data_rate: Option<u64>,
    /// IEEE 802.1Q VLAN identifiers configured on this Ethernet cluster's
    /// physical channels. Empty means untagged.
    #[serde(default)]
    pub vlans: Vec<u16>,
    /// Ethernet PHY type; link speed belongs to the coupling port, not the cluster.
    #[serde(default)]
    pub physical_layer: Option<EthernetPhysicalLayer>,
    /// FlexRay cluster timing; present only for `medium = FlexRay`.
    #[serde(default)]
    pub flexray: Option<FlexRayCluster>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum FlexRayChannels {
    #[default]
    Ab,
    A,
    B,
}

impl FlexRayChannels {
    pub fn label(self) -> &'static str {
        match self {
            Self::Ab => "A+B",
            Self::A => "A",
            Self::B => "B",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FlexRayCluster {
    /// Nominal bit rate in bit/s: 2.5, 5 or 10 Mbit/s.
    #[serde(default = "flexray_bit_rate")]
    pub bit_rate: u32,
    /// `gdCycle`, in microseconds.
    #[serde(default = "flexray_cycle_us")]
    pub cycle_length_us: u32,
    /// Number of static slots in one cycle.
    #[serde(default = "flexray_static_slots")]
    pub static_slot_count: u16,
    /// `gdStaticSlot`, in microseconds.
    #[serde(default = "flexray_static_slot_us")]
    pub static_slot_length_us: u32,
    /// Number of minislots in the dynamic segment; 0 means no dynamic segment.
    #[serde(default)]
    pub mini_slot_count: u16,
    /// `gdMinislot`, in microseconds.
    #[serde(default = "flexray_mini_slot_us")]
    pub mini_slot_length_us: u32,
    /// Symbol window length, in microseconds.
    #[serde(default = "flexray_symbol_window_us")]
    pub symbol_window_us: u32,
    /// Network idle time, in microseconds.
    #[serde(default = "flexray_nit_us")]
    pub nit_us: u32,
    /// Static payload length in 16-bit words (0..127).
    #[serde(default = "flexray_payload_words")]
    pub payload_length_static: u8,
    #[serde(default)]
    pub channels: FlexRayChannels,
    #[serde(default = "flexray_coldstart_attempts")]
    pub coldstart_attempts: u8,
    /// Highest cycle counter; 63 means a 64-cycle schedule.
    #[serde(default = "flexray_cycle_count_max")]
    pub cycle_count_max: u8,
}

impl Default for FlexRayCluster {
    fn default() -> Self {
        Self {
            bit_rate: flexray_bit_rate(),
            cycle_length_us: flexray_cycle_us(),
            static_slot_count: flexray_static_slots(),
            static_slot_length_us: flexray_static_slot_us(),
            mini_slot_count: 100,
            mini_slot_length_us: flexray_mini_slot_us(),
            symbol_window_us: flexray_symbol_window_us(),
            nit_us: flexray_nit_us(),
            payload_length_static: flexray_payload_words(),
            channels: FlexRayChannels::Ab,
            coldstart_attempts: flexray_coldstart_attempts(),
            cycle_count_max: flexray_cycle_count_max(),
        }
    }
}

fn flexray_bit_rate() -> u32 {
    10_000_000
}
fn flexray_cycle_us() -> u32 {
    5_000
}
fn flexray_static_slots() -> u16 {
    32
}
fn flexray_static_slot_us() -> u32 {
    105
}
fn flexray_mini_slot_us() -> u32 {
    15
}
fn flexray_symbol_window_us() -> u32 {
    40
}
fn flexray_nit_us() -> u32 {
    100
}
fn flexray_payload_words() -> u8 {
    32
}
fn flexray_coldstart_attempts() -> u8 {
    2
}
fn flexray_cycle_count_max() -> u8 {
    63
}

/// FlexRay frame schedule. The payload is addressed by slot, cycle and channel
/// instead of a CAN identifier.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FlexRayFrame {
    /// Static slot number, or the dynamic slot priority.
    pub slot_id: u16,
    /// First communication cycle in which the frame appears.
    #[serde(default)]
    pub base_cycle: u8,
    /// Cycle multiplexing repetition; 1, 2, 4, 8, 16, 32 or 64.
    #[serde(default = "one_cycle_repetition")]
    pub cycle_repetition: u8,
    #[serde(default)]
    pub channel: FlexRayChannels,
    #[serde(default)]
    pub payload_preamble: bool,
    /// Optional receiver filter value for dynamic-segment frames.
    #[serde(default)]
    pub message_id: Option<u16>,
}

fn one_cycle_repetition() -> u8 {
    1
}

impl Default for FlexRayFrame {
    fn default() -> Self {
        Self {
            slot_id: 1,
            base_cycle: 0,
            cycle_repetition: 1,
            channel: FlexRayChannels::Ab,
            payload_preamble: false,
            message_id: None,
        }
    }
}

impl FlexRayFrame {
    pub fn is_static(&self, cluster: &FlexRayCluster) -> bool {
        self.slot_id <= cluster.static_slot_count
    }

    pub fn is_active_in(&self, cycle: u8) -> bool {
        cycle >= self.base_cycle
            && self.cycle_repetition != 0
            && (cycle - self.base_cycle) % self.cycle_repetition == 0
    }

    /// The repetition period in milliseconds when the cluster cycle is known.
    pub fn period_ms(&self, cluster: &FlexRayCluster) -> f64 {
        f64::from(cluster.cycle_length_us) * f64::from(self.cycle_repetition) / 1000.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum EthernetPhysicalLayer {
    Base10T1s,
    Base100T1,
    Base1000T1,
    Base100Tx,
    Base1000T,
    Ieee80211p,
}

impl EthernetPhysicalLayer {
    pub fn xml_name(self) -> &'static str {
        match self {
            Self::Base10T1s => "10BASE-T1S",
            Self::Base100T1 => "100BASE-T1",
            Self::Base1000T1 => "1000BASE-T1",
            Self::Base100Tx => "100BASE-TX",
            Self::Base1000T => "1000BASE-T",
            Self::Ieee80211p => "IEEE802.11P",
        }
    }

    pub fn label(self) -> &'static str {
        self.xml_name()
    }

    pub fn speed_bps(self) -> Option<u64> {
        match self {
            Self::Base10T1s => Some(10_000_000),
            Self::Base100T1 | Self::Base100Tx => Some(100_000_000),
            Self::Base1000T1 | Self::Base1000T => Some(1_000_000_000),
            Self::Ieee80211p => None,
        }
    }

    pub fn from_xml(value: &str) -> Option<Self> {
        match value.trim() {
            "10BASE-T1S" => Some(Self::Base10T1s),
            "100BASE-T1" => Some(Self::Base100T1),
            "1000BASE-T1" => Some(Self::Base1000T1),
            "100BASE-TX" => Some(Self::Base100Tx),
            "1000BASE-T" => Some(Self::Base1000T),
            "IEEE802.11P" => Some(Self::Ieee80211p),
            _ => None,
        }
    }

    /// The automotive single-pair PHY for a stated speed.
    pub fn from_speed(speed: u64) -> Option<Self> {
        match speed {
            10_000_000 => Some(Self::Base10T1s),
            100_000_000 => Some(Self::Base100T1),
            1_000_000_000 => Some(Self::Base1000T1),
            _ => None,
        }
    }
}

/// Normalize an EUI-48 address to AUTOSAR's `MacAddressString` form:
/// six uppercase hex octets separated by colons. The address must be unicast
/// and must not be the all-zero address.
pub fn normalize_mac(value: &str) -> Result<String, String> {
    let text = value.trim();
    let compact: String = text
        .chars()
        .filter(|ch| !matches!(ch, ':' | '-' | '.' | ' '))
        .collect();
    if compact.len() != 12 || !compact.chars().all(|ch| ch.is_ascii_hexdigit()) {
        return Err("Use six hexadecimal octets, for example 02-00-00-00-00-01.".into());
    }
    let octets: Vec<u8> = (0..6)
        .map(|index| u8::from_str_radix(&compact[index * 2..index * 2 + 2], 16))
        .collect::<Result<_, _>>()
        .map_err(|_| "Use six hexadecimal octets, for example 02-00-00-00-00-01.")?;
    if octets.iter().all(|octet| *octet == 0) {
        return Err("The all-zero MAC address is not a valid ECU address.".into());
    }
    if octets[0] & 1 == 1 {
        return Err("An ECU MAC address must be unicast (the first octet must be even).".into());
    }
    Ok(octets
        .iter()
        .map(|octet| format!("{octet:02X}"))
        .collect::<Vec<_>>()
        .join(":"))
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct EthernetFrame {
    /// Imported frame kind: `IEEE802.3` (base), `Generic`, `User defined` or `IEEE1722`.
    pub frame_type: String,
    /// IEEE 1722 presentation time in seconds.
    #[serde(default)]
    pub relative_representation_time: Option<f64>,
    /// IEEE 1722 stream identifier.
    #[serde(default)]
    pub stream_identifier: Option<u64>,
    /// IEEE 1722 protocol sub-type.
    #[serde(default)]
    pub sub_type: Option<u64>,
    /// IEEE 1722 standard revision.
    #[serde(default)]
    pub version: Option<u64>,
}

impl EthernetFrame {
    pub fn has_ieee1722_attributes(&self) -> bool {
        self.relative_representation_time.is_some()
            && self.stream_identifier.is_some()
            && self.sub_type.is_some()
            && self.version.is_some()
    }

    /// The AUTOSAR element name. An incomplete IEEE 1722 frame falls back to
    /// the base element instead of writing a schema-invalid frame.
    pub fn kind_tag(&self) -> &'static str {
        match self.frame_type.trim() {
            "Generic" => "GENERIC-ETHERNET-FRAME",
            "User defined" => "USER-DEFINED-ETHERNET-FRAME",
            "IEEE1722" if self.has_ieee1722_attributes() => "IEEE-1722-TP-ETHERNET-FRAME",
            _ => "ETHERNET-FRAME",
        }
    }
}

/// A logical signal, independent of the PDU instances that carry it. Several
/// I-Signals may reference one SystemSignal to fan the same meaning out over
/// different PDUs; each I-Signal still belongs to exactly one PDU.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SystemSignal {
    pub id: SystemSignalId,
    pub name: String,
}

/// `SW-BASE-TYPE`: the physical storage of network signals. The short name is
/// what the matrix author called it; size and encoding decide the platform type
/// the interface side can use.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BaseType {
    pub id: BaseTypeId,
    pub name: String,
    /// `BASE-TYPE-SIZE` in bits.
    pub size: u32,
    /// `BASE-TYPE-ENCODING`, kept as declared (`NONE`, `2C`, `IEEE754`...).
    pub encoding: String,
}

impl BaseType {
    /// The standard AUTOSAR platform types this tool can generate interfaces for.
    pub fn platform_catalog() -> Vec<Self> {
        const NAMES: [&str; 11] = [
            "boolean", "sint8", "uint8", "sint16", "uint16", "sint32", "uint32", "sint64",
            "uint64", "float32", "float64",
        ];
        NAMES
            .iter()
            .enumerate()
            .map(|(index, name)| {
                let (size, encoding) = platform_shape(name);
                Self {
                    id: BaseTypeId(index as u32),
                    name: (*name).into(),
                    size,
                    encoding: encoding.into(),
                }
            })
            .collect()
    }

    /// The platform name this declaration maps to, if it is a numeric type the
    /// interface side can express. The declared name is not trusted for this.
    pub fn platform_name(&self) -> Option<String> {
        match self.encoding.as_str() {
            "BOOLEAN" => Some("boolean".into()),
            "2C" => platform_number("sint", self.size),
            "NONE" => platform_number("uint", self.size),
            "IEEE754" | "IEE754" => match self.size {
                32 => Some("float32".into()),
                64 => Some("float64".into()),
                _ => None,
            },
            _ => known_base(&self.name).then(|| self.name.clone()),
        }
    }

    pub fn is_signed(&self) -> bool {
        self.encoding == "2C"
            || self
                .platform_name()
                .is_some_and(|name| name.starts_with("sint"))
    }
}

/// `(BASE-TYPE-SIZE, BASE-TYPE-ENCODING)` for a canonical platform type.
pub(crate) fn platform_shape(name: &str) -> (u32, &'static str) {
    if name == "boolean" {
        return (8, "BOOLEAN");
    }
    let size = name
        .chars()
        .filter(char::is_ascii_digit)
        .collect::<String>()
        .parse()
        .unwrap_or(8);
    let encoding = if name.starts_with("sint") {
        "2C"
    } else if name.starts_with("float") {
        "IEEE754"
    } else {
        "NONE"
    };
    (size, encoding)
}

/// The smallest platform width that holds `bits`.
pub(crate) fn platform_number(prefix: &str, bits: u32) -> Option<String> {
    let width = match bits {
        1..=8 => 8,
        9..=16 => 16,
        17..=32 => 32,
        33..=64 => 64,
        _ => return None,
    };
    Some(format!("{prefix}{width}"))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RelationRole {
    Sender,
    Receiver,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum EcuConnectorType {
    Can,
    Ethernet,
    Lin,
    FlexRay,
}

impl EcuConnectorType {
    pub fn of(network: &Network) -> Self {
        if network.medium.eq_ignore_ascii_case("Ethernet") {
            Self::Ethernet
        } else if network.medium.contains("LIN") {
            Self::Lin
        } else if network.medium.contains("Flex") {
            Self::FlexRay
        } else {
            Self::Can
        }
    }
}

/// `COMMUNICATION-CONNECTOR`: one ECU attached to one network. The default
/// VLAN belongs to the ECU's CouplingPort on that network.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct EcuNetworkRelation {
    pub id: EcuNetworkRelationId,
    pub ecu: EcuId,
    pub network: NetworkId,
    pub connector_type: EcuConnectorType,
    /// `COUPLING-PORT/DEFAULT-VLAN-REF`; must be one of the VLAN memberships.
    #[serde(default)]
    pub default_vlan: Option<u16>,
}

/// `COUPLING-PORT/VLAN-MEMBERSHIPS/VLAN-MEMBERSHIP`: one VLAN an ECU can use
/// on one Ethernet network. The VLAN is identified by its physical channel.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct EcuVlanMembership {
    pub id: EcuVlanMembershipId,
    pub ecu: EcuId,
    pub network: NetworkId,
    pub vlan: u16,
}

/// A human-readable `DESC` text attached to a matrix or generated object. The
/// text belongs to the object in ARXML; it lives in one table here so every
/// object kind can be documented and edited through the same path.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Description {
    pub object: Key,
    pub text: String,
}

/// `FRAME-PORT` direction for one ECU and frame.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FrameEcuRelation {
    pub id: FrameEcuRelationId,
    pub frame: FrameId,
    pub ecu: EcuId,
    pub role: RelationRole,
}

/// `I-SIGNAL-I-PDU-GROUP` membership direction for one ECU and PDU.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PduEcuRelation {
    pub id: PduEcuRelationId,
    pub pdu: PduId,
    pub ecu: EcuId,
    pub role: RelationRole,
}

/// A sender override on one I-Signal outside a signal group.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SignalEcuRelation {
    pub id: SignalEcuRelationId,
    pub isignal: IsignalId,
    pub ecu: EcuId,
}

/// A sender shared by every member of a signal group.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SignalGroupEcuRelation {
    pub id: SignalGroupEcuRelationId,
    pub group: SignalGroupId,
    pub ecu: EcuId,
}

fn default_pdu_byte_order() -> ByteOrder {
    ByteOrder::LeastSignificantFirst
}

/// `PDU-TO-FRAME-MAPPING`: the one place a frame states which PDU it carries
/// and where. CAN and LIN keep this one-to-one; the mapping is its own object,
/// exactly as it is in ARXML.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FramePduMapping {
    pub id: FramePduMappingId,
    pub frame: FrameId,
    pub pdu: PduId,
    /// `START-POSITION`, in bits; PDU mappings must be byte aligned.
    #[serde(default)]
    pub start_position: u32,
    #[serde(default = "default_pdu_byte_order")]
    pub byte_order: ByteOrder,
}

#[derive(Clone, Debug)]
pub struct Frame {
    pub id: FrameId,
    pub name: String,
    pub can_id: u32,
    pub network: NetworkId,
    pub length: u32,
    pub cycle_ms: Option<u32>,
    /// True for a 29-bit extended CAN identifier.
    pub extended: bool,
    /// True when this CAN frame uses the CAN FD data phase. Only valid on a
    /// network with `can_fd`; written as `CAN-FD-FRAME-SUPPORT`.
    pub can_fd: bool,
    /// Present when the frame belongs to an Ethernet network. CAN frames keep
    /// `None`; `can_id` is ignored for Ethernet frames.
    pub ethernet: Option<EthernetFrame>,
    /// Present when the frame belongs to a FlexRay network; `can_id` is ignored.
    pub flexray: Option<FlexRayFrame>,
    /// VLAN carrying this frame's Ethernet triggering. `None` is untagged.
    pub vlan_id: Option<u16>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum PduKind {
    #[default]
    Signal,
    Container,
    Multiplexed,
    Secured,
}

/// `SECURED-I-PDU/USE-SECURED-PDU-HEADER`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SecuredPduHeader {
    #[default]
    NoHeader,
    Header08,
    Header16,
    Header32,
}

impl SecuredPduHeader {
    pub fn header_size(self) -> u32 {
        match self {
            SecuredPduHeader::NoHeader => 0,
            SecuredPduHeader::Header08 => 1,
            SecuredPduHeader::Header16 => 2,
            SecuredPduHeader::Header32 => 4,
        }
    }
}

/// The properties aggregated on a `SECURED-I-PDU`. The payload and the
/// reusable authentication/freshness properties are references and therefore
/// live in association tables, not in this struct.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct SecuredPdu {
    #[serde(default)]
    pub use_as_cryptographic_ipdu: bool,
    #[serde(default)]
    pub use_secured_pdu_header: SecuredPduHeader,
    #[serde(default)]
    pub dynamic_runtime_length_handling: bool,
    /// `SECURE-COMMUNICATION-PROPS`.
    #[serde(default)]
    pub data_id: Option<u64>,
    #[serde(default)]
    pub freshness_value_id: Option<u64>,
    #[serde(default)]
    pub secondary_freshness_value_id: Option<u64>,
    #[serde(default)]
    pub secured_area_offset: Option<u32>,
    #[serde(default)]
    pub secured_area_length: Option<u32>,
    #[serde(default)]
    pub auth_data_freshness_start_position: Option<u32>,
    #[serde(default)]
    pub auth_data_freshness_length: Option<u32>,
    #[serde(default)]
    pub message_link_position: Option<u32>,
    #[serde(default)]
    pub message_link_length: Option<u32>,
    #[serde(default)]
    pub authentication_build_attempts: Option<u32>,
    #[serde(default)]
    pub authentication_retries: Option<u32>,
    #[serde(default)]
    pub authentication_props: Option<SecureAuthenticationPropsId>,
    #[serde(default)]
    pub freshness_props: Option<SecureFreshnessPropsId>,
}

/// A reusable `SECURE-COMMUNICATION-AUTHENTICATION-PROPS` object.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SecureAuthenticationProps {
    pub id: SecureAuthenticationPropsId,
    pub name: String,
    #[serde(default)]
    pub auth_info_tx_length: Option<u32>,
}

/// A reusable `SECURE-COMMUNICATION-FRESHNESS-PROPS` object.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SecureFreshnessProps {
    pub id: SecureFreshnessPropsId,
    pub name: String,
    #[serde(default)]
    pub freshness_value_length: Option<u32>,
    #[serde(default)]
    pub freshness_value_tx_length: Option<u32>,
    #[serde(default)]
    pub freshness_counter_sync_attempts: Option<u32>,
    #[serde(default)]
    pub freshness_timestamp_time_period_factor: Option<u32>,
    #[serde(default)]
    pub use_freshness_timestamp: bool,
}

/// `SECURED-I-PDU/PAYLOAD-REF`: the PDU protected by a secured PDU. The
/// reference is held per secured PDU so a payload cannot be buried in the PDU.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SecuredPduPayload {
    pub id: SecuredPduPayloadId,
    pub secured: PduId,
    pub payload: PduId,
}

/// `MULTIPLEXED-I-PDU` selector field and the I-Signal that carries it.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SelectorField {
    pub start_bit: u32,
    pub length: u32,
    #[serde(default = "default_pdu_byte_order")]
    pub byte_order: ByteOrder,
    #[serde(default)]
    pub signal: Option<IsignalId>,
}

/// One child I-SIGNAL-I-PDU of a `MULTIPLEXED-I-PDU`. A static part has no
/// selector code; a dynamic part is selected by one code.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MultiplexedPduPart {
    pub id: MultiplexedPduPartId,
    pub pdu: PduId,
    pub part: PduId,
    #[serde(default)]
    pub selector_code: Option<u32>,
    #[serde(default)]
    pub initial: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ContainerHeaderType {
    #[default]
    Short,
    Long,
    None,
}

impl ContainerHeaderType {
    /// Short header: 24-bit ID + 8-bit length; long header: 32-bit ID +
    /// 32-bit length; a no-header container places its PDUs at fixed offsets.
    pub fn header_size(self) -> u32 {
        match self {
            ContainerHeaderType::Short => 4,
            ContainerHeaderType::Long => 8,
            ContainerHeaderType::None => 0,
        }
    }
}

/// `CONTAINER-I-PDU/CONTAINED-PDU-TRIGGERING-REFS`: the triggering that carries
/// one signal PDU inside a container. The header ID and fixed offset are stated
/// on that triggering relationship, not on the container or the child PDU.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ContainedPduMapping {
    pub id: ContainedPduMappingId,
    pub container: PduId,
    pub pdu: PduId,
    /// Header ID for a short/long header container.
    #[serde(default)]
    pub header_id: u32,
    /// Byte offset for a no-header container.
    #[serde(default)]
    pub offset: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Pdu {
    pub id: PduId,
    pub name: String,
    pub length: u32,
    /// A signal PDU or a ContainerIPdu.
    #[serde(default)]
    pub kind: PduKind,
    /// Header type for a ContainerIPdu.
    #[serde(default)]
    pub header_type: ContainerHeaderType,
    /// Selector field for a MultiplexedIPdu.
    #[serde(default)]
    pub selector: Option<SelectorField>,
    /// Secured IPdu attributes; present exactly when `kind` is `Secured`.
    #[serde(default)]
    pub secured: Option<SecuredPdu>,
}

/// `I-SIGNAL-TO-I-PDU-MAPPING`: an I-Signal belongs to exactly one PDU, and
/// this object states where it sits in that PDU. The mapping is separate from
/// the I-Signal, as it is in ARXML.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct IsignalPduMapping {
    pub id: IsignalPduMappingId,
    pub isignal: IsignalId,
    pub pdu: PduId,
    pub start_bit: u32,
    #[serde(default)]
    pub byte_order: ByteOrder,
    #[serde(default)]
    pub update_bit: Option<u32>,
}

#[derive(Clone, Debug)]
pub struct Signal {
    pub id: IsignalId,
    pub name: String,
    /// The logical signal this I-Signal instantiates. Sharing one SystemSignal
    /// between several I-Signals is fan-out, not a duplicate definition.
    pub system_signal: Option<SystemSignalId>,
    pub length: u32,
    /// Raw initial value as stated by `I-SIGNAL/INIT-VALUE`.
    pub init_value: Option<f64>,
    pub signed: bool,
    pub factor: f64,
    pub offset: f64,
    /// Physical range stated by the matrix. Both are `None` when the
    /// compu method carries no `LOWER-LIMIT`/`UPPER-LIMIT`; the offset is not
    /// a range and must not be shown as one.
    pub min: Option<f64>,
    pub max: Option<f64>,
    /// Whether the stated lower/upper bound is open. Meaningful only when the
    /// corresponding bound is present.
    pub min_open: bool,
    pub max_open: bool,
    pub unit: Option<String>,
    /// The encoding catalog entry this signal uses.
    pub compu_method: Option<CompuMethodId>,
    /// The text table the matrix stated for this signal (`0 = Off`, `1 = On`), when
    /// its compu method is a TEXTTABLE. Generation still uses the raw integer; the
    /// table is carried so the meaning is not lost on the way to the interface.
    pub values: Vec<(i64, String)>,
    /// The `SW-BASE-TYPE` catalog entry this signal references, when the matrix
    /// named one. A type taken from the catalog is not a guess.
    pub base_type: Option<BaseTypeId>,
    /// ARXML path of a structured data type (array, record or union) this
    /// signal references. Such a type is not modeled yet, so the signal stays
    /// in the matrix as raw bits but must not become a primitive data element
    /// in an interface. `None` for primitive and untyped signals.
    pub structured_type: Option<String>,
    pub comment: Option<String>,
    /// Set when the matrix names the same signal twice with different encoding.
    pub duplicate_of: Option<IsignalId>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SignalGroup {
    pub id: SignalGroupId,
    pub name: String,
}

/// `I-SIGNAL-GROUP/I-SIGNAL-REFS`: one I-Signal member of a group.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SignalGroupMember {
    pub id: SignalGroupMemberId,
    pub group: SignalGroupId,
    pub isignal: IsignalId,
}

fn frame_is_none(frame: &FrameId) -> bool {
    frame.is_none()
}

/// One frame or SoAd connection a sender ECU addresses to a receiver ECU.
#[derive(Clone, Debug, Serialize)]
pub struct MatrixMessage {
    #[serde(skip_serializing_if = "frame_is_none")]
    pub frame: FrameId,
    /// Set when this message is a SoAd connection bundle rather than a frame.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bundle: Option<SoAdBundleId>,
    pub network: Option<NetworkId>,
    /// The PDUs the message carries. The current frame mapping has one; the
    /// list keeps the client shape when a frame or bundle carries several.
    pub pdus: Vec<PduId>,
    pub signals: u32,
}

/// The frames one ECU sends to another. The diagonal is never a link.
#[derive(Clone, Debug, Serialize)]
pub struct MatrixLink {
    pub sender: EcuId,
    pub receiver: EcuId,
    pub messages: Vec<MatrixMessage>,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct CommunicationMatrix {
    pub links: Vec<MatrixLink>,
    /// Frames that name no sender, so they cannot be placed in a cell.
    pub without_sender: Vec<FrameId>,
    /// Frames that name no receiver, so they cannot be placed in a cell.
    pub without_receiver: Vec<FrameId>,
    /// SoAd bundles whose routed PDUs name no sender.
    pub soad_without_sender: Vec<SoAdBundleId>,
    /// SoAd bundles whose routed PDUs name no receiver.
    pub soad_without_receiver: Vec<SoAdBundleId>,
}

#[derive(Clone, Debug)]
pub struct Comm {
    pub ecus: Vec<Ecu>,
    pub networks: Vec<Network>,
    pub frames: Vec<Frame>,
    pub pdus: Vec<Pdu>,
    pub signals: Vec<Signal>,
    /// `SW-BASE-TYPE` catalog, shared by network signals and generated types.
    pub base_types: Vec<BaseType>,
    /// `FRAME/PDU-TO-FRAME-MAPPINGS`.
    pub frame_pdu_mappings: Vec<FramePduMapping>,
    /// `I-SIGNAL-I-PDU/I-SIGNAL-TO-I-PDU-MAPPINGS`.
    pub isignal_pdu_mappings: Vec<IsignalPduMapping>,
    /// `CONTAINER-I-PDU/CONTAINED-PDU-TRIGGERING-REFS`.
    pub contained_pdu_mappings: Vec<ContainedPduMapping>,
    /// `MULTIPLEXED-I-PDU` static and dynamic child PDUs.
    pub multiplexed_pdu_parts: Vec<MultiplexedPduPart>,
    /// `SECURED-I-PDU/PAYLOAD-REF` associations.
    pub secured_pdu_payloads: Vec<SecuredPduPayload>,
    /// Reusable `SECURE-COMMUNICATION-AUTHENTICATION-PROPS` definitions.
    pub secure_authentication_props: Vec<SecureAuthenticationProps>,
    /// Reusable `SECURE-COMMUNICATION-FRESHNESS-PROPS` definitions.
    pub secure_freshness_props: Vec<SecureFreshnessProps>,
    pub system_signals: Vec<SystemSignal>,
    pub groups: Vec<SignalGroup>,
    /// I-Signal membership of each signal group.
    pub signal_group_members: Vec<SignalGroupMember>,
    /// Communication-connector records, one per ECU and network.
    pub ecu_network_relations: Vec<EcuNetworkRelation>,
    /// Coupling-port VLAN memberships, one per ECU, network and VLAN.
    pub ecu_vlan_memberships: Vec<EcuVlanMembership>,
    /// `DESC` texts for objects other than signals. A signal keeps its text in
    /// `Signal.comment`, which the writer and inspector already use.
    pub descriptions: Vec<Description>,
    /// Frame sender/receiver directions, one record per ECU and frame.
    pub frame_ecu_relations: Vec<FrameEcuRelation>,
    /// PDU sender/receiver directions, one record per ECU and PDU.
    pub pdu_ecu_relations: Vec<PduEcuRelation>,
    /// Sender overrides for I-Signals outside a signal group.
    pub signal_ecu_relations: Vec<SignalEcuRelation>,
    /// Senders shared by the members of a signal group.
    pub signal_group_ecu_relations: Vec<SignalGroupEcuRelation>,
    pub units: Vec<Unit>,
    pub compu_methods: Vec<CompuMethod>,
    /// `SO-AD-CONFIG/SOCKET-ADDRESSS` definitions.
    pub socket_addresses: Vec<SocketAddress>,
    /// `SO-AD-CONFIG/CONNECTION-BUNDLES` definitions.
    pub soad_bundles: Vec<SoAdBundle>,
    /// PDU routes forwarded by one gateway ECU between two networks.
    pub gateway_routes: Vec<GatewayRoute>,
    /// SOME/IP service instance deployments and their event groups/methods.
    pub someip_services: Vec<SomeIpService>,
}

/// One SOME/IP service instance offered on a network by an ECU.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SomeIpService {
    pub id: SomeIpServiceId,
    pub name: String,
    pub network: Option<NetworkId>,
    pub provider: Option<EcuId>,
    pub service_id: u16,
    pub instance_id: u16,
    pub major_version: u8,
    pub minor_version: u32,
    #[serde(default)]
    pub event_groups: Vec<SomeIpEventGroup>,
    #[serde(default)]
    pub methods: Vec<SomeIpMethod>,
    #[serde(default)]
    pub fields: Vec<SomeIpField>,
    #[serde(default)]
    pub consumers: Vec<SomeIpConsumer>,
    #[serde(default)]
    pub sd: SomeIpSdConfig,
}

/// A client that consumes a service instance, optionally on one socket and for
/// selected event groups.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SomeIpConsumer {
    pub ecu: EcuId,
    #[serde(default)]
    pub socket: Option<SocketAddressId>,
    #[serde(default)]
    pub event_groups: Vec<u16>,
}

/// A SOME/IP field, with its getter/setter/notifier IDs. The signal carries the
/// value type used by the Client-Server operations.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SomeIpField {
    pub id: u16,
    pub name: String,
    #[serde(default)]
    pub signal: Option<IsignalId>,
    #[serde(default)]
    pub getter_id: Option<u16>,
    #[serde(default)]
    pub setter_id: Option<u16>,
    #[serde(default)]
    pub notifier_id: Option<u16>,
}

/// The service-discovery subset carried with one service instance.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct SomeIpSdConfig {
    #[serde(default)]
    pub multicast_address: Option<String>,
    #[serde(default)]
    pub multicast_port: Option<u16>,
    /// TTL in seconds.
    #[serde(default)]
    pub ttl: Option<u32>,
    #[serde(default)]
    pub initial_delay_min: Option<u32>,
    #[serde(default)]
    pub initial_delay_max: Option<u32>,
    #[serde(default)]
    pub repetition_base: Option<u32>,
    #[serde(default)]
    pub repetition_max: Option<u32>,
    #[serde(default)]
    pub cyclic_offer_delay: Option<u32>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SomeIpEventGroup {
    pub id: u16,
    pub name: String,
    #[serde(default)]
    pub events: Vec<SomeIpEvent>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SomeIpEvent {
    pub id: u16,
    pub name: String,
    #[serde(default)]
    pub signal: Option<IsignalId>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SomeIpMethod {
    pub id: u16,
    pub name: String,
    #[serde(default)]
    pub arguments: Vec<SomeIpArgument>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SomeIpArgument {
    pub name: String,
    #[serde(default)]
    pub signal: Option<IsignalId>,
    #[serde(default)]
    pub direction: SomeIpArgumentDirection,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SomeIpArgumentDirection {
    #[default]
    In,
    Out,
    InOut,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct GatewayRoute {
    pub id: GatewayRouteId,
    pub gateway: EcuId,
    pub source_network: NetworkId,
    pub source_pdu: PduId,
    pub target_network: NetworkId,
    pub target_pdu: PduId,
    /// Optional signal-level forwarding, including a rename and a linear
    /// conversion (`target = source * factor + offset`).
    #[serde(default)]
    pub signal_mappings: Vec<GatewaySignalMapping>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct GatewaySignalMapping {
    pub source: IsignalId,
    pub target: IsignalId,
    #[serde(default = "default_gateway_factor")]
    pub factor: f64,
    #[serde(default)]
    pub offset: f64,
}

fn default_gateway_factor() -> f64 {
    1.0
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SocketAddress {
    pub id: SocketAddressId,
    pub name: String,
    pub network: Option<NetworkId>,
    /// VLAN of the physical channel that owns this socket; `None` is untagged.
    #[serde(default)]
    pub vlan_id: Option<u16>,
    pub ecu: Option<EcuId>,
    pub endpoint: Option<String>,
    pub ip_address: Option<String>,
    /// IPv4 network mask, e.g. `255.255.255.0`.
    #[serde(default)]
    pub network_mask: Option<String>,
    /// `FIXED`, `DHCPV4`, `AUTO-IP`, or `AUTO-IP-DOIP`.
    #[serde(default)]
    pub address_source: Option<String>,
    #[serde(default)]
    pub default_gateway: Option<String>,
    /// `UDP`, `TCP`, or the TP tag found in the file.
    pub transport: String,
    pub port: Option<u16>,
    pub provided_services: Vec<String>,
    pub consumed_services: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SoAdPduRoute {
    pub pdu: PduId,
    pub header_id: Option<u64>,
    pub routing_groups: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SoAdBundle {
    pub id: SoAdBundleId,
    pub name: String,
    pub network: Option<NetworkId>,
    /// VLAN of the physical channel that owns this bundle; `None` is untagged.
    #[serde(default)]
    pub vlan_id: Option<u16>,
    pub client: Option<SocketAddressId>,
    pub server: Option<SocketAddressId>,
    pub pdus: Vec<SoAdPduRoute>,
}

// The JSON/project wire shape flattens the mapping tables back onto the signal
// and frame they belong to. That keeps clients and saved projects compatible
// while the in-memory model keeps `FRAME/PDU-TO-FRAME-MAPPINGS` and
// `I-SIGNAL-TO-I-PDU-MAPPINGS` as the ARXML objects they are.

fn missing_pdu() -> PduId {
    PduId::NONE
}

fn ensure_base_type_in(
    base_types: &mut Vec<BaseType>,
    name: &str,
    size: u32,
    encoding: &str,
) -> BaseTypeId {
    if let Some(existing) = base_types
        .iter()
        .find(|base| base.name == name && base.size == size && base.encoding == encoding)
    {
        return existing.id;
    }
    let mut unique = name.to_string();
    let mut suffix = 2;
    while base_types.iter().any(|base| base.name == unique) {
        unique = format!("{name}_{suffix}");
        suffix += 1;
    }
    let id = BaseTypeId(
        base_types
            .iter()
            .map(|base| base.id.get())
            .max()
            .map(|high| high + 1)
            .unwrap_or(0),
    );
    base_types.push(BaseType {
        id,
        name: unique,
        size,
        encoding: encoding.into(),
    });
    id
}

#[derive(Serialize, Deserialize)]
struct SignalWire {
    id: IsignalId,
    name: String,
    #[serde(default)]
    system_signal: Option<SystemSignalId>,
    /// Flattened `I-SIGNAL-TO-I-PDU-MAPPING`.
    #[serde(default = "missing_pdu")]
    pdu: PduId,
    #[serde(default)]
    start_bit: u32,
    #[serde(default = "default_pdu_byte_order")]
    byte_order: ByteOrder,
    #[serde(default)]
    update_bit: Option<u32>,
    length: u32,
    #[serde(default)]
    init_value: Option<f64>,
    signed: bool,
    factor: f64,
    offset: f64,
    min: Option<f64>,
    max: Option<f64>,
    #[serde(default)]
    min_open: bool,
    #[serde(default)]
    max_open: bool,
    unit: Option<String>,
    #[serde(default)]
    compu_method: Option<CompuMethodId>,
    #[serde(default)]
    values: Vec<(i64, String)>,
    #[serde(default)]
    base_type: Option<String>,
    #[serde(default)]
    structured_type: Option<String>,
    comment: Option<String>,
    #[serde(default)]
    duplicate_of: Option<IsignalId>,
    #[serde(default)]
    senders: Vec<EcuId>,
}

#[derive(Serialize, Deserialize)]
struct FrameWire {
    id: FrameId,
    name: String,
    can_id: u32,
    network: NetworkId,
    /// Flattened `PDU-TO-FRAME-MAPPING`.
    #[serde(default = "missing_pdu")]
    pdu: PduId,
    #[serde(default)]
    pdu_start_position: u32,
    #[serde(default = "default_pdu_byte_order")]
    pdu_byte_order: ByteOrder,
    length: u32,
    cycle_ms: Option<u32>,
    #[serde(default)]
    extended: bool,
    #[serde(default)]
    can_fd: bool,
    #[serde(default)]
    ethernet: Option<EthernetFrame>,
    /// FlexRay schedule; `None` for CAN and Ethernet frames.
    #[serde(default)]
    flexray: Option<FlexRayFrame>,
    /// All PDU-to-frame mappings. FlexRay frames may carry several PDUs;
    /// `pdu`/`pdu_start_position` remain the legacy single-PDU projection.
    #[serde(default)]
    pdus: Vec<FramePduWire>,
    /// VLAN carrying the Ethernet frame triggering; `None` is untagged.
    #[serde(default)]
    vlan_id: Option<u16>,
    #[serde(default)]
    senders: Vec<EcuId>,
}

#[derive(Clone, Serialize, Deserialize)]
struct FramePduWire {
    pdu: PduId,
    #[serde(default)]
    start_position: u32,
    #[serde(default = "default_pdu_byte_order")]
    byte_order: ByteOrder,
}

fn missing_ecu() -> EcuId {
    EcuId::NONE
}

/// Flattened shape of one `CONTAINED-PDU-TRIGGERING-REF` in a saved project.
#[derive(Serialize, Deserialize)]
struct ContainedPduWire {
    pdu: PduId,
    #[serde(default)]
    header_id: u32,
    #[serde(default)]
    offset: u32,
}

#[derive(Serialize, Deserialize)]
struct PduWire {
    id: PduId,
    name: String,
    length: u32,
    #[serde(default)]
    frame: Option<FrameId>,
    #[serde(default = "missing_ecu")]
    sender: EcuId,
    #[serde(default)]
    senders: Vec<EcuId>,
    #[serde(default)]
    receivers: Vec<EcuId>,
    #[serde(default)]
    signals: Vec<IsignalId>,
    #[serde(default)]
    kind: PduKind,
    #[serde(default)]
    header_type: ContainerHeaderType,
    #[serde(default)]
    selector: Option<SelectorField>,
    #[serde(default)]
    contained: Vec<ContainedPduWire>,
    #[serde(default)]
    container: Option<PduId>,
    #[serde(default)]
    multiplexed_parent: Option<PduId>,
    #[serde(default)]
    multiplexed_parts: Vec<MultiplexedPartWire>,
    #[serde(default)]
    secured: Option<SecuredPdu>,
    #[serde(default)]
    secured_payload: Option<PduId>,
    #[serde(default)]
    secured_parent: Option<PduId>,
}

#[derive(Serialize, Deserialize)]
struct MultiplexedPartWire {
    pdu: PduId,
    #[serde(default)]
    selector_code: Option<u32>,
    #[serde(default)]
    initial: bool,
}

#[derive(Serialize, Deserialize)]
struct SignalGroupWire {
    id: SignalGroupId,
    name: String,
    #[serde(default)]
    signals: Vec<IsignalId>,
    #[serde(default)]
    senders: Vec<EcuId>,
}

#[derive(Serialize, Deserialize)]
struct EcuVlanConfigWire {
    network: NetworkId,
    #[serde(default)]
    vlans: Vec<u16>,
    #[serde(default)]
    default_vlan: Option<u16>,
}

#[derive(Serialize, Deserialize)]
struct EcuWire {
    id: EcuId,
    name: String,
    #[serde(default)]
    ethernet_mac: Option<String>,
    #[serde(default)]
    networks: Vec<NetworkId>,
    /// Per-Ethernet-network coupling-port configuration.
    #[serde(default)]
    vlan_configs: Vec<EcuVlanConfigWire>,
}

#[derive(Serialize, Deserialize)]
struct NetworkWire {
    id: NetworkId,
    name: String,
    cluster: String,
    medium: String,
    #[serde(default)]
    can_fd: bool,
    #[serde(default)]
    data_rate: Option<u64>,
    /// Legacy single-VLAN projection, kept for older saved projects.
    #[serde(default)]
    vlan_id: Option<u16>,
    #[serde(default)]
    vlans: Vec<u16>,
    #[serde(default)]
    physical_layer: Option<EthernetPhysicalLayer>,
    #[serde(default)]
    flexray: Option<FlexRayCluster>,
    #[serde(default)]
    ecus: Vec<EcuId>,
}

#[derive(Serialize, Deserialize)]
struct CommWire {
    ecus: Vec<EcuWire>,
    networks: Vec<NetworkWire>,
    frames: Vec<FrameWire>,
    pdus: Vec<PduWire>,
    signals: Vec<SignalWire>,
    #[serde(default)]
    base_types: Vec<BaseType>,
    #[serde(default)]
    system_signals: Vec<SystemSignal>,
    groups: Vec<SignalGroupWire>,
    #[serde(default)]
    units: Vec<Unit>,
    #[serde(default)]
    compu_methods: Vec<CompuMethod>,
    #[serde(default)]
    secure_authentication_props: Vec<SecureAuthenticationProps>,
    #[serde(default)]
    secure_freshness_props: Vec<SecureFreshnessProps>,
    #[serde(default)]
    descriptions: Vec<Description>,
    #[serde(default)]
    socket_addresses: Vec<SocketAddress>,
    #[serde(default)]
    soad_bundles: Vec<SoAdBundle>,
    #[serde(default)]
    gateway_routes: Vec<GatewayRoute>,
    #[serde(default)]
    someip_services: Vec<SomeIpService>,
}

impl From<&Comm> for CommWire {
    fn from(comm: &Comm) -> Self {
        let signals = comm
            .signals
            .iter()
            .map(|signal| {
                let mapping = comm.isignal_pdu_mapping(signal.id);
                SignalWire {
                    id: signal.id,
                    name: signal.name.clone(),
                    system_signal: signal.system_signal,
                    pdu: mapping
                        .map(|mapping| mapping.pdu)
                        .unwrap_or_else(missing_pdu),
                    start_bit: mapping.map(|mapping| mapping.start_bit).unwrap_or(0),
                    byte_order: mapping
                        .map(|mapping| mapping.byte_order)
                        .unwrap_or(ByteOrder::LeastSignificantFirst),
                    update_bit: mapping.and_then(|mapping| mapping.update_bit),
                    length: signal.length,
                    init_value: signal.init_value,
                    signed: signal.signed,
                    factor: signal.factor,
                    offset: signal.offset,
                    min: signal.min,
                    max: signal.max,
                    min_open: signal.min_open,
                    max_open: signal.max_open,
                    unit: signal.unit.clone(),
                    compu_method: signal.compu_method,
                    values: signal.values.clone(),
                    base_type: signal
                        .base_type
                        .and_then(|id| comm.base_type(id))
                        .map(|base| base.name.clone()),
                    structured_type: signal.structured_type.clone(),
                    comment: signal.comment.clone(),
                    duplicate_of: signal.duplicate_of,
                    senders: comm.signal_relation_senders(signal.id),
                }
            })
            .collect();
        let frames = comm
            .frames
            .iter()
            .map(|frame| {
                let mappings: Vec<FramePduWire> = comm
                    .frame_pdu_mappings
                    .iter()
                    .filter(|mapping| mapping.frame == frame.id)
                    .map(|mapping| FramePduWire {
                        pdu: mapping.pdu,
                        start_position: mapping.start_position,
                        byte_order: mapping.byte_order,
                    })
                    .collect();
                let mapping = comm.frame_pdu_mapping(frame.id);
                FrameWire {
                    id: frame.id,
                    name: frame.name.clone(),
                    can_id: frame.can_id,
                    network: frame.network,
                    pdu: mapping
                        .map(|mapping| mapping.pdu)
                        .unwrap_or_else(missing_pdu),
                    pdu_start_position: mapping.map(|mapping| mapping.start_position).unwrap_or(0),
                    pdu_byte_order: mapping
                        .map(|mapping| mapping.byte_order)
                        .unwrap_or(ByteOrder::LeastSignificantFirst),
                    length: frame.length,
                    cycle_ms: frame.cycle_ms,
                    extended: frame.extended,
                    can_fd: frame.can_fd,
                    ethernet: frame.ethernet.clone(),
                    flexray: frame.flexray.clone(),
                    pdus: mappings,
                    vlan_id: frame.vlan_id,
                    senders: comm.frame_relation_senders(frame.id),
                }
            })
            .collect();
        Self {
            ecus: comm
                .ecus
                .iter()
                .map(|ecu| EcuWire {
                    id: ecu.id,
                    name: ecu.name.clone(),
                    ethernet_mac: ecu.ethernet_mac.clone(),
                    networks: comm.networks_of_ecu(ecu.id),
                    vlan_configs: comm
                        .networks_of_ecu(ecu.id)
                        .into_iter()
                        .filter(|network| {
                            comm.network(*network).is_some_and(|network| {
                                network.medium.eq_ignore_ascii_case("Ethernet")
                            })
                        })
                        .map(|network| EcuVlanConfigWire {
                            network,
                            vlans: comm.ecu_vlans(ecu.id, network),
                            default_vlan: comm.default_vlan(ecu.id, network),
                        })
                        .collect(),
                })
                .collect(),
            networks: comm
                .networks
                .iter()
                .map(|network| NetworkWire {
                    id: network.id,
                    name: network.name.clone(),
                    cluster: network.cluster.clone(),
                    medium: network.medium.clone(),
                    can_fd: network.can_fd,
                    data_rate: network.data_rate,
                    vlan_id: network.vlans.first().copied(),
                    vlans: network.vlans.clone(),
                    physical_layer: network.physical_layer,
                    flexray: network.flexray.clone(),
                    ecus: comm.ecus_of_network(network.id),
                })
                .collect(),
            frames,
            pdus: comm
                .pdus
                .iter()
                .map(|pdu| PduWire {
                    id: pdu.id,
                    name: pdu.name.clone(),
                    length: pdu.length,
                    frame: comm.pdu_frame(pdu.id),
                    sender: comm
                        .pdu_relation_senders(pdu.id)
                        .first()
                        .copied()
                        .unwrap_or(EcuId::NONE),
                    senders: comm.pdu_relation_senders(pdu.id),
                    receivers: comm.pdu_relation_receivers(pdu.id),
                    signals: comm.pdu_direct_signal_ids(pdu.id),
                    kind: pdu.kind,
                    header_type: pdu.header_type,
                    selector: pdu.selector.clone(),
                    contained: comm
                        .container_mappings(pdu.id)
                        .into_iter()
                        .map(|mapping| ContainedPduWire {
                            pdu: mapping.pdu,
                            header_id: mapping.header_id,
                            offset: mapping.offset,
                        })
                        .collect(),
                    container: comm.pdu_container(pdu.id),
                    multiplexed_parent: comm.multiplexed_parent(pdu.id),
                    multiplexed_parts: comm
                        .multiplexed_parts(pdu.id)
                        .into_iter()
                        .map(|part| MultiplexedPartWire {
                            pdu: part.part,
                            selector_code: part.selector_code,
                            initial: part.initial,
                        })
                        .collect(),
                    secured: pdu.secured.clone(),
                    secured_payload: comm.secured_payload(pdu.id),
                    secured_parent: comm.secured_parent(pdu.id),
                })
                .collect(),
            signals,
            base_types: comm.base_types.clone(),
            system_signals: comm.system_signals.clone(),
            groups: comm
                .groups
                .iter()
                .map(|group| SignalGroupWire {
                    id: group.id,
                    name: group.name.clone(),
                    signals: comm.group_members(group.id),
                    senders: comm.group_relation_senders(group.id),
                })
                .collect(),
            units: comm.units.clone(),
            compu_methods: comm.compu_methods.clone(),
            secure_authentication_props: comm.secure_authentication_props.clone(),
            secure_freshness_props: comm.secure_freshness_props.clone(),
            descriptions: comm.descriptions.clone(),
            socket_addresses: comm.socket_addresses.clone(),
            soad_bundles: comm.soad_bundles.clone(),
            gateway_routes: comm.gateway_routes.clone(),
            someip_services: comm.someip_services.clone(),
        }
    }
}

impl From<CommWire> for Comm {
    fn from(wire: CommWire) -> Self {
        let mut base_types = BaseType::platform_catalog();
        let mut base_names: HashMap<String, BaseTypeId> = base_types
            .iter()
            .map(|base| (base.name.clone(), base.id))
            .collect();
        if !wire.base_types.is_empty() {
            base_types.clear();
            base_names.clear();
            for base in wire.base_types {
                let id =
                    ensure_base_type_in(&mut base_types, &base.name, base.size, &base.encoding);
                base_names.insert(base.name, id);
            }
        }
        let connector_types: HashMap<NetworkId, EcuConnectorType> = wire
            .networks
            .iter()
            .map(|network| {
                let connector = if network.medium.eq_ignore_ascii_case("Ethernet") {
                    EcuConnectorType::Ethernet
                } else if network.medium.contains("LIN") {
                    EcuConnectorType::Lin
                } else if network.medium.contains("Flex") {
                    EcuConnectorType::FlexRay
                } else {
                    EcuConnectorType::Can
                };
                (network.id, connector)
            })
            .collect();
        let mut ecu_network_relations = vec![];
        let mut pending_vlan_configs: Vec<(EcuId, NetworkId, Vec<u16>, Option<u16>)> = vec![];
        let ecus = wire
            .ecus
            .into_iter()
            .map(|ecu| {
                for network in &ecu.networks {
                    let id = EcuNetworkRelationId(ecu_network_relations.len() as u32);
                    ecu_network_relations.push(EcuNetworkRelation {
                        id,
                        ecu: ecu.id,
                        network: *network,
                        connector_type: connector_types
                            .get(network)
                            .copied()
                            .unwrap_or(EcuConnectorType::Can),
                        default_vlan: None,
                    });
                }
                for config in ecu.vlan_configs {
                    pending_vlan_configs.push((
                        ecu.id,
                        config.network,
                        config.vlans,
                        config.default_vlan,
                    ));
                }
                Ecu {
                    id: ecu.id,
                    name: ecu.name,
                    ethernet_mac: ecu.ethernet_mac,
                }
            })
            .collect();
        let networks: Vec<Network> = wire
            .networks
            .into_iter()
            .map(|network| {
                let mut vlans = if network.vlans.is_empty() {
                    network.vlan_id.into_iter().collect()
                } else {
                    network.vlans
                };
                vlans.retain(|id| *id <= 4095);
                vlans.sort_unstable();
                vlans.dedup();
                Network {
                    id: network.id,
                    name: network.name,
                    cluster: network.cluster,
                    medium: network.medium,
                    can_fd: network.can_fd,
                    data_rate: network.data_rate,
                    vlans,
                    physical_layer: network.physical_layer,
                    flexray: network.flexray,
                }
            })
            .collect();
        let mut ecu_vlan_memberships: Vec<EcuVlanMembership> = vec![];
        let mut configured: Vec<(EcuId, NetworkId)> = vec![];
        for (ecu, network, vlans, default) in pending_vlan_configs {
            let Some(item) = networks.iter().find(|item| item.id == network) else {
                continue;
            };
            if !item.medium.eq_ignore_ascii_case("Ethernet")
                || !ecu_network_relations
                    .iter()
                    .any(|relation| relation.ecu == ecu && relation.network == network)
            {
                continue;
            }
            configured.retain(|pair| *pair != (ecu, network));
            configured.push((ecu, network));
            ecu_vlan_memberships
                .retain(|membership| !(membership.ecu == ecu && membership.network == network));
            let mut vlans: Vec<u16> = vlans
                .into_iter()
                .filter(|vlan| item.vlans.contains(vlan))
                .collect();
            vlans.sort_unstable();
            vlans.dedup();
            for vlan in &vlans {
                let id = EcuVlanMembershipId(ecu_vlan_memberships.len() as u32);
                ecu_vlan_memberships.push(EcuVlanMembership {
                    id,
                    ecu,
                    network,
                    vlan: *vlan,
                });
            }
            let default = match default {
                Some(vlan) if vlans.contains(&vlan) => Some(vlan),
                Some(_) => vlans.first().copied(),
                None => None,
            };
            if let Some(relation) = ecu_network_relations
                .iter_mut()
                .find(|relation| relation.ecu == ecu && relation.network == network)
            {
                relation.default_vlan = default;
            }
        }
        for relation in &mut ecu_network_relations {
            let Some(item) = networks.iter().find(|item| item.id == relation.network) else {
                continue;
            };
            if !item.medium.eq_ignore_ascii_case("Ethernet")
                || configured.contains(&(relation.ecu, relation.network))
            {
                continue;
            }
            // A saved project from before per-ECU VLANs, or any wire without
            // coupling-port data, keeps the old all-VLANs behaviour.
            for vlan in &item.vlans {
                let id = EcuVlanMembershipId(ecu_vlan_memberships.len() as u32);
                ecu_vlan_memberships.push(EcuVlanMembership {
                    id,
                    ecu: relation.ecu,
                    network: relation.network,
                    vlan: *vlan,
                });
            }
            relation.default_vlan = item.vlans.first().copied();
        }
        let mut isignal_pdu_mappings = vec![];
        let mut signal_ecu_relations = vec![];
        let signals = wire
            .signals
            .into_iter()
            .map(|signal| {
                if !signal.pdu.is_none() {
                    isignal_pdu_mappings.push(IsignalPduMapping {
                        id: IsignalPduMappingId(isignal_pdu_mappings.len() as u32),
                        isignal: signal.id,
                        pdu: signal.pdu,
                        start_bit: signal.start_bit,
                        byte_order: signal.byte_order,
                        update_bit: signal.update_bit,
                    });
                }
                for ecu in signal.senders {
                    let id = SignalEcuRelationId(signal_ecu_relations.len() as u32);
                    signal_ecu_relations.push(SignalEcuRelation {
                        id,
                        isignal: signal.id,
                        ecu,
                    });
                }
                let base_type = signal.base_type.map(|name| {
                    if let Some(id) = base_names.get(&name) {
                        *id
                    } else {
                        let (size, encoding) = platform_shape(&name);
                        let id = ensure_base_type_in(&mut base_types, &name, size, encoding);
                        base_names.insert(name, id);
                        id
                    }
                });
                Signal {
                    id: signal.id,
                    name: signal.name,
                    system_signal: signal.system_signal,
                    length: signal.length,
                    init_value: signal.init_value,
                    signed: signal.signed,
                    factor: signal.factor,
                    offset: signal.offset,
                    min: signal.min,
                    max: signal.max,
                    min_open: signal.min_open,
                    max_open: signal.max_open,
                    unit: signal.unit,
                    compu_method: signal.compu_method,
                    values: signal.values,
                    base_type,
                    structured_type: signal.structured_type,
                    comment: signal.comment,
                    duplicate_of: signal.duplicate_of,
                }
            })
            .collect();
        let mut frame_pdu_mappings = vec![];
        let mut frame_ecu_relations = vec![];
        let frames = wire
            .frames
            .into_iter()
            .map(|frame| {
                let mut mappings = frame.pdus;
                if mappings.is_empty() && !frame.pdu.is_none() {
                    mappings.push(FramePduWire {
                        pdu: frame.pdu,
                        start_position: frame.pdu_start_position,
                        byte_order: frame.pdu_byte_order,
                    });
                }
                for mapping in mappings {
                    frame_pdu_mappings.push(FramePduMapping {
                        id: FramePduMappingId(frame_pdu_mappings.len() as u32),
                        frame: frame.id,
                        pdu: mapping.pdu,
                        start_position: mapping.start_position,
                        byte_order: mapping.byte_order,
                    });
                }
                for ecu in frame.senders {
                    let id = FrameEcuRelationId(frame_ecu_relations.len() as u32);
                    frame_ecu_relations.push(FrameEcuRelation {
                        id,
                        frame: frame.id,
                        ecu,
                        role: RelationRole::Sender,
                    });
                }
                Frame {
                    id: frame.id,
                    name: frame.name,
                    can_id: frame.can_id,
                    network: frame.network,
                    length: frame.length,
                    cycle_ms: frame.cycle_ms,
                    extended: frame.extended,
                    can_fd: frame.can_fd,
                    ethernet: frame.ethernet,
                    flexray: frame.flexray,
                    vlan_id: frame.vlan_id,
                }
            })
            .collect();
        let mut pdu_ecu_relations = vec![];
        let mut contained_pdu_mappings = vec![];
        let mut multiplexed_pdu_parts = vec![];
        let mut secured_pdu_payloads = vec![];
        let mut declared_containers = vec![];
        let mut declared_multiplexed_parents = vec![];
        let mut declared_frames = vec![];
        let pdus = wire
            .pdus
            .into_iter()
            .map(|pdu| {
                for ecu in pdu.senders {
                    let id = PduEcuRelationId(pdu_ecu_relations.len() as u32);
                    pdu_ecu_relations.push(PduEcuRelation {
                        id,
                        pdu: pdu.id,
                        ecu,
                        role: RelationRole::Sender,
                    });
                }
                for ecu in pdu.receivers {
                    let id = PduEcuRelationId(pdu_ecu_relations.len() as u32);
                    pdu_ecu_relations.push(PduEcuRelation {
                        id,
                        pdu: pdu.id,
                        ecu,
                        role: RelationRole::Receiver,
                    });
                }
                for mapping in pdu.contained {
                    let id = ContainedPduMappingId(contained_pdu_mappings.len() as u32);
                    contained_pdu_mappings.push(ContainedPduMapping {
                        id,
                        container: pdu.id,
                        pdu: mapping.pdu,
                        header_id: mapping.header_id,
                        offset: mapping.offset,
                    });
                }
                if let Some(container) = pdu.container {
                    declared_containers.push((pdu.id, container));
                }
                for part in pdu.multiplexed_parts {
                    let id = MultiplexedPduPartId(multiplexed_pdu_parts.len() as u32);
                    multiplexed_pdu_parts.push(MultiplexedPduPart {
                        id,
                        pdu: pdu.id,
                        part: part.pdu,
                        selector_code: part.selector_code,
                        initial: part.initial,
                    });
                }
                if let Some(parent) = pdu.multiplexed_parent {
                    declared_multiplexed_parents.push((pdu.id, parent));
                }
                if let Some(payload) = pdu.secured_payload {
                    let id = SecuredPduPayloadId(secured_pdu_payloads.len() as u32);
                    secured_pdu_payloads.push(SecuredPduPayload {
                        id,
                        secured: pdu.id,
                        payload,
                    });
                }
                if let Some(frame) = pdu.frame {
                    declared_frames.push((pdu.id, frame));
                }
                Pdu {
                    id: pdu.id,
                    name: pdu.name,
                    length: pdu.length,
                    kind: pdu.kind,
                    header_type: pdu.header_type,
                    selector: pdu.selector,
                    secured: pdu.secured,
                }
            })
            .collect();
        for (part, parent) in declared_multiplexed_parents {
            if multiplexed_pdu_parts
                .iter()
                .any(|mapping| mapping.part == part)
            {
                continue;
            }
            let id = MultiplexedPduPartId(multiplexed_pdu_parts.len() as u32);
            multiplexed_pdu_parts.push(MultiplexedPduPart {
                id,
                pdu: parent,
                part,
                selector_code: None,
                initial: false,
            });
        }
        for (pdu, frame) in declared_frames {
            if frame_pdu_mappings.iter().any(|mapping| mapping.pdu == pdu) {
                continue;
            }
            let id = FramePduMappingId(frame_pdu_mappings.len() as u32);
            frame_pdu_mappings.push(FramePduMapping {
                id,
                frame,
                pdu,
                start_position: 0,
                byte_order: ByteOrder::LeastSignificantFirst,
            });
        }
        for (pdu, container) in declared_containers {
            if contained_pdu_mappings
                .iter()
                .any(|mapping| mapping.pdu == pdu)
            {
                continue;
            }
            let id = ContainedPduMappingId(contained_pdu_mappings.len() as u32);
            contained_pdu_mappings.push(ContainedPduMapping {
                id,
                container,
                pdu,
                header_id: 0,
                offset: 0,
            });
        }
        let mut signal_group_ecu_relations = vec![];
        let mut signal_group_members = vec![];
        let groups = wire
            .groups
            .into_iter()
            .map(|group| {
                for ecu in group.senders {
                    let id = SignalGroupEcuRelationId(signal_group_ecu_relations.len() as u32);
                    signal_group_ecu_relations.push(SignalGroupEcuRelation {
                        id,
                        group: group.id,
                        ecu,
                    });
                }
                for isignal in group.signals {
                    let id = SignalGroupMemberId(signal_group_members.len() as u32);
                    signal_group_members.push(SignalGroupMember {
                        id,
                        group: group.id,
                        isignal,
                    });
                }
                SignalGroup {
                    id: group.id,
                    name: group.name,
                }
            })
            .collect();
        Comm {
            ecus,
            networks,
            frames,
            pdus,
            signals,
            base_types,
            frame_pdu_mappings,
            isignal_pdu_mappings,
            contained_pdu_mappings,
            multiplexed_pdu_parts,
            secured_pdu_payloads,
            secure_authentication_props: wire.secure_authentication_props,
            secure_freshness_props: wire.secure_freshness_props,
            system_signals: wire.system_signals,
            groups,
            signal_group_members,
            ecu_network_relations,
            ecu_vlan_memberships,
            frame_ecu_relations,
            pdu_ecu_relations,
            signal_ecu_relations,
            signal_group_ecu_relations,
            units: wire.units,
            compu_methods: wire.compu_methods,
            descriptions: wire.descriptions,
            socket_addresses: wire.socket_addresses,
            soad_bundles: wire.soad_bundles,
            gateway_routes: wire.gateway_routes,
            someip_services: wire.someip_services,
        }
    }
}

impl Serialize for Comm {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        CommWire::from(self).serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for Comm {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        CommWire::deserialize(deserializer).map(Comm::from)
    }
}

impl Default for Comm {
    fn default() -> Self {
        Self {
            ecus: vec![],
            networks: vec![],
            frames: vec![],
            pdus: vec![],
            signals: vec![],
            base_types: BaseType::platform_catalog(),
            frame_pdu_mappings: vec![],
            isignal_pdu_mappings: vec![],
            contained_pdu_mappings: vec![],
            multiplexed_pdu_parts: vec![],
            secured_pdu_payloads: vec![],
            secure_authentication_props: vec![],
            secure_freshness_props: vec![],
            system_signals: vec![],
            groups: vec![],
            signal_group_members: vec![],
            ecu_network_relations: vec![],
            ecu_vlan_memberships: vec![],
            descriptions: vec![],
            frame_ecu_relations: vec![],
            pdu_ecu_relations: vec![],
            signal_ecu_relations: vec![],
            signal_group_ecu_relations: vec![],
            units: vec![],
            compu_methods: vec![],
            socket_addresses: vec![],
            soad_bundles: vec![],
            gateway_routes: vec![],
            someip_services: vec![],
        }
    }
}

impl Comm {
    pub fn base_type(&self, id: impl Into<BaseTypeId>) -> Option<&BaseType> {
        let id = id.into();
        self.base_types.iter().find(|base| base.id == id)
    }

    pub fn base_type_by_name(&self, name: &str) -> Option<&BaseType> {
        self.base_types.iter().find(|base| base.name == name)
    }

    pub fn base_type_by_platform(&self, platform: &str) -> Option<&BaseType> {
        self.base_types
            .iter()
            .find(|base| base.platform_name().as_deref() == Some(platform))
    }

    /// Add a declaration to the catalog, reusing an entry with the same name and
    /// shape. A different type that reuses a name gets a numeric suffix so the
    /// written file keeps unique short names.
    pub fn ensure_base_type(&mut self, name: &str, size: u32, encoding: &str) -> BaseTypeId {
        ensure_base_type_in(&mut self.base_types, name, size, encoding)
    }

    pub fn ensure_platform_base(&mut self, name: &str) -> Option<BaseTypeId> {
        if !known_base(name) {
            return None;
        }
        let (size, encoding) = platform_shape(name);
        Some(self.ensure_base_type(name, size, encoding))
    }

    /// How much matrix a read produced, before any interface model exists.
    pub fn counts(&self) -> Counts {
        Counts {
            ecus: self.ecus.len(),
            networks: self.networks.len(),
            frames: self.frames.len(),
            pdus: self.pdus.len(),
            signals: self.signals.len(),
            groups: self.groups.len(),
            interfaces: 0,
            elements: 0,
            types: 0,
        }
    }
    /// A loaded matrix always has signals; that is what "nothing imported yet"
    /// means. The source file name is separate: a sample model has one too.
    pub fn is_empty(&self) -> bool {
        self.signals.is_empty() && self.pdus.is_empty() && self.ecus.is_empty()
    }

    fn find<T, Id: PartialEq>(items: &[T], id: Id, get: impl Fn(&T) -> Id) -> Option<&T> {
        items.iter().find(|item| get(*item) == id)
    }

    pub fn ecu(&self, id: impl Into<EcuId>) -> Option<&Ecu> {
        Self::find(&self.ecus, id.into(), |e| e.id)
    }
    pub fn network(&self, id: impl Into<NetworkId>) -> Option<&Network> {
        Self::find(&self.networks, id.into(), |n| n.id)
    }
    pub fn frame(&self, id: impl Into<FrameId>) -> Option<&Frame> {
        Self::find(&self.frames, id.into(), |f| f.id)
    }
    pub fn pdu(&self, id: impl Into<PduId>) -> Option<&Pdu> {
        Self::find(&self.pdus, id.into(), |p| p.id)
    }
    pub fn signal(&self, id: impl Into<IsignalId>) -> Option<&Signal> {
        Self::find(&self.signals, id.into(), |s| s.id)
    }
    pub fn group(&self, id: impl Into<SignalGroupId>) -> Option<&SignalGroup> {
        Self::find(&self.groups, id.into(), |g| g.id)
    }
    pub fn system_signal(&self, id: impl Into<SystemSignalId>) -> Option<&SystemSignal> {
        Self::find(&self.system_signals, id.into(), |s| s.id)
    }
    pub fn frame_pdu_mapping(&self, frame_id: impl Into<FrameId>) -> Option<&FramePduMapping> {
        let frame_id = frame_id.into();
        self.frame_pdu_mappings
            .iter()
            .find(|mapping| mapping.frame == frame_id)
    }
    pub fn frame_pdu_mapping_mut(
        &mut self,
        frame_id: impl Into<FrameId>,
    ) -> Option<&mut FramePduMapping> {
        let frame_id = frame_id.into();
        self.frame_pdu_mappings
            .iter_mut()
            .find(|mapping| mapping.frame == frame_id)
    }
    pub fn isignal_pdu_mapping(
        &self,
        signal_id: impl Into<IsignalId>,
    ) -> Option<&IsignalPduMapping> {
        let signal_id = signal_id.into();
        self.isignal_pdu_mappings
            .iter()
            .find(|mapping| mapping.isignal == signal_id)
    }
    pub fn isignal_pdu_mapping_mut(
        &mut self,
        signal_id: impl Into<IsignalId>,
    ) -> Option<&mut IsignalPduMapping> {
        let signal_id = signal_id.into();
        self.isignal_pdu_mappings
            .iter_mut()
            .find(|mapping| mapping.isignal == signal_id)
    }
    pub fn frame_pdu_id(&self, frame_id: impl Into<FrameId>) -> Option<PduId> {
        self.frame_pdu_mapping(frame_id)
            .map(|mapping| mapping.pdu)
            .filter(|id| self.pdu(*id).is_some())
    }
    pub fn signal_pdu_id(&self, signal_id: impl Into<IsignalId>) -> Option<PduId> {
        self.isignal_pdu_mapping(signal_id)
            .map(|mapping| mapping.pdu)
            .filter(|id| self.pdu(*id).is_some())
    }
    pub fn signal_start_bit(&self, signal_id: impl Into<IsignalId>) -> Option<u32> {
        self.isignal_pdu_mapping(signal_id)
            .map(|mapping| mapping.start_bit)
    }
    pub fn signal_byte_order(&self, signal_id: impl Into<IsignalId>) -> Option<ByteOrder> {
        self.isignal_pdu_mapping(signal_id)
            .map(|mapping| mapping.byte_order)
    }
    pub fn signal_update_bit(&self, signal_id: impl Into<IsignalId>) -> Option<u32> {
        self.isignal_pdu_mapping(signal_id)
            .and_then(|mapping| mapping.update_bit)
    }
    pub fn system_signal_by_name(&self, name: &str) -> Option<&SystemSignal> {
        self.system_signals
            .iter()
            .find(|system| system.name.eq_ignore_ascii_case(name.trim()))
    }
    /// Every I-Signal that instantiates this logical signal. More than one is
    /// fan-out: the same meaning carried in several PDUs.
    pub fn system_signal_instances(
        &self,
        system_signal: impl Into<SystemSignalId>,
    ) -> Vec<&Signal> {
        let system_signal = system_signal.into();
        self.signals
            .iter()
            .filter(|signal| signal.system_signal == Some(system_signal))
            .collect()
    }
    /// The logical signal an I-Signal belongs to. An I-Signal without a stated
    /// SystemSignal is its own logical signal.
    pub fn system_signal_of(&self, signal_id: impl Into<IsignalId>) -> Option<&SystemSignal> {
        let signal = self.signal(signal_id)?;
        signal
            .system_signal
            .and_then(|id| self.system_signal(id))
            .or_else(|| self.system_signal_by_name(&signal.name))
    }
    /// All I-Signal instances that share this I-Signal's logical signal.
    pub fn fanout_of(&self, signal_id: impl Into<IsignalId>) -> Vec<&Signal> {
        let Some(signal) = self.signal(signal_id) else {
            return vec![];
        };
        match signal.system_signal {
            Some(id) => self.system_signal_instances(id),
            None => vec![signal],
        }
    }
    /// Sender ECUs of the logical signal: the union over every PDU instance.
    pub fn system_signal_senders(&self, signal_id: impl Into<IsignalId>) -> Vec<EcuId> {
        let signal_id = signal_id.into();
        let mut senders: Vec<EcuId> = self
            .fanout_of(signal_id)
            .into_iter()
            .flat_map(|signal| self.signal_senders(signal.id))
            .collect();
        senders.sort_unstable();
        senders.dedup();
        senders
    }
    /// Receivers of the logical signal: the union over every PDU instance.
    pub fn system_signal_receivers(&self, signal_id: impl Into<IsignalId>) -> Vec<EcuId> {
        let signal_id = signal_id.into();
        let mut receivers: Vec<EcuId> = self
            .fanout_of(signal_id)
            .into_iter()
            .flat_map(|signal| self.signal_receivers(signal.id))
            .collect();
        receivers.sort_unstable();
        receivers.dedup();
        receivers
    }

    pub fn ecu_mut(&mut self, id: impl Into<EcuId>) -> Option<&mut Ecu> {
        let id = id.into();
        self.ecus.iter_mut().find(|ecu| ecu.id == id)
    }
    pub fn network_mut(&mut self, id: impl Into<NetworkId>) -> Option<&mut Network> {
        let id = id.into();
        self.networks.iter_mut().find(|network| network.id == id)
    }
    pub fn frame_mut(&mut self, id: impl Into<FrameId>) -> Option<&mut Frame> {
        let id = id.into();
        self.frames.iter_mut().find(|frame| frame.id == id)
    }
    pub fn pdu_mut(&mut self, id: impl Into<PduId>) -> Option<&mut Pdu> {
        let id = id.into();
        self.pdus.iter_mut().find(|pdu| pdu.id == id)
    }
    pub fn signal_mut(&mut self, id: impl Into<IsignalId>) -> Option<&mut Signal> {
        let id = id.into();
        self.signals.iter_mut().find(|signal| signal.id == id)
    }
    pub fn group_mut(&mut self, id: impl Into<SignalGroupId>) -> Option<&mut SignalGroup> {
        let id = id.into();
        self.groups.iter_mut().find(|group| group.id == id)
    }

    pub fn pdu_of(&self, signal_id: impl Into<IsignalId>) -> Option<PduId> {
        self.signal_pdu_id(signal_id)
    }

    /// The frame a PDU travels in: the frame stated by its frame mapping, or the
    /// frame mapping of the container it is nested in. A contained PDU has no
    /// frame of its own.
    pub fn carrying_frame(&self, pdu_id: impl Into<PduId>) -> Option<FrameId> {
        let pdu_id = pdu_id.into();
        self.frame_pdu_mappings
            .iter()
            .find(|mapping| mapping.pdu == pdu_id)
            .map(|mapping| mapping.frame)
            .or_else(|| {
                self.contained_mapping(pdu_id)
                    .map(|mapping| mapping.container)
                    .and_then(|container| self.carrying_frame(container))
            })
            .or_else(|| {
                self.multiplexed_parent(pdu_id)
                    .and_then(|parent| self.carrying_frame(parent))
            })
            .or_else(|| {
                self.secured_parent(pdu_id)
                    .and_then(|secured| self.carrying_frame(secured))
            })
    }

    /// The static and dynamic child PDUs of a MultiplexedIPdu, in declared order.
    pub fn multiplexed_parts(&self, pdu_id: impl Into<PduId>) -> Vec<&MultiplexedPduPart> {
        let pdu_id = pdu_id.into();
        self.multiplexed_pdu_parts
            .iter()
            .filter(|part| part.pdu == pdu_id)
            .collect()
    }

    /// The MultiplexedIPdu a child PDU belongs to, when it is a static or
    /// dynamic part.
    pub fn multiplexed_parent(&self, pdu_id: impl Into<PduId>) -> Option<PduId> {
        let pdu_id = pdu_id.into();
        self.multiplexed_pdu_parts
            .iter()
            .find(|part| part.part == pdu_id)
            .map(|part| part.pdu)
    }

    /// `(child, selector code, initial)` records of a multiplexed PDU.
    pub fn replace_multiplexed_parts(&mut self, pdu: PduId, parts: &[(PduId, Option<u32>, bool)]) {
        self.multiplexed_pdu_parts
            .retain(|mapping| mapping.pdu != pdu);
        for (part, selector_code, initial) in parts {
            self.multiplexed_pdu_parts
                .retain(|mapping| mapping.part != *part);
            let id = MultiplexedPduPartId(
                self.multiplexed_pdu_parts
                    .iter()
                    .map(|mapping| mapping.id.get())
                    .max()
                    .map(|high| high + 1)
                    .unwrap_or(0),
            );
            self.multiplexed_pdu_parts.push(MultiplexedPduPart {
                id,
                pdu,
                part: *part,
                selector_code: *selector_code,
                initial: *initial,
            });
        }
    }

    /// The payload PDU a SecuredIPdu protects.
    pub fn secured_payload(&self, secured: impl Into<PduId>) -> Option<PduId> {
        let secured = secured.into();
        self.secured_pdu_payloads
            .iter()
            .find(|mapping| mapping.secured == secured)
            .map(|mapping| mapping.payload)
    }

    /// The SecuredIPdu a PDU is the payload of.
    pub fn secured_parent(&self, pdu_id: impl Into<PduId>) -> Option<PduId> {
        let pdu_id = pdu_id.into();
        self.secured_pdu_payloads
            .iter()
            .find(|mapping| mapping.payload == pdu_id)
            .map(|mapping| mapping.secured)
    }

    /// Set or clear the payload association of one SecuredIPdu. A payload can
    /// belong to at most one SecuredIPdu.
    pub fn replace_secured_payload(&mut self, secured: PduId, payload: Option<PduId>) {
        self.secured_pdu_payloads
            .retain(|mapping| mapping.secured != secured);
        let Some(payload) = payload else {
            return;
        };
        self.secured_pdu_payloads
            .retain(|mapping| mapping.payload != payload);
        let id = SecuredPduPayloadId(
            self.secured_pdu_payloads
                .iter()
                .map(|mapping| mapping.id.get())
                .max()
                .map(|high| high + 1)
                .unwrap_or(0),
        );
        self.secured_pdu_payloads.push(SecuredPduPayload {
            id,
            secured,
            payload,
        });
    }

    pub fn secure_authentication(
        &self,
        id: impl Into<SecureAuthenticationPropsId>,
    ) -> Option<&SecureAuthenticationProps> {
        let id = id.into();
        self.secure_authentication_props
            .iter()
            .find(|props| props.id == id)
    }

    pub fn secure_freshness(
        &self,
        id: impl Into<SecureFreshnessPropsId>,
    ) -> Option<&SecureFreshnessProps> {
        let id = id.into();
        self.secure_freshness_props
            .iter()
            .find(|props| props.id == id)
    }

    /// The `CONTAINED-PDU-TRIGGERING-REF` records of a ContainerIPdu, in
    /// declared order.
    pub fn container_mappings(&self, container_id: impl Into<PduId>) -> Vec<&ContainedPduMapping> {
        let container_id = container_id.into();
        self.contained_pdu_mappings
            .iter()
            .filter(|mapping| mapping.container == container_id)
            .collect()
    }

    /// The triggering record that places a PDU inside its container.
    pub fn contained_mapping(&self, pdu_id: impl Into<PduId>) -> Option<&ContainedPduMapping> {
        let pdu_id = pdu_id.into();
        self.contained_pdu_mappings
            .iter()
            .find(|mapping| mapping.pdu == pdu_id)
    }

    /// The ContainerIPdu a PDU is carried by, from the triggering record.
    pub fn pdu_container(&self, pdu_id: impl Into<PduId>) -> Option<PduId> {
        self.contained_mapping(pdu_id)
            .map(|mapping| mapping.container)
    }

    /// The signal PDUs a container carries, in its declared order.
    pub fn container_pdus(&self, container_id: impl Into<PduId>) -> Vec<&Pdu> {
        self.container_mappings(container_id)
            .into_iter()
            .filter_map(|mapping| self.pdu(mapping.pdu))
            .collect()
    }

    /// The signals mapped directly to a PDU, in mapping order. A container has
    /// none; its signals belong to its contained PDUs.
    pub fn pdu_direct_signal_ids(&self, pdu_id: impl Into<PduId>) -> Vec<IsignalId> {
        let pdu_id = pdu_id.into();
        let mut signals: Vec<IsignalId> = vec![];
        for mapping in self
            .isignal_pdu_mappings
            .iter()
            .filter(|mapping| mapping.pdu == pdu_id)
        {
            if !signals.contains(&mapping.isignal) {
                signals.push(mapping.isignal);
            }
        }
        signals
    }

    /// Every signal a PDU carries, from its `I-SIGNAL-TO-I-PDU-MAPPING` objects.
    /// A container sums its contained signal PDUs.
    pub fn pdu_signal_ids(&self, pdu_id: impl Into<PduId>) -> Vec<IsignalId> {
        let pdu_id = pdu_id.into();
        let Some(pdu) = self.pdu(pdu_id) else {
            return vec![];
        };
        let mut signals = self.pdu_direct_signal_ids(pdu_id);
        if pdu.kind == PduKind::Container {
            for child in self.container_pdus(pdu_id) {
                for id in self.pdu_signal_ids(child.id) {
                    if !signals.contains(&id) {
                        signals.push(id);
                    }
                }
            }
        } else if pdu.kind == PduKind::Multiplexed {
            for part in self.multiplexed_parts(pdu_id) {
                for id in self.pdu_signal_ids(part.part) {
                    if !signals.contains(&id) {
                        signals.push(id);
                    }
                }
            }
        } else if pdu.kind == PduKind::Secured
            && !pdu
                .secured
                .as_ref()
                .is_some_and(|secured| secured.use_as_cryptographic_ipdu)
        {
            if let Some(payload) = self.secured_payload(pdu_id) {
                for id in self.pdu_signal_ids(payload) {
                    if !signals.contains(&id) {
                        signals.push(id);
                    }
                }
            }
        }
        signals
    }

    /// The PDUs a frame carries, from its `PDU-TO-FRAME-MAPPING` objects.
    pub fn frame_pdus(&self, frame_id: impl Into<FrameId>) -> Vec<&Pdu> {
        let frame_id = frame_id.into();
        let mut ids: Vec<PduId> = self
            .frame_pdu_mappings
            .iter()
            .filter(|mapping| mapping.frame == frame_id)
            .map(|mapping| mapping.pdu)
            .collect();
        ids.sort_unstable();
        ids.dedup();
        ids.into_iter().filter_map(|id| self.pdu(id)).collect()
    }

    /// The frame a PDU travels in, from its `PDU-TO-FRAME-MAPPING`.
    pub fn pdu_frame(&self, pdu_id: impl Into<PduId>) -> Option<FrameId> {
        let pdu_id = pdu_id.into();
        self.frame_pdu_mappings
            .iter()
            .find(|mapping| mapping.pdu == pdu_id)
            .map(|mapping| mapping.frame)
    }

    /// I-Signals belonging to one signal group.
    pub fn group_members(&self, group: impl Into<SignalGroupId>) -> Vec<IsignalId> {
        let group = group.into();
        let mut members: Vec<IsignalId> = self
            .signal_group_members
            .iter()
            .filter(|member| member.group == group)
            .map(|member| member.isignal)
            .collect();
        members.sort_unstable();
        members.dedup();
        members
    }

    /// Signal groups one I-Signal belongs to.
    pub fn groups_of_signal(&self, isignal: impl Into<IsignalId>) -> Vec<SignalGroupId> {
        let isignal = isignal.into();
        let mut groups: Vec<SignalGroupId> = self
            .signal_group_members
            .iter()
            .filter(|member| member.isignal == isignal)
            .map(|member| member.group)
            .collect();
        groups.sort_unstable();
        groups.dedup();
        groups
    }

    /// Replace the member list of one signal group.
    pub fn replace_group_members(&mut self, group: SignalGroupId, members: &[IsignalId]) {
        self.signal_group_members
            .retain(|member| member.group != group);
        for isignal in members {
            let id = SignalGroupMemberId(
                self.signal_group_members
                    .iter()
                    .map(|member| member.id.get())
                    .max()
                    .map(|high| high + 1)
                    .unwrap_or(0),
            );
            self.signal_group_members.push(SignalGroupMember {
                id,
                group,
                isignal: *isignal,
            });
        }
    }

    /// Replace the contained signal PDUs of one container from its triggering
    /// records. A signal PDU belongs to at most one container.
    pub fn replace_container_pdus(&mut self, container: PduId, items: &[(PduId, u32, u32)]) {
        self.contained_pdu_mappings
            .retain(|mapping| mapping.container != container);
        for (pdu, header_id, offset) in items {
            self.contained_pdu_mappings
                .retain(|mapping| mapping.pdu != *pdu);
            let id = ContainedPduMappingId(
                self.contained_pdu_mappings
                    .iter()
                    .map(|mapping| mapping.id.get())
                    .max()
                    .map(|high| high + 1)
                    .unwrap_or(0),
            );
            self.contained_pdu_mappings.push(ContainedPduMapping {
                id,
                container,
                pdu: *pdu,
                header_id: *header_id,
                offset: *offset,
            });
        }
    }

    /// Networks one ECU is attached to.
    pub fn networks_of_ecu(&self, ecu: impl Into<EcuId>) -> Vec<NetworkId> {
        let ecu = ecu.into();
        let mut networks: Vec<NetworkId> = self
            .ecu_network_relations
            .iter()
            .filter(|relation| relation.ecu == ecu)
            .map(|relation| relation.network)
            .collect();
        networks.sort_unstable();
        networks.dedup();
        networks
    }

    /// ECUs attached to one network.
    pub fn ecus_of_network(&self, network: impl Into<NetworkId>) -> Vec<EcuId> {
        let network = network.into();
        let mut ecus: Vec<EcuId> = self
            .ecu_network_relations
            .iter()
            .filter(|relation| relation.network == network)
            .map(|relation| relation.ecu)
            .collect();
        ecus.sort_unstable();
        ecus.dedup();
        ecus
    }

    /// The `DESC` text of one object. Signals keep theirs in `Signal.comment`
    /// because that is the field the reader and writer already carry.
    pub fn description(&self, key: Key) -> Option<&str> {
        if key.kind == Kind::Signal {
            return self.signal(key.id)?.comment.as_deref();
        }
        self.descriptions
            .iter()
            .find(|description| description.object == key)
            .map(|description| description.text.as_str())
    }

    /// Replace the `DESC` text of one object; an empty text removes it.
    pub fn set_description(&mut self, key: Key, text: Option<&str>) {
        let text = text.map(str::trim).filter(|text| !text.is_empty());
        if key.kind == Kind::Signal {
            if let Some(signal) = self.signal_mut(key.id) {
                signal.comment = text.map(str::to_string);
            }
            return;
        }
        self.descriptions
            .retain(|description| description.object != key);
        if let Some(text) = text {
            self.descriptions.push(Description {
                object: key,
                text: text.to_string(),
            });
        }
    }

    /// VLAN memberships of one ECU on one network, sorted and unique.
    pub fn ecu_vlans(&self, ecu: impl Into<EcuId>, network: impl Into<NetworkId>) -> Vec<u16> {
        let ecu = ecu.into();
        let network = network.into();
        let mut vlans: Vec<u16> = self
            .ecu_vlan_memberships
            .iter()
            .filter(|membership| membership.ecu == ecu && membership.network == network)
            .map(|membership| membership.vlan)
            .collect();
        vlans.sort_unstable();
        vlans.dedup();
        vlans
    }

    /// The CouplingPort default VLAN of one ECU on one network.
    pub fn default_vlan(
        &self,
        ecu: impl Into<EcuId>,
        network: impl Into<NetworkId>,
    ) -> Option<u16> {
        let (ecu, network) = (ecu.into(), network.into());
        self.ecu_network_relations
            .iter()
            .find(|relation| relation.ecu == ecu && relation.network == network)
            .and_then(|relation| relation.default_vlan)
    }

    /// Replace the VLAN memberships of one ECU on one network.
    pub fn set_ecu_vlans(
        &mut self,
        ecu: impl Into<EcuId>,
        network: impl Into<NetworkId>,
        vlans: &[u16],
    ) {
        let (ecu, network) = (ecu.into(), network.into());
        self.ecu_vlan_memberships
            .retain(|membership| !(membership.ecu == ecu && membership.network == network));
        let mut vlans = vlans.to_vec();
        vlans.sort_unstable();
        vlans.dedup();
        for vlan in vlans {
            let id = EcuVlanMembershipId(
                self.ecu_vlan_memberships
                    .iter()
                    .map(|membership| membership.id.get())
                    .max()
                    .map(|high| high + 1)
                    .unwrap_or(0),
            );
            self.ecu_vlan_memberships.push(EcuVlanMembership {
                id,
                ecu,
                network,
                vlan,
            });
        }
    }

    pub fn set_default_vlan(
        &mut self,
        ecu: impl Into<EcuId>,
        network: impl Into<NetworkId>,
        vlan: Option<u16>,
    ) {
        let (ecu, network) = (ecu.into(), network.into());
        if let Some(relation) = self
            .ecu_network_relations
            .iter_mut()
            .find(|relation| relation.ecu == ecu && relation.network == network)
        {
            relation.default_vlan = vlan;
        }
    }

    /// Add one ECU-network connector if the matrix does not already have it.
    pub fn ensure_ecu_network(&mut self, ecu: EcuId, network: NetworkId) -> bool {
        if self
            .ecu_network_relations
            .iter()
            .any(|relation| relation.ecu == ecu && relation.network == network)
        {
            return false;
        }
        let Some(item) = self.network(network) else {
            return false;
        };
        let connector_type = EcuConnectorType::of(item);
        let id = EcuNetworkRelationId(
            self.ecu_network_relations
                .iter()
                .map(|relation| relation.id.get())
                .max()
                .map(|high| high + 1)
                .unwrap_or(0),
        );
        self.ecu_network_relations.push(EcuNetworkRelation {
            id,
            ecu,
            network,
            connector_type,
            default_vlan: None,
        });
        true
    }

    /// Keep memberships valid after a network's VLAN list changes. New VLANs
    /// are added to every ECU that already participates in that network, so a
    /// newly configured VLAN does not silently lose its senders and receivers.
    pub fn sync_network_vlans(&mut self, network: NetworkId, previous: &[u16]) {
        let Some(current) = self.network(network).map(|item| item.vlans.clone()) else {
            return;
        };
        let added: Vec<u16> = current
            .iter()
            .copied()
            .filter(|vlan| !previous.contains(vlan))
            .collect();
        for ecu in self.ecus_of_network(network) {
            let mut members = self.ecu_vlans(ecu, network);
            members.retain(|vlan| current.contains(vlan));
            let participated = !members.is_empty() || self.default_vlan(ecu, network).is_some();
            if participated {
                for vlan in &added {
                    if !members.contains(vlan) {
                        members.push(*vlan);
                    }
                }
            }
            members.sort_unstable();
            members.dedup();
            self.set_ecu_vlans(ecu, network, &members);
            let mut default = self.default_vlan(ecu, network);
            if default.is_some_and(|vlan| !members.contains(&vlan)) {
                default = members.first().copied();
            }
            self.set_default_vlan(ecu, network, default);
        }
    }

    /// Remove all coupling-port VLAN state from a network that stops being
    /// Ethernet.
    pub fn clear_network_vlans(&mut self, network: NetworkId) {
        self.ecu_vlan_memberships
            .retain(|membership| membership.network != network);
        for relation in self
            .ecu_network_relations
            .iter_mut()
            .filter(|relation| relation.network == network)
        {
            relation.default_vlan = None;
        }
    }

    /// Replace the network membership of one ECU. A newly attached Ethernet
    /// network starts with all its VLANs and the first one as default.
    pub fn replace_ecu_networks(&mut self, ecu: EcuId, networks: &[NetworkId]) {
        let previous: HashMap<NetworkId, Option<u16>> = self
            .ecu_network_relations
            .iter()
            .filter(|relation| relation.ecu == ecu)
            .map(|relation| (relation.network, relation.default_vlan))
            .collect();
        self.ecu_vlan_memberships
            .retain(|membership| membership.ecu != ecu || networks.contains(&membership.network));
        self.ecu_network_relations
            .retain(|relation| relation.ecu != ecu);
        for network in networks {
            let Some(item) = self.network(*network) else {
                continue;
            };
            let connector_type = EcuConnectorType::of(item);
            let vlans = item.vlans.clone();
            let existing = previous.contains_key(network);
            let id = EcuNetworkRelationId(
                self.ecu_network_relations
                    .iter()
                    .map(|relation| relation.id.get())
                    .max()
                    .map(|high| high + 1)
                    .unwrap_or(0),
            );
            self.ecu_network_relations.push(EcuNetworkRelation {
                id,
                ecu,
                network: *network,
                connector_type,
                default_vlan: previous.get(network).copied().flatten(),
            });
            if !existing {
                self.set_ecu_vlans(ecu, *network, &vlans);
                self.set_default_vlan(ecu, *network, vlans.first().copied());
            } else {
                let members = self.ecu_vlans(ecu, *network);
                let default = self.default_vlan(ecu, *network);
                if default.is_some_and(|vlan| !members.contains(&vlan)) {
                    self.set_default_vlan(ecu, *network, members.first().copied());
                }
            }
        }
    }

    /// Replace the ECU membership of one network. A newly attached ECU starts
    /// with all VLANs and the first one as default; detached ECUs lose their
    /// coupling-port configuration.
    pub fn replace_network_ecus(&mut self, network: NetworkId, ecus: &[EcuId]) {
        let previous: HashMap<EcuId, Option<u16>> = self
            .ecu_network_relations
            .iter()
            .filter(|relation| relation.network == network)
            .map(|relation| (relation.ecu, relation.default_vlan))
            .collect();
        let connector_type = self
            .network(network)
            .map(EcuConnectorType::of)
            .unwrap_or(EcuConnectorType::Can);
        let vlans = self
            .network(network)
            .map(|item| item.vlans.clone())
            .unwrap_or_default();
        self.ecu_vlan_memberships
            .retain(|membership| membership.network != network || ecus.contains(&membership.ecu));
        self.ecu_network_relations
            .retain(|relation| relation.network != network);
        for ecu in ecus {
            let existed = previous.contains_key(ecu);
            let id = EcuNetworkRelationId(
                self.ecu_network_relations
                    .iter()
                    .map(|relation| relation.id.get())
                    .max()
                    .map(|high| high + 1)
                    .unwrap_or(0),
            );
            self.ecu_network_relations.push(EcuNetworkRelation {
                id,
                ecu: *ecu,
                network,
                connector_type,
                default_vlan: previous.get(ecu).copied().flatten(),
            });
            if !existed {
                self.set_ecu_vlans(*ecu, network, &vlans);
                self.set_default_vlan(*ecu, network, vlans.first().copied());
            } else {
                let members = self.ecu_vlans(*ecu, network);
                let default = self.default_vlan(*ecu, network);
                if default.is_some_and(|vlan| !members.contains(&vlan)) {
                    self.set_default_vlan(*ecu, network, members.first().copied());
                }
            }
        }
    }

    /// Sender ECUs recorded for one frame.
    pub fn frame_relation_senders(&self, frame_id: impl Into<FrameId>) -> Vec<EcuId> {
        let frame_id = frame_id.into();
        let mut senders: Vec<EcuId> = self
            .frame_ecu_relations
            .iter()
            .filter(|relation| relation.frame == frame_id && relation.role == RelationRole::Sender)
            .map(|relation| relation.ecu)
            .collect();
        senders.sort_unstable();
        senders.dedup();
        senders
    }

    /// Sender ECUs recorded for one PDU.
    pub fn pdu_relation_senders(&self, pdu_id: impl Into<PduId>) -> Vec<EcuId> {
        let pdu_id = pdu_id.into();
        let mut senders: Vec<EcuId> = self
            .pdu_ecu_relations
            .iter()
            .filter(|relation| relation.pdu == pdu_id && relation.role == RelationRole::Sender)
            .map(|relation| relation.ecu)
            .collect();
        senders.sort_unstable();
        senders.dedup();
        senders
    }

    /// Receiver ECUs recorded for one PDU.
    pub fn pdu_relation_receivers(&self, pdu_id: impl Into<PduId>) -> Vec<EcuId> {
        let pdu_id = pdu_id.into();
        let mut receivers: Vec<EcuId> = self
            .pdu_ecu_relations
            .iter()
            .filter(|relation| relation.pdu == pdu_id && relation.role == RelationRole::Receiver)
            .map(|relation| relation.ecu)
            .collect();
        receivers.sort_unstable();
        receivers.dedup();
        receivers
    }

    /// Sender overrides recorded for one I-Signal.
    pub fn signal_relation_senders(&self, signal_id: impl Into<IsignalId>) -> Vec<EcuId> {
        let signal_id = signal_id.into();
        let mut senders: Vec<EcuId> = self
            .signal_ecu_relations
            .iter()
            .filter(|relation| relation.isignal == signal_id)
            .map(|relation| relation.ecu)
            .collect();
        senders.sort_unstable();
        senders.dedup();
        senders
    }

    /// Senders recorded for one signal group.
    pub fn group_relation_senders(&self, group_id: impl Into<SignalGroupId>) -> Vec<EcuId> {
        let group_id = group_id.into();
        let mut senders: Vec<EcuId> = self
            .signal_group_ecu_relations
            .iter()
            .filter(|relation| relation.group == group_id)
            .map(|relation| relation.ecu)
            .collect();
        senders.sort_unstable();
        senders.dedup();
        senders
    }

    /// Add one ECU direction for a PDU when it is not recorded yet.
    pub fn ensure_pdu_ecu(&mut self, pdu: PduId, ecu: EcuId, role: RelationRole) {
        if self
            .pdu_ecu_relations
            .iter()
            .any(|relation| relation.pdu == pdu && relation.ecu == ecu && relation.role == role)
        {
            return;
        }
        let id = PduEcuRelationId(
            self.pdu_ecu_relations
                .iter()
                .map(|relation| relation.id.get())
                .max()
                .map(|high| high + 1)
                .unwrap_or(0),
        );
        self.pdu_ecu_relations
            .push(PduEcuRelation { id, pdu, ecu, role });
    }

    /// Replace the ECU directions recorded for one PDU.
    pub fn replace_pdu_ecus(&mut self, pdu: PduId, senders: &[EcuId], receivers: &[EcuId]) {
        self.pdu_ecu_relations
            .retain(|relation| relation.pdu != pdu);
        for ecu in senders {
            let id = PduEcuRelationId(
                self.pdu_ecu_relations
                    .iter()
                    .map(|relation| relation.id.get())
                    .max()
                    .map(|high| high + 1)
                    .unwrap_or(0),
            );
            self.pdu_ecu_relations.push(PduEcuRelation {
                id,
                pdu,
                ecu: *ecu,
                role: RelationRole::Sender,
            });
        }
        for ecu in receivers {
            let id = PduEcuRelationId(
                self.pdu_ecu_relations
                    .iter()
                    .map(|relation| relation.id.get())
                    .max()
                    .map(|high| high + 1)
                    .unwrap_or(0),
            );
            self.pdu_ecu_relations.push(PduEcuRelation {
                id,
                pdu,
                ecu: *ecu,
                role: RelationRole::Receiver,
            });
        }
    }

    /// Replace the sender ECUs recorded for one frame.
    pub fn replace_frame_senders(&mut self, frame: FrameId, senders: &[EcuId]) {
        self.frame_ecu_relations
            .retain(|relation| relation.frame != frame);
        for ecu in senders {
            let id = FrameEcuRelationId(
                self.frame_ecu_relations
                    .iter()
                    .map(|relation| relation.id.get())
                    .max()
                    .map(|high| high + 1)
                    .unwrap_or(0),
            );
            self.frame_ecu_relations.push(FrameEcuRelation {
                id,
                frame,
                ecu: *ecu,
                role: RelationRole::Sender,
            });
        }
    }

    /// Replace the sender override recorded for one I-Signal.
    pub fn replace_signal_senders(&mut self, isignal: IsignalId, senders: &[EcuId]) {
        self.signal_ecu_relations
            .retain(|relation| relation.isignal != isignal);
        for ecu in senders {
            let id = SignalEcuRelationId(
                self.signal_ecu_relations
                    .iter()
                    .map(|relation| relation.id.get())
                    .max()
                    .map(|high| high + 1)
                    .unwrap_or(0),
            );
            self.signal_ecu_relations.push(SignalEcuRelation {
                id,
                isignal,
                ecu: *ecu,
            });
        }
    }

    /// Replace the shared sender list recorded for one signal group.
    pub fn replace_group_senders(&mut self, group: SignalGroupId, senders: &[EcuId]) {
        self.signal_group_ecu_relations
            .retain(|relation| relation.group != group);
        for ecu in senders {
            let id = SignalGroupEcuRelationId(
                self.signal_group_ecu_relations
                    .iter()
                    .map(|relation| relation.id.get())
                    .max()
                    .map(|high| high + 1)
                    .unwrap_or(0),
            );
            self.signal_group_ecu_relations
                .push(SignalGroupEcuRelation {
                    id,
                    group,
                    ecu: *ecu,
                });
        }
    }

    /// ECUs that transmit a frame. An explicit frame relation wins; otherwise
    /// the senders of its PDUs define the frame's senders.
    pub fn frame_senders(&self, frame_id: impl Into<FrameId>) -> Vec<EcuId> {
        let frame_id = frame_id.into();
        let mut senders = self.frame_relation_senders(frame_id);
        if senders.is_empty() {
            senders = self
                .frame_pdus(frame_id)
                .into_iter()
                .flat_map(|pdu| self.pdu_senders(pdu.id))
                .collect();
        }
        senders.sort_unstable();
        senders.dedup();
        senders
    }

    /// ECUs that receive a frame: the union of its PDUs' receivers. A container
    /// contributes its own receivers and those of its contained PDUs.
    pub fn frame_receivers(&self, frame_id: impl Into<FrameId>) -> Vec<EcuId> {
        let frame_id = frame_id.into();
        let mut receivers: Vec<EcuId> = self
            .frame_pdus(frame_id)
            .into_iter()
            .flat_map(|pdu| self.pdu_receivers(pdu.id))
            .collect();
        receivers.sort_unstable();
        receivers.dedup();
        receivers
    }

    /// ECUs that transmit a PDU, from its PDU-group relations. A contained PDU
    /// falls back to its container, and a container adds its contained PDUs.
    pub fn pdu_senders(&self, pdu_id: impl Into<PduId>) -> Vec<EcuId> {
        let pdu_id = pdu_id.into();
        let Some(pdu) = self.pdu(pdu_id) else {
            return vec![];
        };
        let mut senders = self.pdu_relation_senders(pdu_id);
        if pdu.kind == PduKind::Container {
            for child in self.container_pdus(pdu_id) {
                senders.extend(self.pdu_relation_senders(child.id));
            }
        } else if pdu.kind == PduKind::Multiplexed {
            for part in self.multiplexed_parts(pdu_id) {
                senders.extend(self.pdu_relation_senders(part.part));
            }
        } else if pdu.kind == PduKind::Secured
            && let Some(payload) = self.secured_payload(pdu_id)
            && self
                .pdu(payload)
                .is_some_and(|payload| payload.kind != PduKind::Secured)
        {
            senders.extend(self.pdu_senders(payload));
        }
        if senders.is_empty()
            && let Some(container) = self.pdu_container(pdu_id).and_then(|id| self.pdu(id))
        {
            senders = self.pdu_relation_senders(container.id);
            for child in self.container_pdus(container.id) {
                senders.extend(self.pdu_relation_senders(child.id));
            }
        }
        if senders.is_empty()
            && let Some(parent) = self.multiplexed_parent(pdu_id)
        {
            senders = self.pdu_relation_senders(parent);
        }
        if senders.is_empty()
            && let Some(secured) = self.secured_parent(pdu_id)
        {
            senders = self.pdu_relation_senders(secured);
        }
        senders.sort_unstable();
        senders.dedup();
        senders
    }

    /// ECUs that receive a PDU. A contained PDU with no relation falls back to
    /// its container; a container unions its own receivers with its PDUs'.
    pub fn pdu_receivers(&self, pdu_id: impl Into<PduId>) -> Vec<EcuId> {
        let pdu_id = pdu_id.into();
        let Some(pdu) = self.pdu(pdu_id) else {
            return vec![];
        };
        let mut receivers = self.pdu_relation_receivers(pdu_id);
        if pdu.kind == PduKind::Container {
            for child in self.container_pdus(pdu_id) {
                receivers.extend(self.pdu_relation_receivers(child.id));
            }
        } else if pdu.kind == PduKind::Multiplexed {
            for part in self.multiplexed_parts(pdu_id) {
                receivers.extend(self.pdu_relation_receivers(part.part));
            }
        } else if pdu.kind == PduKind::Secured
            && let Some(payload) = self.secured_payload(pdu_id)
            && self
                .pdu(payload)
                .is_some_and(|payload| payload.kind != PduKind::Secured)
        {
            receivers.extend(self.pdu_receivers(payload));
        }
        if receivers.is_empty()
            && let Some(container) = self.pdu_container(pdu_id).and_then(|id| self.pdu(id))
        {
            receivers = self.pdu_relation_receivers(container.id);
            for child in self.container_pdus(container.id) {
                receivers.extend(self.pdu_relation_receivers(child.id));
            }
        }
        if receivers.is_empty()
            && let Some(parent) = self.multiplexed_parent(pdu_id)
        {
            receivers = self.pdu_relation_receivers(parent);
        }
        if receivers.is_empty()
            && let Some(secured) = self.secured_parent(pdu_id)
        {
            receivers = self.pdu_relation_receivers(secured);
        }
        receivers.sort_unstable();
        receivers.dedup();
        receivers
    }

    /// The ECU-to-ECU communication matrix, one message per frame
    /// (`Frame_ECU_Relation`). A sender does not address itself, and frames
    /// missing a side are reported instead of being hidden.
    pub fn communication_matrix(&self) -> CommunicationMatrix {
        let mut links: BTreeMap<(EcuId, EcuId), Vec<MatrixMessage>> = BTreeMap::new();
        let mut matrix = CommunicationMatrix::default();
        for frame in &self.frames {
            let senders = self.frame_senders(frame.id);
            let receivers = self.frame_receivers(frame.id);
            if senders.is_empty() {
                matrix.without_sender.push(frame.id);
            }
            if receivers.is_empty() {
                matrix.without_receiver.push(frame.id);
            }
            let pdus = self.frame_pdus(frame.id);
            let mut payload = vec![];
            let mut signals = 0u32;
            for pdu in &pdus {
                payload.push(pdu.id);
                if pdu.kind == PduKind::Container {
                    for child in self.container_pdus(pdu.id) {
                        payload.push(child.id);
                    }
                } else if pdu.kind == PduKind::Multiplexed {
                    for part in self.multiplexed_parts(pdu.id) {
                        payload.push(part.part);
                    }
                } else if pdu.kind == PduKind::Secured
                    && !pdu
                        .secured
                        .as_ref()
                        .is_some_and(|secured| secured.use_as_cryptographic_ipdu)
                    && let Some(child) = self.secured_payload(pdu.id)
                {
                    payload.push(child);
                }
                signals += self.pdu_signal_ids(pdu.id).len() as u32;
            }
            payload.sort_unstable();
            payload.dedup();
            let message = MatrixMessage {
                frame: frame.id,
                bundle: None,
                network: self.network(frame.network).map(|network| network.id),
                pdus: payload,
                signals,
            };
            for &sender in &senders {
                if self.ecu(sender).is_none() {
                    continue;
                }
                for &receiver in &receivers {
                    if sender == receiver || self.ecu(receiver).is_none() {
                        continue;
                    }
                    let messages = links.entry((sender, receiver)).or_default();
                    if !messages.iter().any(|item| item.frame == frame.id) {
                        messages.push(message.clone());
                    }
                }
            }
        }
        // An Ethernet matrix may have no frames at all: the SoAd bundles and
        // their routed PDUs are then the messages between ECUs.
        for bundle in &self.soad_bundles {
            let mut pairs: BTreeMap<(EcuId, EcuId), (Vec<PduId>, u32)> = BTreeMap::new();
            let mut any_sender = false;
            let mut any_receiver = false;
            for route in &bundle.pdus {
                let Some(pdu) = self.pdu(route.pdu) else {
                    continue;
                };
                let senders = self.pdu_senders(route.pdu);
                let receivers = self.pdu_receivers(route.pdu);
                any_sender |= !senders.is_empty();
                any_receiver |= !receivers.is_empty();
                let mut payload = vec![pdu.id];
                if pdu.kind == PduKind::Container {
                    for child in self.container_pdus(pdu.id) {
                        payload.push(child.id);
                    }
                } else if pdu.kind == PduKind::Multiplexed {
                    for part in self.multiplexed_parts(pdu.id) {
                        payload.push(part.part);
                    }
                } else if pdu.kind == PduKind::Secured
                    && !pdu
                        .secured
                        .as_ref()
                        .is_some_and(|secured| secured.use_as_cryptographic_ipdu)
                    && let Some(child) = self.secured_payload(pdu.id)
                {
                    payload.push(child);
                }
                let signals = self.pdu_signal_ids(pdu.id).len() as u32;
                for &sender in &senders {
                    if self.ecu(sender).is_none() {
                        continue;
                    }
                    for &receiver in &receivers {
                        if sender == receiver || self.ecu(receiver).is_none() {
                            continue;
                        }
                        let slot = pairs.entry((sender, receiver)).or_default();
                        slot.0.extend(payload.iter().copied());
                        slot.1 += signals;
                    }
                }
            }
            if !any_sender {
                matrix.soad_without_sender.push(bundle.id);
            }
            if !any_receiver {
                matrix.soad_without_receiver.push(bundle.id);
            }
            for ((sender, receiver), (mut pdus, signals)) in pairs {
                pdus.sort_unstable();
                pdus.dedup();
                let message = MatrixMessage {
                    frame: FrameId::NONE,
                    bundle: Some(bundle.id),
                    network: bundle.network,
                    pdus,
                    signals,
                };
                let messages = links.entry((sender, receiver)).or_default();
                if !messages.iter().any(|item| item.bundle == Some(bundle.id)) {
                    messages.push(message);
                }
            }
        }
        matrix.links = links
            .into_iter()
            .map(|((sender, receiver), messages)| MatrixLink {
                sender,
                receiver,
                messages,
            })
            .collect();
        matrix
    }

    /// ECUs that transmit this signal. A grouped signal inherits its group's
    /// senders; otherwise the signal's own selection wins, then the PDU's.
    pub fn signal_senders(&self, signal_id: impl Into<IsignalId>) -> Vec<EcuId> {
        let signal_id = signal_id.into();
        let Some(pdu) = self.pdu_of(signal_id).and_then(|id| self.pdu(id)) else {
            return vec![];
        };
        if let Some(group) = self.groups_of_signal(signal_id).first().copied() {
            self.group_relation_senders(group)
        } else {
            let selected = self.signal_relation_senders(signal_id);
            if selected.is_empty() {
                self.pdu_senders(pdu.id)
            } else {
                selected
            }
        }
    }

    /// ECUs that receive this ISignal: its PDU decides them. A contained PDU
    /// falls back to its container. `system_signal_receivers` unions every
    /// I-Signal instance of the same logical signal.
    pub fn signal_receivers(&self, signal_id: impl Into<IsignalId>) -> Vec<EcuId> {
        self.pdu_of(signal_id)
            .map(|pdu| self.pdu_receivers(pdu))
            .unwrap_or_default()
    }

    /// ECUs that send / receive this signal, resolved through its PDU.
    pub fn peers_of(&self, signal_id: impl Into<IsignalId>) -> (Vec<String>, Vec<String>) {
        let signal_id = signal_id.into();
        let name = |id: EcuId| self.ecu(id).map(|e| e.name.clone()).unwrap_or_default();
        (
            self.signal_senders(signal_id)
                .into_iter()
                .map(name)
                .collect(),
            self.signal_receivers(signal_id)
                .into_iter()
                .map(name)
                .collect(),
        )
    }
}

// ---------------------------------------------------------------------------
// Interface model
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TypeCategory {
    Implementation,
    Application,
    Candidate,
}

impl TypeCategory {
    pub fn label(self) -> &'static str {
        match self {
            Self::Implementation => "Implementation",
            Self::Application => "Application",
            Self::Candidate => "Derived",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Unit {
    pub id: UnitId,
    pub short_name: String,
    pub long_name: String,
    pub display_name: String,
    pub factor_si_to_unit: f64,
    pub offset_si_to_unit: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CompuMethodCategory {
    Linear,
    TextTable,
    ScaleLinearAndTextTable,
}

impl CompuMethodCategory {
    pub fn label(self) -> &'static str {
        match self {
            Self::Linear => "Linear",
            Self::TextTable => "Text Table",
            Self::ScaleLinearAndTextTable => "Linear + Text Table",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CompuMethod {
    pub id: CompuMethodId,
    pub name: String,
    pub category: CompuMethodCategory,
    pub unit: Option<UnitId>,
    pub factor: f64,
    pub offset: f64,
    pub values: Vec<(i64, String)>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DataType {
    pub id: DataTypeId,
    pub name: String,
    pub category: TypeCategory,
    pub impl_type: String,
    pub size_bits: u32,
    pub unit: Option<String>,
    #[serde(default)]
    pub compu_method: Option<CompuMethodId>,
    /// The text table the type's signals carry (`0 = Off`), when enumerated.
    /// An enumerated type is written with a `TEXTTABLE` compu method, so the
    /// table is part of what makes the type what it is.
    #[serde(default)]
    pub values: Vec<(i64, String)>,
    /// Physical scaling the signals mapped onto this type carry, when present.
    pub factor: Option<f64>,
    pub offset: Option<f64>,
    /// True when the type is only a guess from bit length and needs a decision.
    pub needs_review: bool,
    /// True when the engineer changed the type by hand; regeneration keeps it.
    #[serde(default)]
    pub edited: bool,
    /// Human-readable `DESC` of the application type.
    #[serde(default)]
    pub comment: Option<String>,
}

impl DataType {
    /// Whether the exporter writes this type as an application type and
    /// therefore owes a `DATA-TYPE-MAP`. The writer, the export preview and the
    /// inspector all ask this, so they cannot promise different files.
    /// Generated types are always application types; an implementation type is
    /// only possible for a model saved under the old shared-type rules.
    pub fn needs_mapping(&self) -> bool {
        self.category == TypeCategory::Application
    }

    /// The AUTOSAR object the interface export writes for this type.
    pub fn export_form(&self) -> ExportForm {
        if self.needs_mapping() {
            ExportForm::ApplicationWithMapping
        } else if !self.values.is_empty()
            || self.unit.is_some()
            || self.factor.is_some()
            || self.offset.is_some()
        {
            ExportForm::ImplementationWithCompu
        } else {
            ExportForm::PlatformImplementation
        }
    }
}

/// What the interface export writes for one data type. The mapping set only
/// carries application types; a plain type points straight at a platform type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportForm {
    ApplicationWithMapping,
    ImplementationWithCompu,
    PlatformImplementation,
}

impl ExportForm {
    pub fn label(self) -> &'static str {
        match self {
            Self::ApplicationWithMapping => "Application type with a DATA-TYPE-MAP",
            Self::ImplementationWithCompu => "Implementation type with a compu method",
            Self::PlatformImplementation => "Platform implementation type",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DataElement {
    pub id: DataElementId,
    pub name: String,
    pub interface_id: InterfaceId,
    pub data_type: Option<DataTypeId>,
    pub source_signal: Option<IsignalId>,
    /// Initial value carried by the interface element, when the matrix states one.
    #[serde(default)]
    pub init_value: Option<f64>,
    pub access: String,
    pub status: GenStatus,
    pub note: Option<String>,
    /// Human-readable `DESC` of the data element.
    #[serde(default)]
    pub comment: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Interface {
    pub id: InterfaceId,
    pub name: String,
    pub package: String,
    pub elements: Vec<DataElementId>,
    pub source: String,
    /// True when the engineer renamed the interface by hand.
    #[serde(default)]
    pub edited: bool,
    /// Human-readable `DESC` of the interface.
    #[serde(default)]
    pub comment: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct IfModel {
    pub interfaces: Vec<Interface>,
    pub elements: Vec<DataElement>,
    pub types: Vec<DataType>,
}

impl IfModel {
    pub fn interface(&self, id: impl Into<InterfaceId>) -> Option<&Interface> {
        find(&self.interfaces, id.into(), |i| i.id)
    }
    pub fn element(&self, id: impl Into<DataElementId>) -> Option<&DataElement> {
        find(&self.elements, id.into(), |e| e.id)
    }
    pub fn element_mut(&mut self, id: impl Into<DataElementId>) -> Option<&mut DataElement> {
        let id = id.into();
        self.elements.iter_mut().find(|e| e.id == id)
    }
    pub fn data_type(&self, id: impl Into<DataTypeId>) -> Option<&DataType> {
        find(&self.types, id.into(), |t| t.id)
    }
}

// ---------------------------------------------------------------------------
// Mapping rules
// ---------------------------------------------------------------------------
// ---------------------------------------------------------------------------
// Diagnostics and logs
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Severity {
    Error,
    Warning,
    Info,
}

impl Severity {
    pub fn label(self) -> &'static str {
        match self {
            Self::Error => "Error",
            Self::Warning => "Warning",
            Self::Info => "Info",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Diagnostic {
    pub severity: Severity,
    pub code: String,
    pub message: String,
    pub object: Option<Key>,
    pub arxml_path: Option<String>,
    pub source_file: Option<String>,
    pub suggested_action: Option<String>,
    pub phase: Phase,
    /// The fix, when the tool can carry it out itself: the same button the report
    /// row offers, so the problem list is as actionable as the report.
    #[serde(default)]
    pub fix: Option<Fix>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Phase {
    Import,
    Generation,
    Validation,
    Export,
}

/// One grid's saved arrangement. Columns are named by their key, not their
/// position, so a table that gains or reorders a column keeps the settings that
/// still apply instead of sorting the wrong column.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PageLayout {
    pub page: String,
    /// `(column key, descending)`.
    pub sort: Option<(String, bool)>,
    /// The state chip left on, e.g. `Unmapped`.
    pub filter: Option<String>,
    /// `(column key, width in px)` as the operator dragged them.
    pub widths: Vec<(String, f32)>,
}

impl Diagnostic {
    pub fn new(severity: Severity, code: &str, message: impl Into<String>, phase: Phase) -> Self {
        Self {
            severity,
            code: code.into(),
            message: message.into(),
            object: None,
            arxml_path: None,
            source_file: None,
            suggested_action: None,
            phase,
            fix: None,
        }
    }

    pub fn object(mut self, object: Key) -> Self {
        self.object = Some(object);
        self
    }

    pub fn action(mut self, action: impl Into<String>) -> Self {
        self.suggested_action = Some(action.into());
        self
    }

    pub fn fix(mut self, fix: Fix) -> Self {
        self.fix = Some(fix);
        self
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct LogLine {
    pub text: String,
    pub phase: Phase,
}

// ---------------------------------------------------------------------------
// Project
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Counts {
    pub ecus: usize,
    pub networks: usize,
    pub frames: usize,
    pub pdus: usize,
    pub signals: usize,
    pub groups: usize,
    pub interfaces: usize,
    pub elements: usize,
    pub types: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize)]
pub enum Stage {
    #[default]
    Empty,
    Imported,
    Generated,
    Validated,
    Exported,
}

impl Stage {
    pub fn label(self) -> &'static str {
        match self {
            Self::Empty => "Nothing imported",
            Self::Imported => "Matrix imported",
            Self::Generated => "Interfaces generated",
            Self::Validated => "Validated",
            Self::Exported => "Exported",
        }
    }
}

/// One ARXML document the project was built from, kept in memory so further
/// files can be appended without re-reading or rewriting the current model.
#[derive(Clone, Debug)]
pub struct SourceDocument {
    pub name: String,
    pub text: std::sync::Arc<str>,
}

/// One supplier file that was compared and applied to the master matrix.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SupplierFileRecord {
    pub name: String,
    pub fingerprint: String,
    pub at: String,
    /// Counts from the comparison shown before the merge.
    pub added: usize,
    pub changed: usize,
    pub missing: usize,
    /// What this operation applied, e.g. `3 changed object(s)`.
    pub applied: String,
    /// Networks the supplier file contains, for per-network DBC delivery.
    #[serde(default)]
    pub networks: Vec<String>,
}

/// What an ARXML reader would produce in Phase 1.
#[derive(Clone, Default)]
pub struct Project {
    pub name: String,
    pub source_file: Option<String>,
    /// The ARXML texts the current matrix was read from. `Arc` keeps the
    /// 50-entry undo history cheap even when a matrix is several megabytes.
    pub source_documents: Vec<SourceDocument>,
    /// Absolute paths of the matrices that were read, in the order they were
    /// read, when a real file was read. A merge keeps every file, so a reopen can
    /// re-read the same matrix instead of only the first one.
    pub source_paths: Vec<std::path::PathBuf>,
    /// `(path, content fingerprint)` for each file in `source_paths`, so a reopen
    /// can tell the operator that the file on disk is no longer the copy the
    /// model was generated from.
    pub source_stamps: Vec<(String, String)>,
    /// Where the `.raproj` this project came from (or was saved to) lives.
    pub path: Option<std::path::PathBuf>,
    /// True while `comm` came from the built-in sample instead of a parsed file.
    pub mock: bool,
    pub stage: Stage,
    pub dirty: bool,
    pub comm: Comm,
    /// True once a matrix object was added, renamed or removed here. The matrix in
    /// this project is then the edited one, and the source files no longer describe
    /// what the operator is looking at.
    pub matrix_edited: bool,
    /// The name each renamed object had when the matrix was read, so the edit can be
    /// shown as one and put back. A deleted object's entry is dropped with it.
    pub matrix_origin: Vec<(Kind, u32, String)>,
    pub model: IfModel,
    /// Persistent state for the Phase 1+ dictionary, software, mapping and
    /// behavior domains. Kept separate from the communication snapshot and the
    /// generated interface projection.
    pub domains: ProjectDomains,
    /// Interface model captured at the last export or by hand, used to show
    /// what changed since the last handoff.
    pub mapping_baseline: Option<baseline::MappingBaseline>,
    pub rules: Rules,
    /// AUTOSAR schema release written into matrix and interface ARXML.
    pub schema: SchemaVersion,
    pub export_ecus: Vec<EcuId>,
    pub diagnostics: Vec<Diagnostic>,
    /// What the last `Generate interfaces` (or preview) decided, line by line.
    pub generation: Option<GenerationReport>,
    /// Data type names the engineer confirmed by hand. Generation clears the
    /// review flag for these, so the decision survives a regenerate.
    pub confirmed_types: Vec<String>,
    /// For objects read from a real matrix: the file and ARXML path each one
    /// came from. Rebuilt by every import, so it is never saved.
    pub provenance: std::collections::BTreeMap<Key, (String, String)>,
    /// What the last `Export ARXML` wrote, or why it wrote nothing.
    pub export_report: Option<crate::export::ExportReport>,
    /// What the last `Save Matrix` wrote, and what it could not carry over.
    pub matrix_report: Option<crate::matrix_write::MatrixReport>,
    /// Supplier files compared and applied to this project, newest first.
    pub supplier_files: Vec<SupplierFileRecord>,
    pub logs: Vec<LogLine>,
    pub last_export: Option<String>,
    /// How each grid was left — sorted by which column, which state chip is on,
    /// and the widths the operator dragged. Saved with the project so a reopen
    /// looks like the table they closed.
    pub layout: Vec<PageLayout>,
    /// Bumped by every change a view could be caching. Grids, the tree marks and
    /// the export plan rebuild only when this moves, so scrolling does not
    /// rebuild the whole model view.
    pub revision: u64,
}

impl Project {
    /// Record that something a view may have cached has changed.
    pub fn touch(&mut self) {
        self.revision += 1;
    }

    /// The name this matrix object had when the matrix was read, when it was renamed
    /// here. A reopen keeps the entry, so the edit is still visible as one.
    pub fn origin_name(&self, key: Key) -> Option<&str> {
        self.matrix_origin
            .iter()
            .find(|(kind, id, _)| *kind == key.kind && *id == key.id)
            .map(|(_, _, name)| name.as_str())
    }

    /// Remember the source name before the first rename of an object. A second rename
    /// keeps the original, so `Reset` still goes back to what the file said.
    pub fn note_origin(&mut self, key: Key, name: &str) {
        if self.origin_name(key).is_none() {
            self.matrix_origin
                .push((key.kind, key.id, name.to_string()));
        }
        self.matrix_edited = true;
    }

    pub fn is_empty(&self) -> bool {
        self.comm.is_empty()
    }

    /// Whether a report row's button would still change something. A report is a
    /// snapshot of one generation, so a row can outlive the state it was written
    /// for - and the same command run against a settled object would do the
    /// opposite of its label.
    pub fn fix_applies(&self, fix: Fix) -> bool {
        match fix {
            Fix::ConfirmType(id) => self
                .model
                .data_type(id)
                .is_some_and(|data_type| data_type.needs_review),
            Fix::ResetElement(id) => self
                .model
                .element(id)
                .is_some_and(|element| element.status == GenStatus::Modified),
        }
    }

    pub fn counts(&self) -> Counts {
        Counts {
            ecus: self.comm.ecus.len(),
            networks: self.comm.networks.len(),
            frames: self.comm.frames.len(),
            pdus: self.comm.pdus.len(),
            signals: self.comm.signals.len(),
            groups: self.comm.groups.len(),
            interfaces: self.model.interfaces.len(),
            elements: self.model.elements.len(),
            types: self.model.types.len(),
        }
    }

    pub fn problem_counts(&self) -> (usize, usize) {
        let errors = self
            .diagnostics
            .iter()
            .filter(|d| d.severity == Severity::Error)
            .count();
        let warnings = self
            .diagnostics
            .iter()
            .filter(|d| d.severity == Severity::Warning)
            .count();
        (errors, warnings)
    }

    pub fn log(&mut self, phase: Phase, text: impl Into<String>) {
        let stamp = crate::stamp();
        self.logs.push(LogLine {
            text: format!("{stamp}  {}", text.into()),
            phase,
        });
        self.touch();
    }

    pub fn title(&self) -> String {
        match &self.source_file {
            Some(file) => format!("{} — {}", self.name, file),
            None => self.name.clone(),
        }
    }

    /// Display name plus the source object for a generated element.
    pub fn description(&self, key: Key) -> Option<&str> {
        match key.kind {
            Kind::Interface => self.model.interface(key.id)?.comment.as_deref(),
            Kind::DataElement => self.model.element(key.id)?.comment.as_deref(),
            Kind::DataType => self.model.data_type(key.id)?.comment.as_deref(),
            _ => self.comm.description(key),
        }
    }

    pub fn describe(&self, key: Key) -> Option<String> {
        Some(match key.kind {
            Kind::Signal => self.comm.signal(key.id)?.name.clone(),
            Kind::Pdu => self.comm.pdu(key.id)?.name.clone(),
            Kind::Frame => self.comm.frame(key.id)?.name.clone(),
            Kind::Ecu => self.comm.ecu(key.id)?.name.clone(),
            Kind::Network => self.comm.network(key.id)?.name.clone(),
            Kind::SignalGroup => self.comm.group(key.id)?.name.clone(),
            Kind::Interface => self.model.interface(key.id)?.name.clone(),
            Kind::DataElement => self.model.element(key.id)?.name.clone(),
            Kind::DataType => self.model.data_type(key.id)?.name.clone(),
            Kind::BaseType => self.comm.base_type(key.id)?.name.clone(),
            Kind::Unit => self
                .comm
                .units
                .iter()
                .find(|unit| unit.id == key.id)?
                .display_name
                .clone(),
            Kind::CompuMethod => self
                .comm
                .compu_methods
                .iter()
                .find(|method| method.id == key.id)?
                .name
                .clone(),
            Kind::Rule => "Mapping Rules".into(),
        })
    }
}
// ---------------------------------------------------------------------------
// Shared formatting helpers
// ---------------------------------------------------------------------------

/// Everything the project knows about why one object needs attention.
pub fn notes_for(project: &Project, key: Key) -> Vec<Diagnostic> {
    project
        .diagnostics
        .iter()
        .filter(|d| d.object == Some(key))
        .cloned()
        .collect()
}

fn trim_number(value: f64) -> String {
    if (value - value.round()).abs() < f64::EPSILON {
        format!("{}", value as i64)
    } else {
        format!("{value}")
    }
}

/// What a type carries physically: the factor, offset and unit the exported
/// application type turns into a `numerictype` on the MATLAB side, or the text
/// table it turns into an enumeration.
pub(crate) fn scaling_of(data_type: &DataType) -> String {
    let mut parts: Vec<String> = vec![];
    if !data_type.values.is_empty() {
        parts.push(format!("text table, {} values", data_type.values.len()));
    }
    if let Some(factor) = data_type.factor {
        parts.push(format!("factor {}", trim_number(factor)));
    }
    if let Some(offset) = data_type.offset {
        parts.push(format!("offset {}", trim_number(offset)));
    }
    if let Some(unit) = &data_type.unit {
        parts.push(format!("unit {unit}"));
    }
    if parts.is_empty() {
        return "no scaling".to_string();
    }
    parts.join(", ")
}

// ---------------------------------------------------------------------------
// Submodules
// ---------------------------------------------------------------------------

mod apply;
mod baseline;
mod build;
mod catalog;
mod export;
pub(crate) mod gateway;
mod generation;
mod load;
mod properties;
mod range;
mod report;
mod rules;
pub(crate) mod soad;
#[cfg(test)]
mod tests;
mod traceability;
mod validate;

pub use apply::{
    apply_generation, clear_type_confirmation, confirm_data_types, edit_data_type, edit_element,
    edit_interface, reviewable_types,
};
#[cfg(test)]
pub use apply::{preview_generation, reset_to_rules, review_queue};
pub use baseline::{BaselineDiff, MappingBaseline, capture as capture_baseline};
pub use build::build_generation;
pub(crate) use build::known_base;
pub use catalog::sync as sync_encoding_catalog;
pub(crate) use catalog::{ensure_named_method, ensure_unit, merge_units};
pub use export::{ExportEcuPorts, ExportPlan, ExportPort, ExportServicePort, plan_export};
pub use generation::plan_generation;
#[allow(unused_imports)]
pub use load::{TrafficReport, TrafficStatus, plan_traffic};
#[allow(unused_imports)]
pub use properties::{Group, Value, properties};
pub use range::{prune_signal_range_diagnostics, signal_range_diagnostics, signal_range_issues};
pub use report::{Fix, GenerationReport, ReportKind, ReportLine};
#[allow(unused_imports)]
pub use rules::RuleOption;
#[allow(unused_imports)]
pub use rules::{
    DataTypeSharing, Grouping, Naming, Rules, TypeMapping, describe_grouping, describe_naming,
    describe_type_mapping, rule_errors, rule_options, rule_preview_example,
};
pub use traceability::{TraceRow, traceability};
pub use validate::{
    element_status, flexray_schedule_issues, interface_status, signal_map_status, validate,
};

pub(crate) use generation::{element_name, group_key};
