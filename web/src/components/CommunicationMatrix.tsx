import { useState } from "preact/hooks";
import type { Key, Snapshot } from "../types";

interface Props {
  snapshot: Snapshot;
  onSelect: (key: Key) => void;
  onContextMenu?: (key: Key, event: MouseEvent) => void;
  onOpenEthernet?: () => void;
}

function Envelope() {
  return (
    <svg
      viewBox="0 0 24 24"
      width="14"
      height="14"
      fill="none"
      stroke="currentColor"
      stroke-width="1.8"
      stroke-linecap="round"
      stroke-linejoin="round"
      aria-hidden="true"
    >
      <rect x="3" y="5" width="18" height="14" rx="2" />
      <path d="m4 7 8 6 8-6" />
    </svg>
  );
}

export function CommunicationMatrix({
  snapshot,
  onSelect,
  onContextMenu,
  onOpenEthernet,
}: Props) {
  const { comm, communication_matrix: matrix } = snapshot;
  const [cell, setCell] = useState<{ sender: number; receiver: number } | null>(() => {
    const first = matrix.links[0];
    return first ? { sender: first.sender, receiver: first.receiver } : null;
  });
  const ecuName = (id: number) => comm.ecus.find((ecu) => ecu.id === id)?.name ?? `ECU ${id}`;
  const frameName = (id: number | null | undefined) =>
    id == null ? "Frame" : comm.frames.find((frame) => frame.id === id)?.name ?? `Frame ${id}`;
  const bundleName = (id: number) =>
    comm.soad_bundles?.find((bundle) => bundle.id === id)?.name ?? `SoAd bundle ${id}`;
  const networkName = (id: number) =>
    comm.networks.find((network) => network.id === id)?.name ?? `Network ${id}`;
  const pduName = (id: number) =>
    comm.pdus.find((pdu) => pdu.id === id)?.name ?? `PDU ${id}`;
  const gatewayRoutes = comm.gateway_routes ?? [];
  const messageName = (message: { frame?: number; bundle?: number }) =>
    message.bundle == null ? frameName(message.frame) : bundleName(message.bundle);
  const links = new Map(
    matrix.links.map((link) => [`${link.sender}:${link.receiver}`, link]),
  );
  const active = cell == null ? null : links.get(`${cell.sender}:${cell.receiver}`) ?? null;
  const routes = matrix.links.reduce((sum, link) => sum + link.messages.length, 0);
  const soadWithoutSender = matrix.soad_without_sender ?? [];
  const soadWithoutReceiver = matrix.soad_without_receiver ?? [];
  const outside =
    new Set([...matrix.without_sender, ...matrix.without_receiver]).size +
    new Set([...soadWithoutSender, ...soadWithoutReceiver]).size;

  if (comm.ecus.length === 0) {
    return (
      <section className="panel">
        <h3>No ECUs</h3>
        <p className="hint">Import a matrix or add an ECU to build the communication matrix.</p>
      </section>
    );
  }

  return (
    <div className="communication-page">
      <div className="comm-toolbar">
        <p className="hint">
          Rows send, columns receive. A blue cell counts the messages sent from that row's
          ECU to that column's ECU; select a cell to list them.
        </p>
        <div className="comm-stats">
          <span>
            {matrix.links.length} ECU link{matrix.links.length === 1 ? "" : "s"}
          </span>
          <span>
            {routes} message route{routes === 1 ? "" : "s"}
          </span>
          {outside > 0 && <span className="comm-gap-chip">{outside} outside matrix</span>}
        </div>
      </div>

      <div className="comm-grid-wrap">
        <table className="comm-grid">
          <thead>
            <tr>
              <th className="comm-corner">
                Sender ↓ <span>/ Receiver →</span>
              </th>
              {comm.ecus.map((ecu) => (
                <th key={ecu.id} title={ecu.name}>
                  {ecu.name}
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            {comm.ecus.map((sender) => (
              <tr key={sender.id}>
                <th title={sender.name}>{sender.name}</th>
                {comm.ecus.map((receiver) => {
                  if (sender.id === receiver.id) {
                    return (
                      <td
                        className="comm-self"
                        key={receiver.id}
                        title={`${sender.name} does not address itself`}
                      />
                    );
                  }
                  const link = links.get(`${sender.id}:${receiver.id}`);
                  if (!link) {
                    return (
                      <td
                        className="comm-empty"
                        key={receiver.id}
                        title={`No message from ${sender.name} to ${receiver.name}`}
                      />
                    );
                  }
                  const names = link.messages.map(messageName).join(", ");
                  return (
                    <td key={receiver.id}>
                      <button
                        className={
                          cell?.sender === sender.id && cell.receiver === receiver.id
                            ? "comm-cell active"
                            : "comm-cell"
                        }
                        title={`${sender.name} → ${receiver.name}: ${link.messages.length} message(s) · ${names}`}
                        aria-label={`${sender.name} to ${receiver.name}, ${link.messages.length} messages`}
                        onClick={() =>
                          setCell({ sender: sender.id, receiver: receiver.id })
                        }
                      >
                        <Envelope />
                        <span>{link.messages.length}</span>
                      </button>
                    </td>
                  );
                })}
              </tr>
            ))}
          </tbody>
        </table>
      </div>

      <section className="panel comm-detail">
        <h3>
          {active && cell
            ? `${ecuName(cell.sender)} → ${ecuName(cell.receiver)}`
            : "Cell detail"}
        </h3>
        {active ? (
          <>
            <p className="hint">
              {active.messages.length} message{active.messages.length === 1 ? "" : "s"} sent
              from {ecuName(active.sender)} to {ecuName(active.receiver)}.
            </p>
            <div className="comm-messages">
              {active.messages.map((message) => {
                const bundle =
                  message.bundle == null
                    ? null
                    : comm.soad_bundles?.find((item) => item.id === message.bundle) ?? null;
                const frame =
                  message.bundle == null && message.frame != null
                    ? comm.frames.find((item) => item.id === message.frame) ?? null
                    : null;
                const network =
                  message.network == null
                    ? null
                    : comm.networks.find((item) => item.id === message.network) ?? null;
                const payload = message.pdus
                  .flatMap((id) => {
                    const pdu = comm.pdus.find((item) => item.id === id);
                    return pdu && pdu.name !== frame?.name ? [pdu.name] : [];
                  })
                  .join(", ");
                const meta = [
                  network?.name,
                  frame == null ? null : `${frame.length} B`,
                  frame?.cycle_ms == null ? null : `${frame.cycle_ms} ms`,
                  payload || null,
                  `${message.signals} signal${message.signals === 1 ? "" : "s"}`,
                ].filter(Boolean);
                const key =
                  bundle == null ? `frame-${message.frame}` : `bundle-${bundle.id}`;
                return (
                  <button
                    className="comm-message"
                    key={key}
                    title={
                      bundle == null
                        ? `Open ${frameName(message.frame)}`
                        : `Open ${bundle.name} on the Ethernet page`
                    }
                    onClick={() => {
                      if (bundle != null) {
                        onOpenEthernet?.();
                      } else if (message.frame != null) {
                        onSelect({ kind: "Frame", id: message.frame });
                      }
                    }}
                    onContextMenu={(event) => {
                      if (bundle != null || message.frame == null || !onContextMenu) return;
                      event.preventDefault();
                      onContextMenu({ kind: "Frame", id: message.frame }, event);
                    }}
                  >
                    <span className="comm-message-icon">
                      <Envelope />
                    </span>
                    <span className="comm-message-name">{messageName(message)}</span>
                    <span className="comm-message-meta">{meta.join(" · ")}</span>
                  </button>
                );
              })}
            </div>
          </>
        ) : (
          <p className="hint">
            {matrix.links.length === 0
              ? "No message has both a sender and a receiver yet. Set PDU directions, SoAd socket roles, or Frame directions first."
              : "Select a blue cell to list the messages sent between two ECUs."}
          </p>
        )}
      </section>

      {outside > 0 && (
        <section className="panel comm-outside">
          <h3>Messages outside the matrix</h3>
          <p className="hint">
            A message appears in a cell only when it has a sender and a receiver. Frame
            directions come from its PDUs; SoAd directions come from I-PDU ports or the
            bundle's server/client sockets.
          </p>
          {matrix.without_sender.length > 0 && (
            <div className="comm-gap">
              <span className="inspector-label">Frame · no sender</span>
              <div className="ref-list">
                {matrix.without_sender.map((id) => (
                  <button
                    className="link"
                    key={id}
                    onClick={() => onSelect({ kind: "Frame", id })}
                    onContextMenu={(event) => {
                      if (!onContextMenu) return;
                      event.preventDefault();
                      onContextMenu({ kind: "Frame", id }, event);
                    }}
                  >
                    {frameName(id)}
                  </button>
                ))}
              </div>
            </div>
          )}
          {matrix.without_receiver.length > 0 && (
            <div className="comm-gap">
              <span className="inspector-label">Frame · no receiver</span>
              <div className="ref-list">
                {matrix.without_receiver.map((id) => (
                  <button
                    className="link"
                    key={id}
                    onClick={() => onSelect({ kind: "Frame", id })}
                    onContextMenu={(event) => {
                      if (!onContextMenu) return;
                      event.preventDefault();
                      onContextMenu({ kind: "Frame", id }, event);
                    }}
                  >
                    {frameName(id)}
                  </button>
                ))}
              </div>
            </div>
          )}
          {soadWithoutSender.length > 0 && (
            <div className="comm-gap">
              <span className="inspector-label">SoAd · no sender</span>
              <div className="ref-list">
                {soadWithoutSender.map((id) => (
                  <button
                    className="link"
                    key={`soad-sender-${id}`}
                    onClick={() => onOpenEthernet?.()}
                  >
                    {bundleName(id)}
                  </button>
                ))}
              </div>
            </div>
          )}
          {soadWithoutReceiver.length > 0 && (
            <div className="comm-gap">
              <span className="inspector-label">SoAd · no receiver</span>
              <div className="ref-list">
                {soadWithoutReceiver.map((id) => (
                  <button
                    className="link"
                    key={`soad-receiver-${id}`}
                    onClick={() => onOpenEthernet?.()}
                  >
                    {bundleName(id)}
                  </button>
                ))}
              </div>
            </div>
          )}
        </section>
      )}

      {gatewayRoutes.length > 0 && (
        <section className="panel">
          <h3>Gateway routes</h3>
          <p className="hint">
            A PDU received on the source network is forwarded by the gateway ECU
            as the target PDU on the target network.
          </p>
          <div className="comm-gap">
            {gatewayRoutes.map((route) => (
              <div key={route.id} className="ref-list">
                <strong>{ecuName(route.gateway)}</strong>
                <span className="muted"> · </span>
                <button
                  className="link"
                  onClick={() => onSelect({ kind: "Network", id: route.source_network })}
                >
                  {networkName(route.source_network)}
                </button>
                <button
                  className="link"
                  onClick={() => onSelect({ kind: "Pdu", id: route.source_pdu })}
                >
                  {pduName(route.source_pdu)}
                </button>
                <span className="muted"> → </span>
                <button
                  className="link"
                  onClick={() => onSelect({ kind: "Network", id: route.target_network })}
                >
                  {networkName(route.target_network)}
                </button>
                <button
                  className="link"
                  onClick={() => onSelect({ kind: "Pdu", id: route.target_pdu })}
                >
                  {pduName(route.target_pdu)}
                </button>
              </div>
            ))}
          </div>
        </section>
      )}
    </div>
  );
}
