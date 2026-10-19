export function HelpPage() {
  return (
    <div className="help-page">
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
          <tr><td>Ethernet cluster</td><td>Network name; frames use FRAME-TYPE and length</td><td>EthBackbone, CameraStatus</td></tr>
          <tr><td>Frame / PDU</td><td>Content stem; add an instance when needed</td><td>EngineStatus, Mcu1StatusA</td></tr>
          <tr><td>Signal</td><td>Physical field name; instance prefix only when ambiguous</td><td>EngineSpeed, Mcu1Speed</td></tr>
          <tr><td>Interface</td><td>Content name, no kind prefix or instance</td><td>EngineStatus, WheelSpeed</td></tr>
          <tr><td>Data element</td><td>Field name</td><td>EngineSpeed, DoorLockStatus</td></tr>
          <tr><td>Data type</td><td>Base + unit or signal meaning, CamelCase</td><td>uint16Rpm, uint8DegC, uint16GearRatio</td></tr>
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
