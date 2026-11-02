import { useState } from "preact/hooks";
import { api } from "../api";
import type { GatewayEdit, Snapshot } from "../types";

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
  const [error, setError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);

  const sourceId = sourceNetwork === "" ? null : Number(sourceNetwork);
  const targetId = targetNetwork === "" ? null : Number(targetNetwork);
  const sourceOptions = routedPdus(snapshot, sourceId);
  const targetOptions = routedPdus(snapshot, targetId);
  const gatewayOptions = snapshot.comm.ecus.filter(
    (ecu) =>
      (sourceId == null || ecu.networks.includes(sourceId)) &&
      (targetId == null || ecu.networks.includes(targetId)),
  );

  const changeSourceNetwork = (value: string) => {
    setSourceNetwork(value);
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
      setError("Choose the gateway ECU and both networks.");
      return;
    }
    if (sourceNetwork === targetNetwork) {
      setError("Source and target network must be different.");
      return;
    }
    if (sourcePdu === "" || targetPdu === "") {
      setError("Choose a PDU that reaches each network.");
      return;
    }
    if (sourcePdu === targetPdu) {
      setError("Source and target PDU must be different.");
      return;
    }
    const edit: GatewayEdit = {
      id,
      gateway: Number(gateway),
      source_network: Number(sourceNetwork),
      source_pdu: Number(sourcePdu),
      target_network: Number(targetNetwork),
      target_pdu: Number(targetPdu),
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
    if (!window.confirm("Delete this gateway route?")) return;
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
          <h2>{id == null ? "New" : "Edit"} gateway route</h2>
          <button type="button" className="link" onClick={onClose}>
            close
          </button>
        </div>

        <div className="form-grid">
          <label className="field span-2">
            <span>Gateway ECU</span>
            <select
              value={gateway}
              onChange={(event) => setGateway(event.currentTarget.value)}
            >
              <option value="">(choose an ECU on both networks)</option>
              {gatewayOptions.map((ecu) => (
                <option value={ecu.id} key={ecu.id}>
                  {ecu.name}
                </option>
              ))}
            </select>
            {gatewayOptions.length === 0 && (
              <span className="inline-note">
                No ECU is attached to both selected networks.
              </span>
            )}
          </label>

          <label className="field">
            <span>Source network</span>
            <select
              value={sourceNetwork}
              onChange={(event) => changeSourceNetwork(event.currentTarget.value)}
            >
              <option value="">(choose network)</option>
              {snapshot.comm.networks.map((network) => (
                <option value={network.id} key={network.id}>
                  {network.name}
                </option>
              ))}
            </select>
          </label>
          <label className="field">
            <span>Source PDU</span>
            <select
              value={sourcePdu}
              onChange={(event) => setSourcePdu(event.currentTarget.value)}
            >
              <option value="">(choose a PDU)</option>
              {sourceOptions.map((pdu) => (
                <option value={pdu.id} key={pdu.id}>
                  {pdu.name}
                </option>
              ))}
            </select>
            {sourceOptions.length === 0 && (
              <span className="inline-note">
                No PDU reaches this network through a frame or SoAd bundle.
              </span>
            )}
          </label>

          <label className="field">
            <span>Target network</span>
            <select
              value={targetNetwork}
              onChange={(event) => changeTargetNetwork(event.currentTarget.value)}
            >
              <option value="">(choose network)</option>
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
            <span>Target PDU</span>
            <select
              value={targetPdu}
              onChange={(event) => setTargetPdu(event.currentTarget.value)}
            >
              <option value="">(choose a PDU)</option>
              {targetOptions.map((pdu) => (
                <option value={pdu.id} key={pdu.id}>
                  {pdu.name}
                </option>
              ))}
            </select>
            {targetOptions.length === 0 && (
              <span className="inline-note">
                No PDU reaches this network through a frame or SoAd bundle.
              </span>
            )}
          </label>
        </div>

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
              Delete
            </button>
          )}
          <button type="button" onClick={onClose}>
            Cancel
          </button>
          <button type="submit" className="primary" disabled={saving}>
            {saving ? "Saving…" : id == null ? "Create route" : "Save changes"}
          </button>
        </div>
      </form>
    </div>
  );
}
