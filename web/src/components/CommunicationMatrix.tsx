import { useState } from "preact/hooks";
import type { Key, Snapshot } from "../types";

interface Props {
  snapshot: Snapshot;
  onSelect: (key: Key) => void;
  onContextMenu?: (key: Key, event: MouseEvent) => void;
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

export function CommunicationMatrix({ snapshot, onSelect, onContextMenu }: Props) {
  const { comm, communication_matrix: matrix } = snapshot;
  const [cell, setCell] = useState<{ sender: number; receiver: number } | null>(() => {
    const first = matrix.links[0];
    return first ? { sender: first.sender, receiver: first.receiver } : null;
  });
  const ecuName = (id: number) => comm.ecus.find((ecu) => ecu.id === id)?.name ?? `ECU ${id}`;
  const frameName = (id: number) =>
    comm.frames.find((frame) => frame.id === id)?.name ?? `Frame ${id}`;
  const links = new Map(
    matrix.links.map((link) => [`${link.sender}:${link.receiver}`, link]),
  );
  const active = cell == null ? null : links.get(`${cell.sender}:${cell.receiver}`) ?? null;
  const routes = matrix.links.reduce((sum, link) => sum + link.messages.length, 0);
  const outside = new Set([...matrix.without_sender, ...matrix.without_receiver]).size;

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
          Rows send, columns receive. A blue cell counts the frames sent from that row's ECU
          to that column's ECU; select a cell to list them.
        </p>
        <div className="comm-stats">
          <span>
            {matrix.links.length} ECU link{matrix.links.length === 1 ? "" : "s"}
          </span>
          <span>
            {routes} frame route{routes === 1 ? "" : "s"}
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
                        title={`No frame from ${sender.name} to ${receiver.name}`}
                      />
                    );
                  }
                  const names = link.messages
                    .map((message) => frameName(message.frame))
                    .join(", ");
                  return (
                    <td key={receiver.id}>
                      <button
                        className={
                          cell?.sender === sender.id && cell.receiver === receiver.id
                            ? "comm-cell active"
                            : "comm-cell"
                        }
                        title={`${sender.name} → ${receiver.name}: ${link.messages.length} frame(s) · ${names}`}
                        aria-label={`${sender.name} to ${receiver.name}, ${link.messages.length} frames`}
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
              {active.messages.length} frame{active.messages.length === 1 ? "" : "s"} sent from{" "}
              {ecuName(active.sender)} to {ecuName(active.receiver)}.
            </p>
            <div className="comm-messages">
              {active.messages.map((message) => {
                const frame = comm.frames.find((item) => item.id === message.frame) ?? null;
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
                return (
                  <button
                    className="comm-message"
                    key={message.frame}
                    title={`Open ${frameName(message.frame)}`}
                    onClick={() => onSelect({ kind: "Frame", id: message.frame })}
                    onContextMenu={(event) => {
                      if (!onContextMenu) return;
                      event.preventDefault();
                      onContextMenu({ kind: "Frame", id: message.frame }, event);
                    }}
                  >
                    <span className="comm-message-icon">
                      <Envelope />
                    </span>
                    <span className="comm-message-name">{frameName(message.frame)}</span>
                    <span className="comm-message-meta">{meta.join(" · ")}</span>
                  </button>
                );
              })}
            </div>
          </>
        ) : (
          <p className="hint">
            {matrix.links.length === 0
              ? "No frame has both a sender and a receiver yet. Set both on the Frame page."
              : "Select a blue cell to list the frames sent between two ECUs."}
          </p>
        )}
      </section>

      {outside > 0 && (
        <section className="panel comm-outside">
          <h3>Frames outside the matrix</h3>
          <p className="hint">
            A frame appears in a cell only when it has a sender and a receiver; the receiver
            comes from the frame's PDU.
          </p>
          {matrix.without_sender.length > 0 && (
            <div className="comm-gap">
              <span className="inspector-label">No sender</span>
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
              <span className="inspector-label">No receiver</span>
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
        </section>
      )}
    </div>
  );
}
