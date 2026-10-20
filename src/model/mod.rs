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

pub mod query;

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
    pub fn new(kind: Kind, id: u32) -> Self {
        Self { kind, id }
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

fn find<T>(items: &[T], id: u32, get: impl Fn(&T) -> u32) -> Option<&T> {
    items.iter().find(|item| get(*item) == id)
}

fn direct_senders(pdu: &Pdu) -> Vec<u32> {
    if !pdu.senders.is_empty() {
        pdu.senders.clone()
    } else if pdu.sender != u32::MAX {
        vec![pdu.sender]
    } else {
        vec![]
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Ecu {
    pub id: u32,
    pub name: String,
    pub networks: Vec<u32>,
    /// Unicast EUI-48 address, normalized as `02-00-00-00-00-01`.
    #[serde(default)]
    pub ethernet_mac: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Network {
    pub id: u32,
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
    /// IEEE 802.1Q VLAN identifier on an Ethernet physical channel.
    #[serde(default)]
    pub vlan_id: Option<u16>,
    /// Ethernet PHY type; link speed belongs to the coupling port, not the cluster.
    #[serde(default)]
    pub physical_layer: Option<EthernetPhysicalLayer>,
    pub ecus: Vec<u32>,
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
    pub id: u32,
    pub name: String,
}

fn default_pdu_byte_order() -> ByteOrder {
    ByteOrder::LeastSignificantFirst
}

/// `PDU-TO-FRAME-MAPPING`: the one place a frame states which PDU it carries
/// and where. CAN and LIN keep this one-to-one; the mapping is its own object,
/// exactly as it is in ARXML.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FramePduMapping {
    pub id: u32,
    pub frame: u32,
    pub pdu: u32,
    /// `START-POSITION`, in bits; PDU mappings must be byte aligned.
    #[serde(default)]
    pub start_position: u32,
    #[serde(default = "default_pdu_byte_order")]
    pub byte_order: ByteOrder,
}

#[derive(Clone, Debug)]
pub struct Frame {
    pub id: u32,
    pub name: String,
    pub can_id: u32,
    pub network: u32,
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
    /// ECUs that transmit this frame. A PDU's senders are a subset of these.
    pub senders: Vec<u32>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum PduKind {
    #[default]
    Signal,
    Container,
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

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ContainedPdu {
    pub pdu: u32,
    /// Header ID for a short/long header container.
    #[serde(default)]
    pub header_id: u32,
    /// Byte offset for a no-header container.
    #[serde(default)]
    pub offset: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Pdu {
    pub id: u32,
    pub name: String,
    pub length: u32,
    pub frame: Option<u32>,
    pub sender: u32,
    /// Multiple senders, in UI order. `sender` stays the primary/first for
    /// compatibility with callers that still need one ECU.
    #[serde(default)]
    pub senders: Vec<u32>,
    pub receivers: Vec<u32>,
    pub signals: Vec<u32>,
    /// A signal PDU or a ContainerIPdu.
    #[serde(default)]
    pub kind: PduKind,
    /// Header type for a ContainerIPdu.
    #[serde(default)]
    pub header_type: ContainerHeaderType,
    /// The signal PDUs carried by a ContainerIPdu.
    #[serde(default)]
    pub contained: Vec<ContainedPdu>,
    /// The ContainerIPdu this PDU is carried by, when it is contained.
    #[serde(default)]
    pub container: Option<u32>,
}

/// `I-SIGNAL-TO-I-PDU-MAPPING`: an I-Signal belongs to exactly one PDU, and
/// this object states where it sits in that PDU. The mapping is separate from
/// the I-Signal, as it is in ARXML.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct IsignalPduMapping {
    pub id: u32,
    pub isignal: u32,
    pub pdu: u32,
    pub start_bit: u32,
    #[serde(default)]
    pub byte_order: ByteOrder,
    #[serde(default)]
    pub update_bit: Option<u32>,
}

#[derive(Clone, Debug)]
pub struct Signal {
    pub id: u32,
    pub name: String,
    /// The logical signal this I-Signal instantiates. Sharing one SystemSignal
    /// between several I-Signals is fan-out, not a duplicate definition.
    pub system_signal: Option<u32>,
    pub length: u32,
    /// Raw initial value as stated by `I-SIGNAL/INIT-VALUE`.
    pub init_value: Option<f64>,
    pub signed: bool,
    pub factor: f64,
    pub offset: f64,
    pub min: f64,
    pub max: f64,
    pub unit: Option<String>,
    /// The encoding catalog entry this signal uses.
    pub compu_method: Option<u32>,
    /// The text table the matrix stated for this signal (`0 = Off`, `1 = On`), when
    /// its compu method is a TEXTTABLE. Generation still uses the raw integer; the
    /// table is carried so the meaning is not lost on the way to the interface.
    pub values: Vec<(i64, String)>,
    /// The `SW-BASE-TYPE` the matrix named for this signal, when it named one.
    /// A type taken from here is not a guess, so nothing has to be confirmed.
    pub base_type: Option<String>,
    pub comment: Option<String>,
    /// Set when the matrix names the same signal twice with different encoding.
    pub duplicate_of: Option<u32>,
    /// Sender ECUs for a signal that is not part of a signal group. A grouped
    /// signal inherits its group's senders instead.
    pub senders: Vec<u32>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SignalGroup {
    pub id: u32,
    pub name: String,
    pub signals: Vec<u32>,
    /// Sender ECUs shared by every member that does not override them.
    #[serde(default)]
    pub senders: Vec<u32>,
}

/// One frame a sender ECU addresses to a receiver ECU.
#[derive(Clone, Debug, Serialize)]
pub struct MatrixMessage {
    pub frame: u32,
    pub network: Option<u32>,
    /// The PDUs the frame carries. The current one-to-one mapping has one;
    /// the list keeps the client shape when a frame carries several.
    pub pdus: Vec<u32>,
    pub signals: u32,
}

/// The frames one ECU sends to another. The diagonal is never a link.
#[derive(Clone, Debug, Serialize)]
pub struct MatrixLink {
    pub sender: u32,
    pub receiver: u32,
    pub messages: Vec<MatrixMessage>,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct CommunicationMatrix {
    pub links: Vec<MatrixLink>,
    /// Frames that name no sender, so they cannot be placed in a cell.
    pub without_sender: Vec<u32>,
    /// Frames that name no receiver, so they cannot be placed in a cell.
    pub without_receiver: Vec<u32>,
}

#[derive(Clone, Debug, Default)]
pub struct Comm {
    pub ecus: Vec<Ecu>,
    pub networks: Vec<Network>,
    pub frames: Vec<Frame>,
    pub pdus: Vec<Pdu>,
    pub signals: Vec<Signal>,
    /// `FRAME/PDU-TO-FRAME-MAPPINGS`.
    pub frame_pdu_mappings: Vec<FramePduMapping>,
    /// `I-SIGNAL-I-PDU/I-SIGNAL-TO-I-PDU-MAPPINGS`.
    pub isignal_pdu_mappings: Vec<IsignalPduMapping>,
    pub system_signals: Vec<SystemSignal>,
    pub groups: Vec<SignalGroup>,
    pub units: Vec<Unit>,
    pub compu_methods: Vec<CompuMethod>,
}

// The JSON/project wire shape flattens the mapping tables back onto the signal
// and frame they belong to. That keeps clients and saved projects compatible
// while the in-memory model keeps `FRAME/PDU-TO-FRAME-MAPPINGS` and
// `I-SIGNAL-TO-I-PDU-MAPPINGS` as the ARXML objects they are.

fn missing_pdu() -> u32 {
    u32::MAX
}

#[derive(Serialize, Deserialize)]
struct SignalWire {
    id: u32,
    name: String,
    #[serde(default)]
    system_signal: Option<u32>,
    /// Flattened `I-SIGNAL-TO-I-PDU-MAPPING`.
    #[serde(default = "missing_pdu")]
    pdu: u32,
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
    min: f64,
    max: f64,
    unit: Option<String>,
    #[serde(default)]
    compu_method: Option<u32>,
    #[serde(default)]
    values: Vec<(i64, String)>,
    #[serde(default)]
    base_type: Option<String>,
    comment: Option<String>,
    duplicate_of: Option<u32>,
    #[serde(default)]
    senders: Vec<u32>,
}

#[derive(Serialize, Deserialize)]
struct FrameWire {
    id: u32,
    name: String,
    can_id: u32,
    network: u32,
    /// Flattened `PDU-TO-FRAME-MAPPING`.
    #[serde(default = "missing_pdu")]
    pdu: u32,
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
    #[serde(default)]
    senders: Vec<u32>,
}

#[derive(Serialize, Deserialize)]
struct CommWire {
    ecus: Vec<Ecu>,
    networks: Vec<Network>,
    frames: Vec<FrameWire>,
    pdus: Vec<Pdu>,
    signals: Vec<SignalWire>,
    #[serde(default)]
    system_signals: Vec<SystemSignal>,
    groups: Vec<SignalGroup>,
    #[serde(default)]
    units: Vec<Unit>,
    #[serde(default)]
    compu_methods: Vec<CompuMethod>,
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
                    pdu: mapping.map(|mapping| mapping.pdu).unwrap_or_else(missing_pdu),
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
                    unit: signal.unit.clone(),
                    compu_method: signal.compu_method,
                    values: signal.values.clone(),
                    base_type: signal.base_type.clone(),
                    comment: signal.comment.clone(),
                    duplicate_of: signal.duplicate_of,
                    senders: signal.senders.clone(),
                }
            })
            .collect();
        let frames = comm
            .frames
            .iter()
            .map(|frame| {
                let mapping = comm.frame_pdu_mapping(frame.id);
                FrameWire {
                    id: frame.id,
                    name: frame.name.clone(),
                    can_id: frame.can_id,
                    network: frame.network,
                    pdu: mapping.map(|mapping| mapping.pdu).unwrap_or_else(missing_pdu),
                    pdu_start_position: mapping.map(|mapping| mapping.start_position).unwrap_or(0),
                    pdu_byte_order: mapping
                        .map(|mapping| mapping.byte_order)
                        .unwrap_or(ByteOrder::LeastSignificantFirst),
                    length: frame.length,
                    cycle_ms: frame.cycle_ms,
                    extended: frame.extended,
                    can_fd: frame.can_fd,
                    ethernet: frame.ethernet.clone(),
                    senders: frame.senders.clone(),
                }
            })
            .collect();
        Self {
            ecus: comm.ecus.clone(),
            networks: comm.networks.clone(),
            frames,
            pdus: comm.pdus.clone(),
            signals,
            system_signals: comm.system_signals.clone(),
            groups: comm.groups.clone(),
            units: comm.units.clone(),
            compu_methods: comm.compu_methods.clone(),
        }
    }
}

impl From<CommWire> for Comm {
    fn from(wire: CommWire) -> Self {
        let mut isignal_pdu_mappings = vec![];
        let signals = wire
            .signals
            .into_iter()
            .map(|signal| {
                if signal.pdu != u32::MAX {
                    isignal_pdu_mappings.push(IsignalPduMapping {
                        id: isignal_pdu_mappings.len() as u32,
                        isignal: signal.id,
                        pdu: signal.pdu,
                        start_bit: signal.start_bit,
                        byte_order: signal.byte_order,
                        update_bit: signal.update_bit,
                    });
                }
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
                    unit: signal.unit,
                    compu_method: signal.compu_method,
                    values: signal.values,
                    base_type: signal.base_type,
                    comment: signal.comment,
                    duplicate_of: signal.duplicate_of,
                    senders: signal.senders,
                }
            })
            .collect();
        let mut frame_pdu_mappings = vec![];
        let frames = wire
            .frames
            .into_iter()
            .map(|frame| {
                if frame.pdu != u32::MAX {
                    frame_pdu_mappings.push(FramePduMapping {
                        id: frame_pdu_mappings.len() as u32,
                        frame: frame.id,
                        pdu: frame.pdu,
                        start_position: frame.pdu_start_position,
                        byte_order: frame.pdu_byte_order,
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
                    senders: frame.senders,
                }
            })
            .collect();
        Comm {
            ecus: wire.ecus,
            networks: wire.networks,
            frames,
            pdus: wire.pdus,
            signals,
            frame_pdu_mappings,
            isignal_pdu_mappings,
            system_signals: wire.system_signals,
            groups: wire.groups,
            units: wire.units,
            compu_methods: wire.compu_methods,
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

impl Comm {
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

    fn find<T>(items: &[T], id: u32, get: impl Fn(&T) -> u32) -> Option<&T> {
        items.iter().find(|item| get(*item) == id)
    }

    pub fn ecu(&self, id: u32) -> Option<&Ecu> {
        Self::find(&self.ecus, id, |e| e.id)
    }
    pub fn network(&self, id: u32) -> Option<&Network> {
        Self::find(&self.networks, id, |n| n.id)
    }
    pub fn frame(&self, id: u32) -> Option<&Frame> {
        Self::find(&self.frames, id, |f| f.id)
    }
    pub fn pdu(&self, id: u32) -> Option<&Pdu> {
        Self::find(&self.pdus, id, |p| p.id)
    }
    pub fn signal(&self, id: u32) -> Option<&Signal> {
        Self::find(&self.signals, id, |s| s.id)
    }
    pub fn group(&self, id: u32) -> Option<&SignalGroup> {
        Self::find(&self.groups, id, |g| g.id)
    }
    pub fn system_signal(&self, id: u32) -> Option<&SystemSignal> {
        Self::find(&self.system_signals, id, |s| s.id)
    }
    pub fn frame_pdu_mapping(&self, frame_id: u32) -> Option<&FramePduMapping> {
        self.frame_pdu_mappings
            .iter()
            .find(|mapping| mapping.frame == frame_id)
    }
    pub fn frame_pdu_mapping_mut(&mut self, frame_id: u32) -> Option<&mut FramePduMapping> {
        self.frame_pdu_mappings
            .iter_mut()
            .find(|mapping| mapping.frame == frame_id)
    }
    pub fn isignal_pdu_mapping(&self, signal_id: u32) -> Option<&IsignalPduMapping> {
        self.isignal_pdu_mappings
            .iter()
            .find(|mapping| mapping.isignal == signal_id)
    }
    pub fn isignal_pdu_mapping_mut(&mut self, signal_id: u32) -> Option<&mut IsignalPduMapping> {
        self.isignal_pdu_mappings
            .iter_mut()
            .find(|mapping| mapping.isignal == signal_id)
    }
    pub fn frame_pdu_id(&self, frame_id: u32) -> Option<u32> {
        self.frame_pdu_mapping(frame_id)
            .map(|mapping| mapping.pdu)
            .filter(|id| self.pdu(*id).is_some())
    }
    pub fn signal_pdu_id(&self, signal_id: u32) -> Option<u32> {
        self.isignal_pdu_mapping(signal_id)
            .map(|mapping| mapping.pdu)
            .filter(|id| self.pdu(*id).is_some())
    }
    pub fn signal_start_bit(&self, signal_id: u32) -> Option<u32> {
        self.isignal_pdu_mapping(signal_id)
            .map(|mapping| mapping.start_bit)
    }
    pub fn signal_byte_order(&self, signal_id: u32) -> Option<ByteOrder> {
        self.isignal_pdu_mapping(signal_id)
            .map(|mapping| mapping.byte_order)
    }
    pub fn signal_update_bit(&self, signal_id: u32) -> Option<u32> {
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
    pub fn system_signal_instances(&self, system_signal: u32) -> Vec<&Signal> {
        self.signals
            .iter()
            .filter(|signal| signal.system_signal == Some(system_signal))
            .collect()
    }
    /// The logical signal an I-Signal belongs to. An I-Signal without a stated
    /// SystemSignal is its own logical signal.
    pub fn system_signal_of(&self, signal_id: u32) -> Option<&SystemSignal> {
        let signal = self.signal(signal_id)?;
        signal
            .system_signal
            .and_then(|id| self.system_signal(id))
            .or_else(|| self.system_signal_by_name(&signal.name))
    }
    /// All I-Signal instances that share this I-Signal's logical signal.
    pub fn fanout_of(&self, signal_id: u32) -> Vec<&Signal> {
        let Some(signal) = self.signal(signal_id) else {
            return vec![];
        };
        match signal.system_signal {
            Some(id) => self.system_signal_instances(id),
            None => vec![signal],
        }
    }
    /// Sender ECUs of the logical signal: the union over every PDU instance.
    pub fn system_signal_senders(&self, signal_id: u32) -> Vec<u32> {
        let mut senders: Vec<u32> = self
            .fanout_of(signal_id)
            .into_iter()
            .flat_map(|signal| self.signal_senders(signal.id))
            .collect();
        senders.sort_unstable();
        senders.dedup();
        senders
    }
    /// Receivers of the logical signal: the union over every PDU instance.
    pub fn system_signal_receivers(&self, signal_id: u32) -> Vec<u32> {
        let mut receivers: Vec<u32> = self
            .fanout_of(signal_id)
            .into_iter()
            .flat_map(|signal| self.signal_receivers(signal.id))
            .collect();
        receivers.sort_unstable();
        receivers.dedup();
        receivers
    }

    pub fn ecu_mut(&mut self, id: u32) -> Option<&mut Ecu> {
        self.ecus.iter_mut().find(|ecu| ecu.id == id)
    }
    pub fn network_mut(&mut self, id: u32) -> Option<&mut Network> {
        self.networks.iter_mut().find(|network| network.id == id)
    }
    pub fn frame_mut(&mut self, id: u32) -> Option<&mut Frame> {
        self.frames.iter_mut().find(|frame| frame.id == id)
    }
    pub fn pdu_mut(&mut self, id: u32) -> Option<&mut Pdu> {
        self.pdus.iter_mut().find(|pdu| pdu.id == id)
    }
    pub fn signal_mut(&mut self, id: u32) -> Option<&mut Signal> {
        self.signals.iter_mut().find(|signal| signal.id == id)
    }
    pub fn group_mut(&mut self, id: u32) -> Option<&mut SignalGroup> {
        self.groups.iter_mut().find(|group| group.id == id)
    }

    pub fn pdu_of(&self, signal_id: u32) -> Option<u32> {
        self.signal_pdu_id(signal_id)
    }

    /// The frame a PDU travels in: the frame stated by its frame mapping, or the
    /// frame mapping of the container it is nested in. A contained PDU has no
    /// frame of its own.
    pub fn carrying_frame(&self, pdu_id: u32) -> Option<u32> {
        self.frame_pdu_mappings
            .iter()
            .find(|mapping| mapping.pdu == pdu_id)
            .map(|mapping| mapping.frame)
            .or_else(|| {
                self.pdu(pdu_id)
                    .and_then(|pdu| pdu.container)
                    .and_then(|container| self.carrying_frame(container))
            })
    }

    /// The signal PDUs a container carries, in its declared order.
    pub fn container_pdus(&self, container_id: u32) -> Vec<&Pdu> {
        self.pdu(container_id)
            .map(|container| {
                container
                    .contained
                    .iter()
                    .filter_map(|mapping| self.pdu(mapping.pdu))
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Every signal a PDU carries. A container sums its contained signal PDUs.
    pub fn pdu_signal_ids(&self, pdu_id: u32) -> Vec<u32> {
        let Some(pdu) = self.pdu(pdu_id) else {
            return vec![];
        };
        let mut signals = pdu.signals.clone();
        if pdu.kind == PduKind::Container {
            for child in self.container_pdus(pdu_id) {
                signals.extend(child.signals.iter().copied());
            }
        }
        signals
    }

    /// The PDUs a frame carries, from its `PDU-TO-FRAME-MAPPING` objects. The
    /// back-reference on the PDU covers imported files that only set one side.
    pub fn frame_pdus(&self, frame_id: u32) -> Vec<&Pdu> {
        let mut ids: Vec<u32> = self
            .frame_pdu_mappings
            .iter()
            .filter(|mapping| mapping.frame == frame_id)
            .map(|mapping| mapping.pdu)
            .collect();
        ids.extend(
            self.pdus
                .iter()
                .filter(|pdu| pdu.frame == Some(frame_id))
                .map(|pdu| pdu.id),
        );
        ids.sort_unstable();
        ids.dedup();
        ids.into_iter().filter_map(|id| self.pdu(id)).collect()
    }

    /// ECUs that transmit a frame. An explicit frame relation wins; otherwise
    /// the senders of its PDUs define the frame's senders.
    pub fn frame_senders(&self, frame_id: u32) -> Vec<u32> {
        let mut senders = self
            .frame(frame_id)
            .map(|frame| frame.senders.clone())
            .unwrap_or_default();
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
    pub fn frame_receivers(&self, frame_id: u32) -> Vec<u32> {
        let mut receivers: Vec<u32> = self
            .frame_pdus(frame_id)
            .into_iter()
            .flat_map(|pdu| self.pdu_receivers(pdu.id))
            .collect();
        receivers.sort_unstable();
        receivers.dedup();
        receivers
    }

    /// ECUs that transmit a PDU. The explicit sender list wins; a single
    /// primary sender is the fallback for older imports. A contained PDU falls
    /// back to its container, and a container adds its contained PDUs' senders.
    pub fn pdu_senders(&self, pdu_id: u32) -> Vec<u32> {
        let Some(pdu) = self.pdu(pdu_id) else {
            return vec![];
        };
        let mut senders = direct_senders(pdu);
        if pdu.kind == PduKind::Container {
            for child in self.container_pdus(pdu_id) {
                senders.extend(direct_senders(child));
            }
        }
        if senders.is_empty()
            && let Some(container) = pdu.container.and_then(|id| self.pdu(id))
        {
            senders = direct_senders(container);
            for child in self.container_pdus(container.id) {
                senders.extend(direct_senders(child));
            }
        }
        senders.sort_unstable();
        senders.dedup();
        senders
    }

    /// ECUs that receive a PDU. A contained PDU with no list falls back to its
    /// container; a container unions its own receivers with those of its PDUs.
    pub fn pdu_receivers(&self, pdu_id: u32) -> Vec<u32> {
        let Some(pdu) = self.pdu(pdu_id) else {
            return vec![];
        };
        let mut receivers = pdu.receivers.clone();
        if pdu.kind == PduKind::Container {
            for child in self.container_pdus(pdu_id) {
                receivers.extend(child.receivers.clone());
            }
        }
        if receivers.is_empty()
            && let Some(container) = pdu.container.and_then(|id| self.pdu(id))
        {
            receivers = container.receivers.clone();
            for child in self.container_pdus(container.id) {
                receivers.extend(child.receivers.clone());
            }
        }
        receivers.sort_unstable();
        receivers.dedup();
        receivers
    }

    /// The ECU-to-ECU communication matrix, one message per frame
    /// (`Frame_ECU_Relation`). A sender does not address itself, and frames
    /// missing a side are reported instead of being hidden.
    pub fn communication_matrix(&self) -> CommunicationMatrix {
        let mut links: BTreeMap<(u32, u32), Vec<MatrixMessage>> = BTreeMap::new();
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
                }
                signals += self.pdu_signal_ids(pdu.id).len() as u32;
            }
            payload.sort_unstable();
            payload.dedup();
            let message = MatrixMessage {
                frame: frame.id,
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
    pub fn signal_senders(&self, signal_id: u32) -> Vec<u32> {
        let Some(pdu) = self.pdu_of(signal_id).and_then(|id| self.pdu(id)) else {
            return vec![];
        };
        let signal = self.signal(signal_id);
        let group = self
            .groups
            .iter()
            .find(|group| group.signals.contains(&signal_id));
        if let Some(group) = group {
            group.senders.clone()
        } else if signal.is_some_and(|signal| !signal.senders.is_empty()) {
            signal
                .map(|signal| signal.senders.clone())
                .unwrap_or_default()
        } else {
            self.pdu_senders(pdu.id)
        }
    }

    /// ECUs that receive this ISignal: its PDU decides them. A contained PDU
    /// falls back to its container. `system_signal_receivers` unions every
    /// I-Signal instance of the same logical signal.
    pub fn signal_receivers(&self, signal_id: u32) -> Vec<u32> {
        self.pdu_of(signal_id)
            .map(|pdu| self.pdu_receivers(pdu))
            .unwrap_or_default()
    }

    /// ECUs that send / receive this signal, resolved through its PDU.
    pub fn peers_of(&self, signal_id: u32) -> (Vec<String>, Vec<String>) {
        let name = |id: u32| self.ecu(id).map(|e| e.name.clone()).unwrap_or_default();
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

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Unit {
    pub id: u32,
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
    pub id: u32,
    pub name: String,
    pub category: CompuMethodCategory,
    pub unit: Option<u32>,
    pub factor: f64,
    pub offset: f64,
    pub values: Vec<(i64, String)>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DataType {
    pub id: u32,
    pub name: String,
    pub category: TypeCategory,
    pub impl_type: String,
    pub size_bits: u32,
    pub unit: Option<String>,
    #[serde(default)]
    pub compu_method: Option<u32>,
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
}

impl DataType {
    /// Whether the exporter writes this type as an application type and
    /// therefore owes a `DATA-TYPE-MAP`. The writer, the export preview and the
    /// inspector all ask this, so they cannot promise different files.
    pub fn needs_mapping(&self) -> bool {
        self.factor.is_some() || self.offset.is_some()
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
    pub id: u32,
    pub name: String,
    pub interface_id: u32,
    pub data_type: Option<u32>,
    pub source_signal: Option<u32>,
    pub access: String,
    pub status: GenStatus,
    pub note: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Interface {
    pub id: u32,
    pub name: String,
    pub package: String,
    pub elements: Vec<u32>,
    pub source: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct IfModel {
    pub interfaces: Vec<Interface>,
    pub elements: Vec<DataElement>,
    pub types: Vec<DataType>,
}

impl IfModel {
    pub fn interface(&self, id: u32) -> Option<&Interface> {
        find(&self.interfaces, id, |i| i.id)
    }
    pub fn element(&self, id: u32) -> Option<&DataElement> {
        find(&self.elements, id, |e| e.id)
    }
    pub fn element_mut(&mut self, id: u32) -> Option<&mut DataElement> {
        self.elements.iter_mut().find(|e| e.id == id)
    }
    pub fn data_type(&self, id: u32) -> Option<&DataType> {
        find(&self.types, id, |t| t.id)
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

/// What an ARXML reader would produce in Phase 1.
#[derive(Clone, Default)]
pub struct Project {
    pub name: String,
    pub source_file: Option<String>,
    /// Absolute paths of the matrices that were read, in the order they were
    /// read, when a real file was read. A merge keeps every file, so a reopen can
    /// re-read the same matrix instead of only the first one.
    pub source_paths: Vec<std::path::PathBuf>,
    /// `(path, content fingerprint)` for each file in `source_paths`, so a reopen
    /// can tell the operator that the file on disk is no longer the copy the
    /// model was generated from.
    pub source_stamps: Vec<(String, String)>,
    /// Where the `.roxyproj` this project came from (or was saved to) lives.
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
    pub rules: Rules,
    pub export_ecus: Vec<u32>,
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
mod build;
mod catalog;
mod export;
mod generation;
mod properties;
mod report;
mod rules;
#[cfg(test)]
mod tests;
mod validate;

pub use apply::{
    apply_generation, clear_type_confirmation, confirm_data_types, edit_element, reviewable_types,
};
#[cfg(test)]
pub use apply::{preview_generation, reset_to_rules, review_queue};
pub use build::build_generation;
pub(crate) use build::known_base;
pub use catalog::sync as sync_encoding_catalog;
pub use export::{ExportPlan, plan_export};
pub use generation::plan_generation;
#[cfg(test)]
pub use properties::Value;
pub use properties::{Group, properties};
pub use report::{Fix, GenerationReport, ReportKind, ReportLine};
pub use rules::RuleOption;
pub use rules::{
    Grouping, Naming, Rules, TypeMapping, describe_grouping, describe_naming,
    describe_type_mapping, rule_errors, rule_options, rule_preview_example,
};
pub use validate::{element_status, interface_status, signal_map_status, validate};

pub(crate) use generation::{element_name, group_key};
