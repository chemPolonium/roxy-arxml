export function HelpPage() {
  return (
    <div className="help-page">
      <h2>What Roxy ARXML does</h2>
      <p>
        Roxy reads a communication matrix (AUTOSAR ARXML or DBC), lets you review
        and edit it, then generates the sender-receiver interfaces, data elements
        and data types that a system model binds to. The application component,
        its ports and behavior are built in Simulink System Composer.
      </p>
      <h3>Scope filters</h3>
      <p>
        Frames, PDUs, Signal Groups and Signals share a Scope bar above the table.
        Choose a Network and an ECU, then narrow the ECU to Sent, Received or either.
        The scope stays active while you move between those pages; Clear removes it,
        and the count shows how many rows remain.
      </p>
      <h3>Adding ARXML files</h3>
      <p>
        After importing an ARXML matrix, <strong>Add ARXML</strong> appends more extracts to
        the project instead of replacing it. Existing objects, hand edits, deletions and
        relationships win; a new object is matched by ARXML path, and a path that is already
        present is ignored. Only unmatched objects and the relationships they bring are
        added. Rules and hand edits to generated objects stay, but the project returns to
        Imported; Validate and Export stay disabled until Generate Interfaces runs again
        to include the new signals. A DBC is one self-contained matrix and cannot be
        appended to an ARXML project.
      </p>
      <h3>Context menus</h3>
      <p>
        Right-click a table row or a message in the Communication Matrix. The menu
        edits or renames the object, copies its name, opens related Frames, PDUs,
        payloads, Data Elements, Data Types and Interfaces, narrows the Scope to a
        Network or ECU, and lists the signals of a PDU. Data Type, Unit and Base Type
        rows can also show the objects that use them. Arrow keys move between items;
        Escape, an outside click, or a resize closes the menu. Delete stays last and
        keeps its confirmation.
      </p>
      <h3>AUTOSAR layers</h3>
      <table className="help-table">
        <thead>
          <tr><th>Layer</th><th>Objects</th><th>Where they are</th></tr>
        </thead>
        <tbody>
          <tr>
            <td>Communication</td>
            <td>Frame, PDU, I-Signal, Base Type, Compu Method</td>
            <td>Networks … Signals pages; Save Matrix writes them</td>
          </tr>
          <tr>
            <td>System mapping</td>
            <td>System Signal, Data Type Mapping Set</td>
            <td>Save Matrix writes system signals; export writes the mapping set</td>
          </tr>
          <tr>
            <td>Software application</td>
            <td>Sender-Receiver Interface, Data Element, ADT, IDT</td>
            <td>Interface / Data Elements / Data Types pages; export writes them</td>
          </tr>
          <tr>
            <td>Base definitions</td>
            <td>Unit, Compu Method, Base Type, Data Constraint</td>
            <td>Base Types / Units / Compu Methods pages; export writes the used ones</td>
          </tr>
        </tbody>
      </table>
      <p className="hint">
        A Signal is an I-Signal: its receivers are exactly the ECUs its PDU reaches.
        Edit receivers on the PDU page. Several I-Signals may reference one
        System signal; that is AUTOSAR fan-out, and every instance still belongs to
        one PDU. Edit the System signal on the Signal page. The Base type selector on
        that page chooses a declared SW-BASE-TYPE; its encoding decides signedness,
        and its width must hold the signal. Signals in one PDU cannot
        overlap and must fit the PDU length; an update bit must stay outside every
        signal and inside the PDU. A CAN FD ContainerIPdu appears on the PDUs page
        with Kind = Container; Properties lists the contained signal PDUs and all of
        their signals. The PDU editor creates a container from unframed signal PDUs
        and edits their header IDs or offsets. A Multiplexed PDU lists its static
        and dynamic child PDUs; the selector field and selector signal are edited on
        the parent, and every dynamic variant is generated as a data element. Export
        Preview lists each selector code and its signals so the component can switch
        on the selector value. A SecuredIPdu appears with Kind = Secured and points
        to its payload PDU; Properties lists the secure form, header, data ID,
        freshness value ID and referenced authentication/freshness properties. The
        payload supplies the generated application signals; the authenticator and
        freshness value are not data elements. With the separate authenticator form,
        the payload travels in its own frame; otherwise the payload must stay
        unframed and travels inside the secured PDU.
      </p>
      <p className="hint">
        A Compu Method can be Linear, Text Table, or Linear + Text Table. The
        combined form writes one linear scale plus exact text values. Every
        generated data element gets its own ApplicationDataType, named after its
        signal (EngineSpeed), paired with a same-named implementation type
        through a DATA-TYPE-MAP, so one element's type can change without
        touching another.
      </p>
      <p className="hint">
        Ethernet VLAN IDs and the physical layer are edited on the Network; each VLAN
        is written as its own EthernetPhysicalChannel and a frame chooses its VLAN.
        The ECU editor chooses that ECU's coupling-port VLAN memberships and default
        VLAN; the writer emits VLAN-MEMBERSHIPS and DEFAULT-VLAN-REF. The PHY goes to
        each ECU coupling port. ECUs on Ethernet can carry a unicast EUI-48 MAC,
        written on their Ethernet communication controller. Generic, user-defined and
        IEEE 1722 frame kinds are preserved when writing.
      </p>
      <h3>What the export contains</h3>
      <ul>
        <li>Sender-receiver interfaces with their data elements.</li>
        <li>An ApplicationDataType for every data element, plus same-named implementation types, units, compu methods and data constraints.</li>
        <li>The data type mapping set, with one DATA-TYPE-MAP per application type.</li>
        <li>No software component, ports or internal behavior: build those in System Composer and point the component's data type mapping reference at <code>&lt;package&gt;/DataTypeMappings/RoxyDataTypeMappings</code>.</li>
      </ul>
      <p className="hint">
        Interfaces, data elements and data types can be edited from Properties.
        Interface names, element owner/type/note and data type names, base types,
        units and scaling are kept across Generate and reported as RXA-2205.
        The Description field on matrix and generated objects is the AUTOSAR
        <code>DESC</code> paragraph, written as language-tagged L-2 text; it is
        separate from LONG-NAME and generic ANNOTATIONS.
      </p>

      <h2>AUTOSAR naming guide</h2>
      <p>
        Names are English CamelCase. The schema allows{" "}
        <code>[a-zA-Z][a-zA-Z0-9_]&#123;0,127&#125;</code>, but the AUTOSAR SW-C
        naming convention forbids underscores and element-kind prefixes for the
        elements it covers.
      </p>
      <h3>Hard constraints</h3>
      <ul>
        <li>Short names start with a letter and contain only letters and digits.</li>
        <li>Length is 1–128 characters; references use absolute or relative shortName paths.</li>
        <li>Uniqueness is checked case-insensitively: <code>Status</code> and <code>status</code> cannot coexist.</li>
      </ul>
      <h3>Concepts</h3>
      <table className="help-table">
        <thead>
          <tr><th>Concept</th><th>Rule</th><th>Example</th></tr>
        </thead>
        <tbody>
          <tr><td>ECU</td><td>Role name</td><td>EngineControl, BodyControl</td></tr>
          <tr><td>CAN cluster</td><td>Network name</td><td>CanPt, CanBd</td></tr>
          <tr><td>Ethernet cluster</td><td>Network name; frames use length and have no FRAME-TYPE</td><td>EthBackbone, CameraStatus</td></tr>
          <tr><td>Frame / PDU</td><td>Content stem; add an instance when needed</td><td>EngineStatus, Mcu1StatusA</td></tr>
          <tr><td>Signal</td><td>Physical field name; instance prefix only when ambiguous</td><td>EngineSpeed, Mcu1Speed</td></tr>
          <tr><td>Interface</td><td>Content name, no kind prefix or instance</td><td>EngineStatus, WheelSpeed</td></tr>
          <tr><td>Data element</td><td>Field name</td><td>EngineSpeed, DoorLockStatus</td></tr>
          <tr><td>Data type</td><td>Signal meaning, no base type or kind prefix</td><td>EngineSpeed, GearPosition, GearRatio</td></tr>
          <tr><td>Unit</td><td>Readable ASCII name, original in DISPLAY-NAME</td><td>rpm, Nm, Pct, kmPerH</td></tr>
        </tbody>
      </table>
      <h3>Naming checklist</h3>
      <ul>
        <li>No underscores. Use capitals to separate words: <code>EngineControlEngineStatus</code>.</li>
        <li>No <code>If_</code>, <code>CM_</code>, <code>DC_</code> or <code>P_</code> kind prefixes.</li>
        <li>Frame and PDU may share the same content stem in different packages.</li>
        <li>The standard <code>AUTOSAR_Platform</code> package keeps its standard spelling.</li>
      </ul>
      <p className="hint">
        Source names that cannot be written unchanged become Info lines (RXA-3210);
        the file always contains the sanitized, case-insensitively unique name.
      </p>
    </div>
  );
}
