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
      setError("此连接束已路由所有 PDU。");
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
      setError("名称为必填项。");
      return;
    }
    if (networkId === "") {
      setError("请先添加 Ethernet 网络。");
      return;
    }
    if (kind === "socket") {
      if (ecuId === "") {
        setError("请选择拥有此 SocketAddress 的 ECU。");
        return;
      }
      const parsedPort = numberOrNull(port);
      if (parsedPort != null && (!Number.isInteger(parsedPort) || parsedPort < 0 || parsedPort > 65535)) {
        setError("端口必须是 0 到 65535 之间的整数。");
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
      setError("请同时选择客户端和服务器 SocketAddress。");
      return;
    }
    if (client === server) {
      setError("客户端和服务器必须是不同的套接字。");
      return;
    }
    if (routes.length === 0) {
      setError("请至少添加一条 PDU 路由。");
      return;
    }
    const parsedRoutes = [];
    for (const route of routes) {
      const header = route.header.trim() === "" ? null : Number(route.header);
      if (header != null && (!Number.isInteger(header) || header < 0)) {
        setError("报头 ID 必须是非负整数。");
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
    const label = name.trim() || (kind === "socket" ? "套接字地址" : "SoAd 连接束");
    if (!window.confirm(`确定删除 ${label}？`)) return;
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

  const label = kind === "socket" ? "套接字地址" : "SoAd 连接束";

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
            {id == null ? "新建" : "编辑"} {label}
          </h2>
          <button type="button" className="link" onClick={onClose}>
            关闭
          </button>
        </div>

        <div className="form-grid">
          <label className="field span-2">
            <span>名称</span>
            <input
              autoFocus
              value={name}
              onInput={(event) => setName((event.currentTarget as HTMLInputElement).value)}
            />
          </label>
          <label className="field">
            <span>网络</span>
            <select
              value={networkId}
              onChange={(event) => changeNetwork(event.currentTarget.value)}
            >
              {networkList.length === 0 && <option value="">（无 Ethernet 网络）</option>}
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
              <option value="">（不打标签）</option>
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
                  <option value="">（选择 ECU）</option>
                  {snapshot.comm.ecus.map((ecu) => (
                    <option value={ecu.id} key={ecu.id}>
                      {ecu.name}
                    </option>
                  ))}
                </select>
              </label>
              <label className="field">
                <span>应用端点</span>
                <input
                  value={endpoint}
                  onInput={(event) =>
                    setEndpoint((event.currentTarget as HTMLInputElement).value)
                  }
                />
              </label>
              <label className="field">
                <span>IPv4 地址</span>
                <input
                  value={ipAddress}
                  placeholder="192.168.0.10"
                  onInput={(event) =>
                    setIpAddress((event.currentTarget as HTMLInputElement).value)
                  }
                />
              </label>
              <label className="field">
                <span>子网掩码</span>
                <input
                  value={networkMask}
                  placeholder="255.255.255.0"
                  onInput={(event) =>
                    setNetworkMask((event.currentTarget as HTMLInputElement).value)
                  }
                />
              </label>
              <label className="field">
                <span>地址来源</span>
                <select
                  value={addressSource}
                  onChange={(event) => setAddressSource(event.currentTarget.value)}
                >
                  {ADDRESS_SOURCES.map((source) => (
                    <option value={source} key={source || "none"}>
                      {source || "（未声明）"}
                    </option>
                  ))}
                </select>
              </label>
              <label className="field">
                <span>默认网关</span>
                <input
                  value={defaultGateway}
                  placeholder="192.168.0.1"
                  onInput={(event) =>
                    setDefaultGateway((event.currentTarget as HTMLInputElement).value)
                  }
                />
              </label>
              <label className="field">
                <span>传输</span>
                <select
                  value={transport}
                  onChange={(event) => setTransport(event.currentTarget.value)}
                >
                  <option value="UDP">UDP</option>
                  <option value="TCP">TCP</option>
                  <option value="—">（未声明）</option>
                </select>
              </label>
              <label className="field">
                <span>端口</span>
                <input
                  type="number"
                  min="0"
                  max="65535"
                  value={port}
                  placeholder="（无）"
                  onInput={(event) =>
                    setPort((event.currentTarget as HTMLInputElement).value)
                  }
                />
              </label>
              <label className="field span-2">
                <span>提供的服务</span>
                <input
                  value={provided}
                  placeholder="ServiceA, ServiceB"
                  onInput={(event) =>
                    setProvided((event.currentTarget as HTMLInputElement).value)
                  }
                />
              </label>
              <label className="field span-2">
                <span>消费的服务</span>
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
                <span>客户端套接字</span>
                <select
                  value={client}
                  onChange={(event) => setClient(event.currentTarget.value)}
                >
                  <option value="">（选择套接字）</option>
                  {sockets.map((item) => (
                    <option value={item.id} key={item.id}>
                      {item.name}
                    </option>
                  ))}
                </select>
              </label>
              <label className="field">
                <span>服务器套接字</span>
                <select
                  value={server}
                  onChange={(event) => setServer(event.currentTarget.value)}
                >
                  <option value="">（选择套接字）</option>
                  {sockets.map((item) => (
                    <option value={item.id} key={item.id}>
                      {item.name}
                    </option>
                  ))}
                </select>
              </label>
              <div className="field span-2">
                <span>PDU 路由</span>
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
                        placeholder="报头 ID"
                        onInput={(event) =>
                          updateRoute(index, {
                            header: (event.currentTarget as HTMLInputElement).value,
                          })
                        }
                      />
                      <input
                        value={route.groups}
                        placeholder="路由组（逗号分隔）"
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
                        移除
                      </button>
                    </div>
                  ))}
                  {routes.length === 0 && (
                    <span className="inline-note">尚无 PDU 路由。</span>
                  )}
                  <button type="button" className="link" onClick={addRoute}>
                    + 添加 PDU 路由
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
              删除
            </button>
          )}
          <button type="button" onClick={onClose}>
            取消
          </button>
          <button type="submit" className="primary" disabled={saving}>
            {saving ? "保存中…" : id == null ? `新建${label}` : "保存修改"}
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
