import { useState } from "preact/hooks";
import { api } from "../api";
import type {
  Snapshot,
  SoAdBundleEdit,
  SoAdSocketEdit,
} from "../types";

export type SoadKind = "socket" | "bundle";

interface Props {
  kind: SoadKind;
  id: number | null;
  snapshot: Snapshot;
  onClose: () => void;
  onSaved: (snapshot: Snapshot) => void;
}

interface RouteDraft {
  pdu: number;
  header: string;
  groups: string;
}

const ADDRESS_SOURCES = ["", "FIXED", "DHCPV4", "AUTO-IP", "AUTO-IP-DOIP"];

function text(value: string | null | undefined): string {
  return value ?? "";
}

function numberOrNull(value: string): number | null {
  return value.trim() === "" ? null : Number(value);
}

export function SoadEditor({ kind, id, snapshot, onClose, onSaved }: Props) {
  const networkList = snapshot.comm.networks.filter(
    (network) => network.medium.toLowerCase() === "ethernet",
  );
  const socket =
    kind === "socket" && id != null
      ? snapshot.comm.socket_addresses?.find((item) => item.id === id)
      : undefined;
  const bundle =
    kind === "bundle" && id != null
      ? snapshot.comm.soad_bundles?.find((item) => item.id === id)
      : undefined;

  const [name, setName] = useState(socket?.name ?? bundle?.name ?? "");
  const [networkId, setNetworkId] = useState(
    String(socket?.network ?? bundle?.network ?? networkList[0]?.id ?? ""),
  );
  const [vlanId, setVlanId] = useState(
    socket?.vlan_id != null
      ? String(socket.vlan_id)
      : bundle?.vlan_id != null
        ? String(bundle.vlan_id)
        : "",
  );
  const [ecuId, setEcuId] = useState(String(socket?.ecu ?? ""));
  const [endpoint, setEndpoint] = useState(text(socket?.endpoint));
  const [ipAddress, setIpAddress] = useState(text(socket?.ip_address));
  const [networkMask, setNetworkMask] = useState(text(socket?.network_mask));
  const [addressSource, setAddressSource] = useState(
    socket?.address_source ?? "",
  );
  const [defaultGateway, setDefaultGateway] = useState(
    text(socket?.default_gateway),
  );
  const [transport, setTransport] = useState(socket?.transport ?? "UDP");
  const [port, setPort] = useState(
    socket?.port != null ? String(socket.port) : "",
  );
  const [provided, setProvided] = useState(
    (socket?.provided_services ?? []).join(", "),
  );
  const [consumed, setConsumed] = useState(
    (socket?.consumed_services ?? []).join(", "),
  );
  const [client, setClient] = useState(String(bundle?.client ?? ""));
  const [server, setServer] = useState(String(bundle?.server ?? ""));
  const [routes, setRoutes] = useState<RouteDraft[]>(
    bundle?.pdus.map((route) => ({
      pdu: route.pdu,
      header: route.header_id == null ? "" : String(route.header_id),
      groups: route.routing_groups.join(", "),
    })) ?? [],
  );
  const [error, setError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);

  const network = networkList.find((item) => item.id === Number(networkId));
  const sockets = (snapshot.comm.socket_addresses ?? []).filter(
    (item) =>
      String(item.network ?? "") === networkId &&
      String(item.vlan_id ?? "") === vlanId,
  );
  const availablePdus = snapshot.comm.pdus;

  const changeNetwork = (value: string) => {
    setNetworkId(value);
    const next = networkList.find((item) => item.id === Number(value));
    if (!next?.vlans.includes(Number(vlanId)) && vlanId !== "") setVlanId("");
    if (kind === "bundle") {
      setClient("");
      setServer("");
    }
  };

  const updateRoute = (index: number, patch: Partial<RouteDraft>) => {
    setRoutes((current) =>
      current.map((route, position) =>
        position === index ? { ...route, ...patch } : route,
      ),
    );
  };

  const addRoute = () => {
    const used = new Set(routes.map((route) => route.pdu));
    const next = availablePdus.find((pdu) => !used.has(pdu.id));
    if (!next) {
      setError("Every PDU is already routed by this bundle.");
      return;
    }
    setRoutes((current) => [
      ...current,
      { pdu: next.id, header: "", groups: "" },
    ]);
  };

  const submit = async (event: Event) => {
    event.preventDefault();
    setError(null);
    if (name.trim() === "") {
      setError("A name is required.");
      return;
    }
    if (networkId === "") {
      setError("Add an Ethernet network first.");
      return;
    }
    if (kind === "socket") {
      if (ecuId === "") {
        setError("Choose the ECU that owns this SocketAddress.");
        return;
      }
      const parsedPort = numberOrNull(port);
      if (parsedPort != null && (!Number.isInteger(parsedPort) || parsedPort < 0 || parsedPort > 65535)) {
        setError("Port must be an integer between 0 and 65535.");
        return;
      }
      const edit: SoAdSocketEdit = {
        id,
        name: name.trim(),
        network: Number(networkId),
        vlan_id: vlanId === "" ? null : Number(vlanId),
        ecu: Number(ecuId),
        endpoint: endpoint.trim() === "" ? null : endpoint.trim(),
        ip_address: ipAddress.trim() === "" ? null : ipAddress.trim(),
        network_mask: networkMask.trim() === "" ? null : networkMask.trim(),
        address_source: addressSource === "" ? null : addressSource,
        default_gateway:
          defaultGateway.trim() === "" ? null : defaultGateway.trim(),
        transport,
        port: parsedPort,
        provided_services: splitServices(provided),
        consumed_services: splitServices(consumed),
      };
      setSaving(true);
      try {
        const response = await api.saveSocket(edit);
        onSaved(response.project);
        onClose();
      } catch (reason) {
        setError(reason instanceof Error ? reason.message : String(reason));
      } finally {
        setSaving(false);
      }
      return;
    }

    if (client === "" || server === "") {
      setError("Choose both the client and server SocketAddress.");
      return;
    }
    if (client === server) {
      setError("Client and server must be different sockets.");
      return;
    }
    if (routes.length === 0) {
      setError("Add at least one PDU route.");
      return;
    }
    const parsedRoutes = [];
    for (const route of routes) {
      const header = route.header.trim() === "" ? null : Number(route.header);
      if (header != null && (!Number.isInteger(header) || header < 0)) {
        setError("Header ID must be a non-negative integer.");
        return;
      }
      parsedRoutes.push({
        pdu: route.pdu,
        header_id: header,
        routing_groups: splitGroups(route.groups),
      });
    }
    const edit: SoAdBundleEdit = {
      id,
      name: name.trim(),
      network: Number(networkId),
      vlan_id: vlanId === "" ? null : Number(vlanId),
      client: Number(client),
      server: Number(server),
      pdus: parsedRoutes,
    };
    setSaving(true);
    try {
      const response = await api.saveBundle(edit);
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
    const label = name.trim() || (kind === "socket" ? "SocketAddress" : "SoAd bundle");
    if (!window.confirm(`Delete ${label}?`)) return;
    setSaving(true);
    try {
      const next =
        kind === "socket" ? await api.deleteSocket(id) : await api.deleteBundle(id);
      onSaved(next);
      onClose();
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : String(reason));
    } finally {
      setSaving(false);
    }
  };

  const label = kind === "socket" ? "SocketAddress" : "SoAd bundle";

  return (
    <div
      className="modal-backdrop"
      onMouseDown={(event) => {
        if (event.target === event.currentTarget) onClose();
      }}
    >
      <form className="modal frame-modal" onSubmit={(event) => void submit(event)}>
        <div className="modal-head">
          <h2>
            {id == null ? "New" : "Edit"} {label}
          </h2>
          <button type="button" className="link" onClick={onClose}>
            close
          </button>
        </div>

        <div className="form-grid">
          <label className="field span-2">
            <span>Name</span>
            <input
              autoFocus
              value={name}
              onInput={(event) => setName((event.currentTarget as HTMLInputElement).value)}
            />
          </label>
          <label className="field">
            <span>Network</span>
            <select
              value={networkId}
              onChange={(event) => changeNetwork(event.currentTarget.value)}
            >
              {networkList.length === 0 && <option value="">(no Ethernet network)</option>}
              {networkList.map((item) => (
                <option value={item.id} key={item.id}>
                  {item.name}
                </option>
              ))}
            </select>
          </label>
          <label className="field">
            <span>VLAN</span>
            <select
              value={vlanId}
              onChange={(event) => setVlanId(event.currentTarget.value)}
            >
              <option value="">(untagged)</option>
              {(network?.vlans ?? []).map((vlan) => (
                <option value={vlan} key={vlan}>
                  VLAN {vlan}
                </option>
              ))}
            </select>
          </label>

          {kind === "socket" ? (
            <>
              <label className="field">
                <span>ECU</span>
                <select
                  value={ecuId}
                  onChange={(event) => setEcuId(event.currentTarget.value)}
                >
                  <option value="">(choose ECU)</option>
                  {snapshot.comm.ecus.map((ecu) => (
                    <option value={ecu.id} key={ecu.id}>
                      {ecu.name}
                    </option>
                  ))}
                </select>
              </label>
              <label className="field">
                <span>Application endpoint</span>
                <input
                  value={endpoint}
                  onInput={(event) =>
                    setEndpoint((event.currentTarget as HTMLInputElement).value)
                  }
                />
              </label>
              <label className="field">
                <span>IPv4 address</span>
                <input
                  value={ipAddress}
                  placeholder="192.168.0.10"
                  onInput={(event) =>
                    setIpAddress((event.currentTarget as HTMLInputElement).value)
                  }
                />
              </label>
              <label className="field">
                <span>Network mask</span>
                <input
                  value={networkMask}
                  placeholder="255.255.255.0"
                  onInput={(event) =>
                    setNetworkMask((event.currentTarget as HTMLInputElement).value)
                  }
                />
              </label>
              <label className="field">
                <span>Address source</span>
                <select
                  value={addressSource}
                  onChange={(event) => setAddressSource(event.currentTarget.value)}
                >
                  {ADDRESS_SOURCES.map((source) => (
                    <option value={source} key={source || "none"}>
                      {source || "(unstated)"}
                    </option>
                  ))}
                </select>
              </label>
              <label className="field">
                <span>Default gateway</span>
                <input
                  value={defaultGateway}
                  placeholder="192.168.0.1"
                  onInput={(event) =>
                    setDefaultGateway((event.currentTarget as HTMLInputElement).value)
                  }
                />
              </label>
              <label className="field">
                <span>Transport</span>
                <select
                  value={transport}
                  onChange={(event) => setTransport(event.currentTarget.value)}
                >
                  <option value="UDP">UDP</option>
                  <option value="TCP">TCP</option>
                  <option value="—">(unstated)</option>
                </select>
              </label>
              <label className="field">
                <span>Port</span>
                <input
                  type="number"
                  min="0"
                  max="65535"
                  value={port}
                  placeholder="(none)"
                  onInput={(event) =>
                    setPort((event.currentTarget as HTMLInputElement).value)
                  }
                />
              </label>
              <label className="field span-2">
                <span>Provided services</span>
                <input
                  value={provided}
                  placeholder="ServiceA, ServiceB"
                  onInput={(event) =>
                    setProvided((event.currentTarget as HTMLInputElement).value)
                  }
                />
              </label>
              <label className="field span-2">
                <span>Consumed services</span>
                <input
                  value={consumed}
                  placeholder="ServiceC"
                  onInput={(event) =>
                    setConsumed((event.currentTarget as HTMLInputElement).value)
                  }
                />
              </label>
            </>
          ) : (
            <>
              <label className="field">
                <span>Client socket</span>
                <select
                  value={client}
                  onChange={(event) => setClient(event.currentTarget.value)}
                >
                  <option value="">(choose socket)</option>
                  {sockets.map((item) => (
                    <option value={item.id} key={item.id}>
                      {item.name}
                    </option>
                  ))}
                </select>
              </label>
              <label className="field">
                <span>Server socket</span>
                <select
                  value={server}
                  onChange={(event) => setServer(event.currentTarget.value)}
                >
                  <option value="">(choose socket)</option>
                  {sockets.map((item) => (
                    <option value={item.id} key={item.id}>
                      {item.name}
                    </option>
                  ))}
                </select>
              </label>
              <div className="field span-2">
                <span>PDU routes</span>
                <div
                  style={{
                    display: "grid",
                    gap: "8px",
                    border: "1px solid var(--line)",
                    borderRadius: "6px",
                    padding: "10px",
                  }}
                >
                  {routes.map((route, index) => (
                    <div
                      key={`${route.pdu}-${index}`}
                      style={{
                        display: "grid",
                        gridTemplateColumns: "1fr 120px 1fr auto",
                        gap: "6px",
                        alignItems: "center",
                      }}
                    >
                      <select
                        value={route.pdu}
                        onChange={(event) =>
                          updateRoute(index, { pdu: Number(event.currentTarget.value) })
                        }
                      >
                        {availablePdus
                          .filter(
                            (pdu) =>
                              pdu.id === route.pdu ||
                              !routes.some(
                                (other, position) =>
                                  position !== index && other.pdu === pdu.id,
                              ),
                          )
                          .map((pdu) => (
                            <option value={pdu.id} key={pdu.id}>
                              {pdu.name}
                            </option>
                          ))}
                      </select>
                      <input
                        value={route.header}
                        placeholder="Header ID"
                        onInput={(event) =>
                          updateRoute(index, {
                            header: (event.currentTarget as HTMLInputElement).value,
                          })
                        }
                      />
                      <input
                        value={route.groups}
                        placeholder="Routing groups (comma separated)"
                        onInput={(event) =>
                          updateRoute(index, {
                            groups: (event.currentTarget as HTMLInputElement).value,
                          })
                        }
                      />
                      <button
                        type="button"
                        className="link"
                        onClick={() =>
                          setRoutes((current) =>
                            current.filter((_, position) => position !== index),
                          )
                        }
                      >
                        Remove
                      </button>
                    </div>
                  ))}
                  {routes.length === 0 && (
                    <span className="inline-note">No PDU routes yet.</span>
                  )}
                  <button type="button" className="link" onClick={addRoute}>
                    + Add PDU route
                  </button>
                </div>
              </div>
            </>
          )}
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
            {saving ? "Saving…" : id == null ? `Create ${label}` : "Save changes"}
          </button>
        </div>
      </form>
    </div>
  );
}

function splitServices(value: string): string[] {
  return value
    .split(",")
    .map((part) => part.trim())
    .filter((part) => part !== "");
}

function splitGroups(value: string): string[] {
  return splitServices(value);
}
