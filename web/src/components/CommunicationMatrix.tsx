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
        <h3>无 ECU</h3>
        <p className="hint">导入矩阵或添加 ECU 以构建通信矩阵。</p>
      </section>
    );
  }

  return (
    <div className="communication-page">
      <div className="comm-toolbar">
        <p className="hint">
          行为发送方，列为接收方。蓝色单元格统计该行 ECU 发往该列 ECU 的消息数量；选中单元格可列出这些消息。
        </p>
        <div className="comm-stats">
          <span>{matrix.links.length} 条 ECU 链路</span>
          <span>{routes} 条消息路由</span>
          {outside > 0 && <span className="comm-gap-chip">{outside} 条矩阵外消息</span>}
        </div>
      </div>

      <div className="comm-grid-wrap">
        <table className="comm-grid">
          <thead>
            <tr>
              <th className="comm-corner">
                发送方 ↓ <span>/ 接收方 →</span>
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
                        title={`${sender.name} 不向自身发送`}
                      />
                    );
                  }
                  const link = links.get(`${sender.id}:${receiver.id}`);
                  if (!link) {
                    return (
                      <td
                        className="comm-empty"
                        key={receiver.id}
                        title={`${sender.name} 到 ${receiver.name} 无消息`}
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
                        title={`${sender.name} → ${receiver.name}：${link.messages.length} 条消息 · ${names}`}
                        aria-label={`${sender.name} 到 ${receiver.name}，${link.messages.length} 条消息`}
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
            : "单元格详情"}
        </h3>
        {active ? (
          <>
            <p className="hint">
              {active.messages.length} 条消息由 {ecuName(active.sender)} 发送至{" "}
              {ecuName(active.receiver)}。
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
                  `${message.signals} 个信号`,
                ].filter(Boolean);
                const key =
                  bundle == null ? `frame-${message.frame}` : `bundle-${bundle.id}`;
                return (
                  <button
                    className="comm-message"
                    key={key}
                    title={
                      bundle == null
                        ? `打开 ${frameName(message.frame)}`
                        : `在以太网页面打开 ${bundle.name}`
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
              ? "尚无同时具备发送方和接收方的消息。请先设置 PDU 方向、SoAd 套接字角色或帧方向。"
              : "选中蓝色单元格可列出两个 ECU 之间发送的消息。"}
          </p>
        )}
      </section>

      {outside > 0 && (
        <section className="panel comm-outside">
          <h3>矩阵外消息</h3>
          <p className="hint">
            消息只有同时具备发送方和接收方时才会出现在单元格中。帧方向来自其 PDU；SoAd
            方向来自 I-PDU 端口或连接束的服务器/客户端套接字。
          </p>
          {matrix.without_sender.length > 0 && (
            <div className="comm-gap">
              <span className="inspector-label">帧 · 无发送方</span>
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
              <span className="inspector-label">帧 · 无接收方</span>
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
              <span className="inspector-label">SoAd · 无发送方</span>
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
              <span className="inspector-label">SoAd · 无接收方</span>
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
          <h3>网关路由</h3>
          <p className="hint">
            网关 ECU 将源网络上接收的 PDU 转发为目标网络上的目标 PDU。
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
