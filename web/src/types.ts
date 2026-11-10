export type Kind =
  | "Ecu"
  | "Network"
  | "Frame"
  | "Pdu"
  | "Signal"
  | "SignalGroup"
  | "Interface"
  | "DataElement"
  | "DataType"
  | "BaseType"
  | "Unit"
  | "CompuMethod"
  | "Rule";

export type Severity = "Error" | "Warning" | "Info";
export type GenStatus = "Generated" | "Modified" | "Conflict" | "Orphaned";
export type Issue = "Ok" | "Warning" | "Error";
export type Stage = "Empty" | "Imported" | "Generated" | "Validated" | "Exported";
export type SchemaVersion = "r21-11" | "r23-11" | "r4-3-1";
export type ByteOrder = "MostSignificantFirst" | "LeastSignificantFirst";
export type TypeCategory = "Implementation" | "Application" | "Candidate";

export interface Key {
  kind: Kind;
  id: number;
}

export interface EcuVlanConfig {
  network: number;
  vlans: number[];
  default_vlan: number | null;
}

export interface Ecu {
  id: number;
  name: string;
  networks: number[];
  ethernet_mac: string | null;
  vlan_configs: EcuVlanConfig[];
}

export type EthernetPhysicalLayer =
  | "Base10T1s"
  | "Base100T1"
  | "Base1000T1"
  | "Base100Tx"
  | "Base1000T"
  | "Ieee80211p";

export type FlexRayChannels = "Ab" | "A" | "B";

export interface FlexRayCluster {
  bit_rate: number;
  cycle_length_us: number;
  static_slot_count: number;
  static_slot_length_us: number;
  mini_slot_count: number;
  mini_slot_length_us: number;
  symbol_window_us: number;
  nit_us: number;
  payload_length_static: number;
  channels: FlexRayChannels;
  coldstart_attempts: number;
  cycle_count_max: number;
}

export interface FlexRayFrame {
  slot_id: number;
  base_cycle: number;
  cycle_repetition: number;
  channel: FlexRayChannels;
  payload_preamble: boolean;
  message_id: number | null;
}

export interface Network {
  id: number;
  name: string;
  cluster: string;
  medium: string;
  can_fd: boolean;
  data_rate: number | null;
  /// Legacy single-VLAN projection; `vlans` is authoritative.
  vlan_id: number | null;
  vlans: number[];
  physical_layer: EthernetPhysicalLayer | null;
  flexray: FlexRayCluster | null;
  ecus: number[];
}

export interface EthernetFrame {
  frame_type: string;
}

export interface Frame {
  id: number;
  name: string;
  can_id: number;
  network: number;
  pdu: number;
  pdu_start_position: number;
  pdu_byte_order: ByteOrder;
  length: number;
  cycle_ms: number | null;
  extended: boolean;
  can_fd: boolean;
  ethernet: EthernetFrame | null;
  flexray: FlexRayFrame | null;
  pdus: { pdu: number; start_position: number; byte_order: ByteOrder }[];
  /// VLAN of the Ethernet frame triggering; `null` is untagged.
  vlan_id: number | null;
  senders: number[];
}

export type PduKind = "Signal" | "Container" | "Multiplexed" | "Secured";
export type ContainerHeaderType = "Short" | "Long" | "None";
export type SecuredPduHeader = "NoHeader" | "Header08" | "Header16" | "Header32";

export interface SecuredPdu {
  use_as_cryptographic_ipdu: boolean;
  use_secured_pdu_header: SecuredPduHeader;
  dynamic_runtime_length_handling: boolean;
  data_id: number | null;
  freshness_value_id: number | null;
  secondary_freshness_value_id: number | null;
  secured_area_offset: number | null;
  secured_area_length: number | null;
  auth_data_freshness_start_position: number | null;
  auth_data_freshness_length: number | null;
  message_link_position: number | null;
  message_link_length: number | null;
  authentication_build_attempts: number | null;
  authentication_retries: number | null;
  authentication_props: number | null;
  freshness_props: number | null;
}

export interface SecureAuthenticationProps {
  id: number;
  name: string;
  auth_info_tx_length: number | null;
}

export interface SecureFreshnessProps {
  id: number;
  name: string;
  freshness_value_length: number | null;
  freshness_value_tx_length: number | null;
  freshness_counter_sync_attempts: number | null;
  freshness_timestamp_time_period_factor: number | null;
  use_freshness_timestamp: boolean;
}

export interface ContainedPdu {
  pdu: number;
  header_id: number;
  offset: number;
}

export interface SelectorField {
  start_bit: number;
  length: number;
  byte_order: ByteOrder;
  signal: number | null;
}

export interface MultiplexedPart {
  pdu: number;
  selector_code: number | null;
  initial: boolean;
}

export interface Pdu {
  id: number;
  name: string;
  length: number;
  frame: number | null;
  sender: number;
  senders: number[];
  receivers: number[];
  signals: number[];
  kind: PduKind;
  header_type: ContainerHeaderType;
  selector: SelectorField | null;
  contained: ContainedPdu[];
  container: number | null;
  multiplexed_parent: number | null;
  multiplexed_parts: MultiplexedPart[];
  secured: SecuredPdu | null;
  secured_payload: number | null;
  secured_parent: number | null;
}

export interface Signal {
  id: number;
  name: string;
  pdu: number;
  start_bit: number;
  length: number;
  signed: boolean;
  byte_order: ByteOrder;
  factor: number;
  offset: number;
  min: number | null;
  max: number | null;
  min_open?: boolean;
  max_open?: boolean;
  unit: string | null;
  values: [number, string][];
  compu_method: number | null;
  base_type: string | null;
  comment: string | null;
  duplicate_of: number | null;
  senders: number[];
  system_signal: number | null;
  init_value: number | null;
  update_bit: number | null;
}

export interface SystemSignal {
  id: number;
  name: string;
}

export interface BaseType {
  id: number;
  name: string;
  size: number;
  encoding: string;
}

export interface SignalGroup {
  id: number;
  name: string;
  signals: number[];
  senders: number[];
}

export interface SocketAddress {
  id: number;
  name: string;
  network: number | null;
  vlan_id: number | null;
  ecu: number | null;
  endpoint: string | null;
  ip_address: string | null;
  network_mask: string | null;
  address_source: string | null;
  default_gateway: string | null;
  transport: string;
  port: number | null;
  provided_services: string[];
  consumed_services: string[];
}

export interface SoAdPduRoute {
  pdu: number;
  header_id: number | null;
  routing_groups: string[];
}

export interface SoAdBundle {
  id: number;
  name: string;
  network: number | null;
  vlan_id: number | null;
  client: number | null;
  server: number | null;
  pdus: SoAdPduRoute[];
}

export interface SoAdSocketEdit {
  id?: number | null;
  name: string;
  network: number | null;
  vlan_id: number | null;
  ecu: number | null;
  endpoint: string | null;
  ip_address: string | null;
  network_mask: string | null;
  address_source: string | null;
  default_gateway: string | null;
  transport: string;
  port: number | null;
  provided_services: string[];
  consumed_services: string[];
}

export interface SoAdRouteEdit {
  pdu: number;
  header_id: number | null;
  routing_groups: string[];
}

export interface SoAdBundleEdit {
  id?: number | null;
  name: string;
  network: number | null;
  vlan_id: number | null;
  client: number | null;
  server: number | null;
  pdus: SoAdRouteEdit[];
}

export type SomeIpArgumentDirection = "In" | "Out" | "InOut";

export interface SomeIpArgument {
  name: string;
  signal: number | null;
  direction: SomeIpArgumentDirection;
}

export interface SomeIpMethod {
  id: number;
  name: string;
  arguments: SomeIpArgument[];
}

export interface SomeIpEvent {
  id: number;
  name: string;
  signal: number | null;
}

export interface SomeIpEventGroup {
  id: number;
  name: string;
  events: SomeIpEvent[];
}

export interface SomeIpField {
  id: number;
  name: string;
  signal: number | null;
  getter_id: number | null;
  setter_id: number | null;
  notifier_id: number | null;
}

export interface SomeIpConsumer {
  ecu: number;
  socket: number | null;
  event_groups: number[];
}

export interface SomeIpSdConfig {
  multicast_address: string | null;
  multicast_port: number | null;
  ttl: number | null;
  initial_delay_min: number | null;
  initial_delay_max: number | null;
  repetition_base: number | null;
  repetition_max: number | null;
  cyclic_offer_delay: number | null;
}

export interface SomeIpService {
  id: number;
  name: string;
  network: number | null;
  provider: number | null;
  service_id: number;
  instance_id: number;
  major_version: number;
  minor_version: number;
  event_groups: SomeIpEventGroup[];
  methods: SomeIpMethod[];
  fields: SomeIpField[];
  consumers: SomeIpConsumer[];
  sd: SomeIpSdConfig;
}

export interface SomeIpServiceEdit {
  id?: number | null;
  name: string;
  network: number | null;
  provider: number | null;
  service_id: number;
  instance_id: number;
  major_version: number;
  minor_version: number;
  event_groups: SomeIpEventGroup[];
  methods: SomeIpMethod[];
  fields: SomeIpField[];
  consumers: SomeIpConsumer[];
  sd: SomeIpSdConfig;
}

export type SupplierDiffStatus = "Added" | "Changed" | "Missing" | "Conflict";

export interface SupplierField {
  label: string;
  before: string;
  after: string;
  mergeable: boolean;
}

export interface SupplierDiffRow {
  kind: string;
  name: string;
  status: SupplierDiffStatus;
  changes: string[];
  fields: SupplierField[];
}

export interface SupplierDiff {
  file: string;
  added: number;
  changed: number;
  missing: number;
  conflicts: number;
  unchanged: number;
  rows: SupplierDiffRow[];
}

export interface MergeSelection {
  kind: string;
  name: string;
  /** Omit for a whole-object merge; otherwise the changed field labels to take. */
  fields?: string[];
}

export interface SupplierFileRecord {
  name: string;
  fingerprint: string;
  at: string;
  added: number;
  changed: number;
  missing: number;
  applied: string;
  networks: string[];
}

export interface GatewaySignalMapping {
  source: number;
  target: number;
  factor: number;
  offset: number;
}

export interface GatewaySignalEdit {
  source: number;
  target: number;
  factor: number;
  offset: number;
}

export interface GatewayRoute {
  id: number;
  gateway: number;
  source_network: number;
  source_pdu: number;
  target_network: number;
  target_pdu: number;
  signal_mappings: GatewaySignalMapping[];
}

export interface GatewayEdit {
  id?: number | null;
  gateway: number;
  source_network: number;
  source_pdu: number;
  target_network: number;
  target_pdu: number;
  signal_mappings?: GatewaySignalEdit[];
}

export interface Comm {
  ecus: Ecu[];
  networks: Network[];
  frames: Frame[];
  pdus: Pdu[];
  signals: Signal[];
  base_types: BaseType[];
  system_signals: SystemSignal[];
  groups: SignalGroup[];
  units: Unit[];
  compu_methods: CompuMethod[];
  secure_authentication_props?: SecureAuthenticationProps[];
  secure_freshness_props?: SecureFreshnessProps[];
  socket_addresses?: SocketAddress[];
  soad_bundles?: SoAdBundle[];
  gateway_routes?: GatewayRoute[];
  someip_services?: SomeIpService[];
}

export interface MatrixMessage {
  frame?: number;
  bundle?: number;
  network: number | null;
  pdus: number[];
  signals: number;
}

export interface MatrixLink {
  sender: number;
  receiver: number;
  messages: MatrixMessage[];
}

export interface CommunicationMatrix {
  links: MatrixLink[];
  without_sender: number[];
  without_receiver: number[];
  soad_without_sender: number[];
  soad_without_receiver: number[];
}

export interface DataType {
  id: number;
  name: string;
  category: TypeCategory;
  impl_type: string;
  size_bits: number;
  unit: string | null;
  values: [number, string][];
  compu_method?: number | null;
  factor: number | null;
  offset: number | null;
  needs_review: boolean;
  edited?: boolean;
}

export interface DataElement {
  id: number;
  name: string;
  interface_id: number;
  data_type: number | null;
  source_signal: number | null;
  access: string;
  status: GenStatus;
  note: string | null;
}

export interface Interface {
  id: number;
  name: string;
  package: string;
  elements: number[];
  source: string;
  edited?: boolean;
}

export interface IfModel {
  interfaces: Interface[];
  elements: DataElement[];
  types: DataType[];
}

export interface Unit {
  id: number;
  short_name: string;
  long_name: string;
  display_name: string;
  factor_si_to_unit: number;
  offset_si_to_unit: number;
}

export type CompuMethodCategory = "Linear" | "TextTable" | "ScaleLinearAndTextTable";

export interface CompuMethod {
  id: number;
  name: string;
  category: CompuMethodCategory;
  unit: number | null;
  factor: number;
  offset: number;
  values: [number, string][];
}

export type Grouping = "PerFrame" | "PerSendingEcu" | "PerNetwork" | "PerSignalGroup" | "SingleInterface";
export type Naming = "KeepSignalName" | "UpperCamel" | "PrefixEcu";
export type TypeMapping = "Conservative" | "WithApplicationTypes";
export type DataTypeSharing = "PerElement" | "PerEncoding";

export interface Rules {
  grouping: Grouping;
  naming: Naming;
  type_mapping: TypeMapping;
  package: string;
  interface_prefix: string;
  skip_duplicate_signals: boolean;
  preserve_signal_width: boolean;
  data_type_sharing: DataTypeSharing;
  excluded_pdus: number[];
}

/// The patch accepted by the matrix editor. A missing field means "leave it
/// alone"; `null` clears an optional value.
/// A hand edit of one generated data element.
export interface ElementEdit {
  name?: string;
  data_type?: number;
  interface?: number;
  comment?: string;
}

export interface InterfaceEdit {
  id: number;
  name: string;
}

export interface DataTypeEdit {
  id: number;
  name: string;
  base_type: string;
  unit: string | null;
  factor: number;
  offset: number;
}

export interface MatrixEdit {  name?: string;
  pdu?: number;
  start_bit?: number;
  length?: number;
  signed?: boolean;
  byte_order?: ByteOrder;
  init_value?: number | null;
  update_bit?: number | null;
  system_signal?: string | null;
  pdu_start_position?: number;
  pdu_byte_order?: ByteOrder;
  factor?: number;
  offset?: number;
  min?: number | null;
  max?: number | null;
  min_open?: boolean;
  max_open?: boolean;
  values?: [number, string][];
  unit?: string | null;
  compu_method?: number | null;
  base_type?: number | null;
  frame?: number | null;
  sender?: number;
  senders?: number[];
  receivers?: number[];
  pdu_kind?: PduKind;
  header_type?: ContainerHeaderType;
  contained?: ContainedPdu[];
  selector_start?: number;
  selector_length?: number;
  selector_byte_order?: ByteOrder;
  selector_signal?: number | null;
  multiplexed_parts?: MultiplexedPart[];
  secured?: {
    payload: number;
    use_as_cryptographic_ipdu: boolean;
    use_secured_pdu_header: SecuredPduHeader;
    dynamic_runtime_length_handling: boolean;
    data_id: number | null;
    freshness_value_id: number | null;
  };
  signals?: number[];
  network?: number;
  networks?: number[];
  vlan_configs?: EcuVlanConfig[];
  ecus?: number[];
  can_id?: number;
  extended?: boolean;
  can_fd?: boolean;
  data_rate?: number | null;
  frame_pdu?: number | null;
  cycle_ms?: number | null;
  cluster?: string;
  medium?: string;
  vlans?: number[];
  frame_vlan?: number | null;
  physical_layer?: EthernetPhysicalLayer | null;
  flexray_cluster?: FlexRayCluster;
  flexray_frame?: FlexRayFrame;
  frame_pdus?: { pdu: number; start_position: number; byte_order: ByteOrder }[];
  ethernet_mac?: string | null;
}

export interface CreateResponse {
  project: Snapshot;
  id: number;
}

export interface Fix {
  ConfirmType?: number;
  ResetElement?: number;
}

export interface Diagnostic {
  severity: Severity;
  code: string;
  message: string;
  object: Key | null;
  arxml_path: string | null;
  source_file: string | null;
  suggested_action: string | null;
  phase: string;
  fix: Fix | null;
}

export type ReportKind =
  | "Created"
  | "Kept"
  | "Changed"
  | "Skipped"
  | "Conflict"
  | "NeedsReview"
  | "Note"
  | "Removed"
  | "Blocked";

export interface ReportLine {
  kind: ReportKind;
  code: string;
  object: Key | null;
  subject: string;
  reason: string;
  action: string | null;
  fix: Fix | null;
}

export interface GenerationReport {
  stamp: string;
  applied: boolean;
  rules: Rules;
  created: number;
  interfaces: number;
  types: number;
  lines: ReportLine[];
}

export interface ExportReport {
  stamp: string;
  path: string | null;
  interfaces: number;
  elements: number;
  types: number;
  lines: ReportLine[];
}

export interface MatrixReport {
  stamp: string;
  path: string | null;
  ecus: number;
  networks: number;
  frames: number;
  pdus: number;
  signals: number;
  groups: number;
  lines: ReportLine[];
}

export interface Counts {
  ecus: number;
  networks: number;
  frames: number;
  pdus: number;
  signals: number;
  groups: number;
  interfaces: number;
  elements: number;
  types: number;
}

export interface LogLine {
  text: string;
  phase: string;
}

export interface Snapshot {
  name: string;
  source_file: string | null;
  mock: boolean;
  dirty: boolean;
  stage: Stage;
  can_undo: boolean;
  can_redo: boolean;
  counts: Counts;
  rules: Rules;
  schema: SchemaVersion;
  comm: Comm;
  communication_matrix: CommunicationMatrix;
  model: IfModel;
  diagnostics: Diagnostic[];
  generation: GenerationReport | null;
  export_report: ExportReport | null;
  matrix_report: MatrixReport | null;
  export_ecus: number[];
  supplier_files: SupplierFileRecord[];
  confirmed_types: string[];
  logs: LogLine[];
}

export type Value =
  | { Text: string }
  | { Bool: boolean }
  | "Empty"
  | { Ref: { label: string; target: Key } }
  | { Refs: [string, Key][] };

export type Field =
  | "None"
  | { ElementName: number }
  | { ElementComment: number }
  | { ElementType: number }
  | { Description: Key };

export interface Row {
  label: string;
  value: Value;
  editable: Field;
  tooltip: string | null;
}

export interface Group {
  title: string;
  rows: Row[];
}

export interface InspectResponse {
  description: string;
  groups: Group[];
  notes: Diagnostic[];
}

export interface RuleOption {
  name: string;
  result: string;
  current: boolean;
}

export interface RuleSection {
  title: string;
  options: RuleOption[];
}

export interface RuleOptionsResponse {
  sections: RuleSection[];
  example: string;
}

export interface ExportItem {
  key: Key;
  name: string;
  detail: string;
}

export interface ExportPort {
  key: Key;
  name: string;
  package: string;
  elements: string[];
  exported: boolean;
}

export interface ExportMissing {
  key: Key;
  name: string;
  reason: string;
}

export interface ExportServicePort {
  name: string;
  service_id: number;
  instance_id: number;
  event_groups: number[];
}

export interface ExportEcuPorts {
  key: Key;
  name: string;
  sent: ExportPort[];
  received: ExportPort[];
  provided_services: ExportServicePort[];
  required_services: ExportServicePort[];
  missing: ExportMissing[];
}

export interface ExportGatewayRoute {
  gateway: string;
  source_network: string;
  source_pdu: string;
  source_cycle_ms: number | null;
  target_network: string;
  target_pdu: string;
  target_cycle_ms: number | null;
  signal_mappings: number;
}

export interface ExportService {
  name: string;
  service_id: number;
  instance_id: number;
  major_version: number;
  minor_version: number;
  provider: string | null;
  event_groups: number;
  events: number;
  fields: number;
  consumers: number;
  methods: number;
  arguments: number;
  exported: boolean;
}

export interface ExportPlan {
  interfaces: ExportItem[];
  elements: ExportItem[];
  types: ExportItem[];
  multiplexed: ExportMultiplexed[];
  mappings: number;
  excluded: [Key, string, string, string][];
  blockers: Diagnostic[];
  ecus: ExportEcuPorts[];
  gateway_routes: ExportGatewayRoute[];
  services: ExportService[];
}

export type DiffStatus = "Match" | "Changed" | "MissingInFile" | "OnlyInFile";
export type ElementStatus =
  | "Match"
  | "TypeChanged"
  | "MissingInFile"
  | "OnlyInFile";

export interface ElementDiff {
  name: string;
  status: ElementStatus;
  model_type: string | null;
  file_type: string | null;
}

export type InterfaceKind = "SenderReceiver" | "ClientServer";

export interface InterfaceDiffEntry {
  kind: InterfaceKind;
  name: string;
  key: Key | null;
  status: DiffStatus;
  model_elements: number;
  file_elements: number;
  elements: ElementDiff[];
}

export interface InterfaceDiff {
  file_name: string;
  model_interfaces: number;
  file_interfaces: number;
  matching: number;
  changed: number;
  missing: number;
  extra: number;
  entries: InterfaceDiffEntry[];
}

export type PortStatus = "Match" | "Changed" | "MissingInFile" | "OnlyInFile";

export interface SwcPortDiff {
  ecu: string;
  direction: string;
  interface: string;
  status: PortStatus;
  detail: string | null;
}

export interface SwcDiff {
  file_name: string;
  model_ports: number;
  file_ports: number;
  matching: number;
  changed: number;
  missing: number;
  extra: number;
  unresolved: number;
  entries: SwcPortDiff[];
}

export type BaselineStatus = "Added" | "Removed" | "Changed" | "Unchanged";

export interface BaselineEntry {
  name: string;
  kind: string;
  key: Key | null;
  status: BaselineStatus;
  changes: string[];
}

export interface BaselinePortChange {
  ecu: string;
  changes: string[];
}

export interface BaselineMatrixChange {
  name: string;
  kind: string;
  status: BaselineStatus;
  changes: string[];
}

export interface BaselineDiff {
  stamp: string;
  baseline_interfaces: number;
  current_interfaces: number;
  added: number;
  removed: number;
  changed: number;
  unchanged: number;
  ports_changed: number;
  ports: BaselinePortChange[];
  baseline_services: number;
  current_services: number;
  services_added: number;
  services_removed: number;
  services_changed: number;
  matrix_changed: number;
  matrix_changes: BaselineMatrixChange[];
  entries: BaselineEntry[];
}

export interface TraceRow {
  signal: Key;
  signal_name: string;
  pdu: string | null;
  frame: string | null;
  network: string | null;
  senders: string[];
  receivers: string[];
  interface: Key | null;
  interface_name: string | null;
  element: Key | null;
  element_name: string | null;
  data_type: Key | null;
  data_type_name: string | null;
  status: string;
  exported: boolean;
}

export interface DbcReport {
  stamp: string;
  path: string | null;
  network: string;
  frames: number;
  signals: number;
  lines: ReportLine[];
}

export type TrafficStatus = "Ok" | "High" | "Over" | "Unknown";

export interface FrameTraffic {
  key: Key;
  name: string;
  length: number;
  cycle_ms: number | null;
  periodic: boolean;
  frames_per_second: number;
  bytes_per_second: number;
  share_percent: number | null;
  bus_bits: number | null;
  bus_share_percent: number | null;
  can_id: number | null;
  extended: boolean;
  bus_time_ms: number | null;
}

export interface NetworkTraffic {
  key: Key;
  name: string;
  medium: string;
  can_fd: boolean;
  nominal_rate: number | null;
  data_rate: number | null;
  capacity_bytes_per_second: number | null;
  capacity_basis: string;
  frame_count: number;
  cyclic_frames: number;
  event_frames: number;
  standard_ids: number;
  extended_ids: number;
  longest_frame: string | null;
  longest_frame_ms: number | null;
  payload_bytes_per_second: number;
  utilization_percent: number | null;
  estimated_bus_load_percent: number | null;
  load_basis: string;
  status: TrafficStatus;
  frames: FrameTraffic[];
  notes: string[];
}

export interface GatewayTraffic {
  name: string;
  networks: string[];
  sent_frames: number;
  received_frames: number;
}

export interface TrafficReport {
  networks: NetworkTraffic[];
  gateways: GatewayTraffic[];
  total_frames: number;
  notes: string[];
}

export interface ExportSignal {
  key: Key;
  name: string;
  exported: boolean;
}

export interface ExportVariant {
  code: number;
  initial: boolean;
  signals: ExportSignal[];
}

export interface ExportMultiplexed {
  pdu: Key;
  name: string;
  selector: ExportSignal | null;
  dynamic: ExportVariant[];
  static_signals: ExportSignal[];
}

export interface PlanResponse {
  plan: ExportPlan;
  summary: string;
  baseline: BaselineDiff | null;
}

export interface FileResponse<T> {
  filename: string;
  content: string;
  report: T;
}

export interface ProjectFileResponse {
  filename: string;
  content: string;
}

export interface FibexReport {
  stamp: string;
  path: string | null;
  network: string;
  frames: number;
  pdus: number;
  signals: number;
  lines: ReportLine[];
}
