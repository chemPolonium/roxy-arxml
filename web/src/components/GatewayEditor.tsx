import { useState } from "preact/hooks";
import { api } from "../api";
import type { GatewayEdit, GatewaySignalEdit, Snapshot } from "../types";

interface Props {
  id: number | null;
  snapshot: Snapshot;
  onClose: () => void;
  onSaved: (snapshot: Snapshot) => void;
}

/// The root that actually reaches a network: a contained, multiplexed or
/// secured PDU travels with the object that carries it.
function routedRoot(snapshot: Snapshot, pduId: number): number | null {
  const byId = (id: number | null) =>
    id == null ? undefined : snapshot.comm.pdus.find((pdu) => pdu.id === id);
  let pdu = byId(pduId);
  let guard = 0;
  while (pdu && guard < snapshot.comm.pdus.length) {
    const parent = byId(pdu.container) ?? byId(pdu.multiplexed_parent) ?? byId(pdu.secured_parent);
    if (!parent) break;
    pdu = parent;
    guard += 1;
  }
  return pdu?.id ?? null;
}

function pduOnNetwork(snapshot: Snapshot, pduId: number, networkId: number): boolean {
  const root = routedRoot(snapshot, pduId);
  if (root == null) return false;
  const frame = snapshot.comm.frames.find((item) => item.pdu === root);
  if (frame?.network === networkId) return true;
  return (snapshot.comm.soad_bundles ?? []).some(
    (bundle) =>
      bundle.network === networkId &&
      bundle.pdus.some((route) => route.pdu === root),
  );
}

function routedPdus(snapshot: Snapshot, networkId: number | null) {
  if (networkId == null) return [];
  return snapshot.comm.pdus.filter((pdu) =>
    pduOnNetwork(snapshot, pdu.id, networkId),
  );
}

/// Every signal a PDU carries, including its contained, multiplexed and
/// secured child PDUs. The gateway backend validates against the same set.
function pduSignals(snapshot: Snapshot, pduId: number | null) {
  if (pduId == null) return [];
  const signalIds = new Set<number>();
  const seen = new Set<number>();
  const visit = (id: number) => {
    if (seen.has(id)) return;
    seen.add(id);
    const pdu = snapshot.comm.pdus.find((item) => item.id === id);
    if (!pdu) return;
    for (const signal of snapshot.comm.signals) {
      if (signal.pdu === id) signalIds.add(signal.id);
    }
    for (const child of snapshot.comm.pdus) {
      if (
        child.container === id ||
        child.multiplexed_parent === id ||
        child.secured_parent === id
      ) {
        visit(child.id);
      }
    }
  };
  visit(pduId);
  return snapshot.comm.signals.filter((signal) => signalIds.has(signal.id));
}

function firstRoute(snapshot: Snapshot) {
  const source = snapshot.comm.networks.find(
    (network) => routedPdus(snapshot, network.id).length > 0,
  );
  const target = snapshot.comm.networks.find(
    (network) =>
      network.id !== source?.id && routedPdus(snapshot, network.id).length > 0,
  );
  const gateway = snapshot.comm.ecus.find(
    (ecu) =>
      source != null &&
      target != null &&
      ecu.networks.includes(source.id) &&
      ecu.networks.includes(target.id),
  );
  return { source, target, gateway };
}

export function GatewayEditor({ id, snapshot, onClose, onSaved }: Props) {
  const route = snapshot.comm.gateway_routes?.find((item) => item.id === id);
  const fallback = route == null ? firstRoute(snapshot) : null;

  const [gateway, setGateway] = useState(
    String(route?.gateway ?? fallback?.gateway?.id ?? ""),
  );
  const [sourceNetwork, setSourceNetwork] = useState(
    String(route?.source_network ?? fallback?.source?.id ?? ""),
  );
  const [targetNetwork, setTargetNetwork] = useState(
    String(route?.target_network ?? fallback?.target?.id ?? ""),
  );
  const [sourcePdu, setSourcePdu] = useState(
    String(
      route?.source_pdu ??
        (fallback?.source ? routedPdus(snapshot, fallback.source.id)[0]?.id : "") ??
        "",
    ),
  );
  const [targetPdu, setTargetPdu] = useState(
    String(
      route?.target_pdu ??
        (fallback?.target ? routedPdus(snapshot, fallback.target.id)[0]?.id : "") ??
        "",
    ),
  );
  const [signalMappings, setSignalMappings] = useState<GatewaySignalEdit[]>(
    route?.signal_mappings?.map((mapping) => ({ ...mapping })) ?? [],
  );
  const [error, setError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);

  const sourceId = sourceNetwork === "" ? null : Number(sourceNetwork);
  const targetId = targetNetwork === "" ? null : Number(targetNetwork);
  const sourceOptions = routedPdus(snapshot, sourceId);
  const targetOptions = routedPdus(snapshot, targetId);
  const sourceSignals = pduSignals(
    snapshot,
    sourcePdu === "" ? null : Number(sourcePdu),
  );
  const targetSignals = pduSignals(
    snapshot,
    targetPdu === "" ? null : Number(targetPdu),
  );

  const changeSourcePdu = (value: string) => {
    setSourcePdu(value);
    const available = new Set(
      pduSignals(snapshot, value === "" ? null : Number(value)).map(
        (signal) => signal.id,
      ),
    );
    setSignalMappings((current) =>
      current.filter((mapping) => available.has(mapping.source)),
    );
  };

  const changeTargetPdu = (value: string) => {
    setTargetPdu(value);
    const available = new Set(
      pduSignals(snapshot, value === "" ? null : Number(value)).map(
        (signal) => signal.id,
      ),
    );
    setSignalMappings((current) =>
      current.filter((mapping) => available.has(mapping.target)),
    );
  };

  const addSignalMapping = () => {
    const source = sourceSignals.find(
      (signal) =>
        !signalMappings.some((mapping) => mapping.source === signal.id),
    );
    const target = targetSignals.find(
      (signal) =>
        !signalMappings.some((mapping) => mapping.target === signal.id),
    );
    if (!source || !target) {
      setError("源 PDU 或目标 PDU 中没有可再映射的信号。");
      return;
    }
    setSignalMappings((current) => [
      ...current,
      { source: source.id, target: target.id, factor: 1, offset: 0 },
    ]);
  };

  const updateSignalMapping = (
    index: number,
    patch: Partial<GatewaySignalEdit>,
  ) =>
    setSignalMappings((current) =>
      current.map((mapping, at) =>
        at === index ? { ...mapping, ...patch } : mapping,
      ),
    );

  const removeSignalMapping = (index: number) =>
    setSignalMappings((current) =>
      current.filter((_, at) => at !== index),
    );
  const gatewayOptions = snapshot.comm.ecus.filter(
    (ecu) =>
      (sourceId == null || ecu.networks.includes(sourceId)) &&
      (targetId == null || ecu.networks.includes(targetId)),
  );

  const changeSourceNetwork = (value: string) => {
    setSourceNetwork(value);
    setSignalMappings([]);
    const next = routedPdus(snapshot, value === "" ? null : Number(value));
    if (!next.some((pdu) => String(pdu.id) === sourcePdu)) {
      setSourcePdu(String(next[0]?.id ?? ""));
    }
    setGateway((current) => {
      const network = value === "" ? null : Number(value);
      const still = gatewayOptions.some(
        (ecu) => String(ecu.id) === current && (network == null || ecu.networks.includes(network)),
      );
      return still ? current : "";
    });
  };

  const changeTargetNetwork = (value: string) => {
    setTargetNetwork(value);
    setSignalMappings([]);
    const next = routedPdus(snapshot, value === "" ? null : Number(value));
    if (!next.some((pdu) => String(pdu.id) === targetPdu)) {
      setTargetPdu(String(next[0]?.id ?? ""));
    }
    setGateway((current) => {
      const network = value === "" ? null : Number(value);
      const still = gatewayOptions.some(
        (ecu) => String(ecu.id) === current && (network == null || ecu.networks.includes(network)),
      );
      return still ? current : "";
    });
  };

  const submit = async (event: Event) => {
    event.preventDefault();
    setError(null);
    if (gateway === "" || sourceNetwork === "" || targetNetwork === "") {
      setError("请选择网关 ECU 和两个网络。");
      return;
    }
    if (sourceNetwork === targetNetwork) {
      setError("源网络和目标网络必须不同。");
      return;
    }
    if (sourcePdu === "" || targetPdu === "") {
      setError("请选择能到达各网络的 PDU。");
      return;
    }
    if (sourcePdu === targetPdu) {
      setError("源 PDU 和目标 PDU 必须不同。");
      return;
    }
    if (
      signalMappings.some(
        (mapping) =>
          mapping.source === mapping.target ||
          !Number.isFinite(mapping.factor) ||
          mapping.factor === 0 ||
          !Number.isFinite(mapping.offset),
      )
    ) {
      setError("信号映射需要不同的源/目标信号，以及有限的非零 factor 和 offset。");
      return;
    }
    const edit: GatewayEdit = {
      id,
      gateway: Number(gateway),
      source_network: Number(sourceNetwork),
      source_pdu: Number(sourcePdu),
      target_network: Number(targetNetwork),
      target_pdu: Number(targetPdu),
      signal_mappings: signalMappings,
    };
    setSaving(true);
    try {
      const response = await api.saveGateway(edit);
      onSaved(response.project);
      onClose();
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : String(reason));
    } finally {
      setSaving(false);
    }
  };

  const remove = async () => {
    if (id == null) return;
    if (!window.confirm("删除此网关路由？")) return;
    setSaving(true);
    try {
      const next = await api.deleteGateway(id);
      onSaved(next);
      onClose();
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : String(reason));
    } finally {
      setSaving(false);
    }
  };

  return (
    <div
      className="modal-backdrop"
      onMouseDown={(event) => {
        if (event.target === event.currentTarget) onClose();
      }}
    >
      <form className="modal" onSubmit={(event) => void submit(event)}>
        <div className="modal-head">
          <h2>{id == null ? "新建" : "编辑"}网关路由</h2>
          <button type="button" className="link" onClick={onClose}>
            关闭
          </button>
        </div>

        <div className="form-grid">
          <label className="field span-2">
            <span>网关 ECU</span>
            <select
              value={gateway}
              onChange={(event) => setGateway(event.currentTarget.value)}
            >
              <option value="">（选择同时连接两个网络的 ECU）</option>
              {gatewayOptions.map((ecu) => (
                <option value={ecu.id} key={ecu.id}>
                  {ecu.name}
                </option>
              ))}
            </select>
            {gatewayOptions.length === 0 && (
              <span className="inline-note">
                没有 ECU 同时连接到所选的两个网络。
              </span>
            )}
          </label>

          <label className="field">
            <span>源网络</span>
            <select
              value={sourceNetwork}
              onChange={(event) => changeSourceNetwork(event.currentTarget.value)}
            >
              <option value="">（选择网络）</option>
              {snapshot.comm.networks.map((network) => (
                <option value={network.id} key={network.id}>
                  {network.name}
                </option>
              ))}
            </select>
          </label>
          <label className="field">
            <span>源 PDU</span>
            <select
              value={sourcePdu}
              onChange={(event) =>
                changeSourcePdu(event.currentTarget.value)
              }
            >
              <option value="">（选择 PDU）</option>
              {sourceOptions.map((pdu) => (
                <option value={pdu.id} key={pdu.id}>
                  {pdu.name}
                </option>
              ))}
            </select>
            {sourceOptions.length === 0 && (
              <span className="inline-note">
                没有 PDU 通过帧或 SoAd 连接束到达此网络。
              </span>
            )}
          </label>

          <label className="field">
            <span>目标网络</span>
            <select
              value={targetNetwork}
              onChange={(event) => changeTargetNetwork(event.currentTarget.value)}
            >
              <option value="">（选择网络）</option>
              {snapshot.comm.networks
                .filter((network) => String(network.id) !== sourceNetwork)
                .map((network) => (
                  <option value={network.id} key={network.id}>
                    {network.name}
                  </option>
                ))}
            </select>
          </label>
          <label className="field">
            <span>目标 PDU</span>
            <select
              value={targetPdu}
              onChange={(event) =>
                changeTargetPdu(event.currentTarget.value)
              }
            >
              <option value="">（选择 PDU）</option>
              {targetOptions.map((pdu) => (
                <option value={pdu.id} key={pdu.id}>
                  {pdu.name}
                </option>
              ))}
            </select>
            {targetOptions.length === 0 && (
              <span className="inline-note">
                没有 PDU 通过帧或 SoAd 连接束到达此网络。
              </span>
            )}
          </label>
        </div>

        <div className="panel-head" style={{ marginTop: "10px" }}>
          <h3>信号映射</h3>
          <button
            type="button"
            className="link"
            disabled={sourceSignals.length === 0 || targetSignals.length === 0}
            onClick={addSignalMapping}
          >
            + 添加
          </button>
        </div>
        <p className="hint">
          可选：把源 PDU 的信号转发为目标 PDU 的信号，
          <code>target = source × factor + offset</code>。不配置时只按 PDU 整体转发。
        </p>
        {sourceSignals.length === 0 || targetSignals.length === 0 ? (
          <div className="empty">源 PDU 或目标 PDU 没有可映射的信号。</div>
        ) : signalMappings.length === 0 ? (
          <div className="empty">未配置信号级映射。</div>
        ) : (
          <div className="table-wrap compact">
            <table>
              <thead>
                <tr>
                  <th>源信号</th>
                  <th>目标信号</th>
                  <th>Factor</th>
                  <th>Offset</th>
                  <th />
                </tr>
              </thead>
              <tbody>
                {signalMappings.map((mapping, index) => (
                  <tr key={`${mapping.source}-${index}`}>
                    <td>
                      <select
                        value={mapping.source}
                        onChange={(event) =>
                          updateSignalMapping(index, {
                            source: Number(event.currentTarget.value),
                          })
                        }
                      >
                        {sourceSignals.map((signal) => (
                          <option
                            value={signal.id}
                            key={signal.id}
                            disabled={signalMappings.some(
                              (other, at) =>
                                at !== index && other.source === signal.id,
                            )}
                          >
                            {signal.name}
                          </option>
                        ))}
                      </select>
                    </td>
                    <td>
                      <select
                        value={mapping.target}
                        onChange={(event) =>
                          updateSignalMapping(index, {
                            target: Number(event.currentTarget.value),
                          })
                        }
                      >
                        {targetSignals.map((signal) => (
                          <option
                            value={signal.id}
                            key={signal.id}
                            disabled={signalMappings.some(
                              (other, at) =>
                                at !== index && other.target === signal.id,
                            )}
                          >
                            {signal.name}
                          </option>
                        ))}
                      </select>
                    </td>
                    <td>
                      <input
                        type="number"
                        step="any"
                        value={mapping.factor}
                        onChange={(event) =>
                          updateSignalMapping(index, {
                            factor: Number(event.currentTarget.value),
                          })
                        }
                      />
                    </td>
                    <td>
                      <input
                        type="number"
                        step="any"
                        value={mapping.offset}
                        onChange={(event) =>
                          updateSignalMapping(index, {
                            offset: Number(event.currentTarget.value),
                          })
                        }
                      />
                    </td>
                    <td>
                      <button
                        type="button"
                        className="link"
                        onClick={() => removeSignalMapping(index)}
                      >
                        移除
                      </button>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}

        {error && <div className="form-error">{error}</div>}

        <div className="modal-actions">
          {id != null && (
            <button
              type="button"
              className="danger"
              style={{ marginRight: "auto" }}
              onClick={() => void remove()}
              disabled={saving}
            >
              删除
            </button>
          )}
          <button type="button" onClick={onClose}>
            取消
          </button>
          <button type="submit" className="primary" disabled={saving}>
            {saving ? "保存中…" : id == null ? "创建路由" : "保存修改"}
          </button>
        </div>
      </form>
    </div>
  );
}
