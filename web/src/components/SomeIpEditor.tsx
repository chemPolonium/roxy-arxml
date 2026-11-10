import { useState } from "preact/hooks";
import { api } from "../api";
import type {
  Snapshot,
  SomeIpArgumentDirection,
  SomeIpServiceEdit,
} from "../types";

interface Props {
  id: number | null;
  snapshot: Snapshot;
  onClose: () => void;
  onSaved: (snapshot: Snapshot) => void;
}

interface EventDraft {
  id: string;
  name: string;
  signal: string;
}

interface GroupDraft {
  id: string;
  name: string;
  events: EventDraft[];
}

interface ArgumentDraft {
  name: string;
  signal: string;
  direction: SomeIpArgumentDirection;
}

interface MethodDraft {
  id: string;
  name: string;
  arguments: ArgumentDraft[];
}

interface FieldDraft {
  id: string;
  name: string;
  signal: string;
  getter: string;
  setter: string;
  notifier: string;
}

interface ConsumerDraft {
  ecu: string;
  socket: string;
  eventGroups: string;
}

const DIRECTIONS: SomeIpArgumentDirection[] = ["In", "Out", "InOut"];

function optionalNumber(value: string): number {
  return value.trim() === "" ? 0 : Number(value);
}

function optionalText(value: string): string | null {
  return value.trim() === "" ? null : value.trim();
}

export function SomeIpEditor({ id, snapshot, onClose, onSaved }: Props) {
  const service = snapshot.comm.someip_services?.find((item) => item.id === id);
  const networks = snapshot.comm.networks.filter(
    (network) => network.medium.toLowerCase() === "ethernet",
  );
  const [name, setName] = useState(service?.name ?? "");
  const [network, setNetwork] = useState(String(service?.network ?? networks[0]?.id ?? ""));
  const [provider, setProvider] = useState(String(service?.provider ?? ""));
  const [serviceId, setServiceId] = useState(String(service?.service_id ?? 0x1001));
  const [instanceId, setInstanceId] = useState(String(service?.instance_id ?? 1));
  const [major, setMajor] = useState(String(service?.major_version ?? 1));
  const [minor, setMinor] = useState(String(service?.minor_version ?? 0));
  const [groups, setGroups] = useState<GroupDraft[]>(
    service?.event_groups.map((group) => ({
      id: String(group.id),
      name: group.name,
      events: group.events.map((event) => ({
        id: String(event.id),
        name: event.name,
        signal: event.signal == null ? "" : String(event.signal),
      })),
    })) ?? [],
  );
  const [methods, setMethods] = useState<MethodDraft[]>(
    service?.methods.map((method) => ({
      id: String(method.id),
      name: method.name,
      arguments: method.arguments.map((argument) => ({
        name: argument.name,
        signal: argument.signal == null ? "" : String(argument.signal),
        direction: argument.direction,
      })),
    })) ?? [],
  );
  const [fields, setFields] = useState<FieldDraft[]>(
    service?.fields.map((field) => ({
      id: String(field.id),
      name: field.name,
      signal: field.signal == null ? "" : String(field.signal),
      getter: field.getter_id == null ? "" : String(field.getter_id),
      setter: field.setter_id == null ? "" : String(field.setter_id),
      notifier: field.notifier_id == null ? "" : String(field.notifier_id),
    })) ?? [],
  );
  const [consumers, setConsumers] = useState<ConsumerDraft[]>(
    service?.consumers.map((consumer) => ({
      ecu: String(consumer.ecu),
      socket: consumer.socket == null ? "" : String(consumer.socket),
      eventGroups: consumer.event_groups.join(", "),
    })) ?? [],
  );
  const [sd, setSd] = useState({
    multicast: service?.sd.multicast_address ?? "",
    port: service?.sd.multicast_port == null ? "" : String(service.sd.multicast_port),
    ttl: service?.sd.ttl == null ? "" : String(service.sd.ttl),
    initialMin:
      service?.sd.initial_delay_min == null ? "" : String(service.sd.initial_delay_min),
    initialMax:
      service?.sd.initial_delay_max == null ? "" : String(service.sd.initial_delay_max),
    repetitionBase:
      service?.sd.repetition_base == null ? "" : String(service.sd.repetition_base),
    repetitionMax:
      service?.sd.repetition_max == null ? "" : String(service.sd.repetition_max),
    cyclic:
      service?.sd.cyclic_offer_delay == null ? "" : String(service.sd.cyclic_offer_delay),
  });
  const [error, setError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);

  const updateGroup = (index: number, patch: Partial<GroupDraft>) =>
    setGroups((current) =>
      current.map((group, position) =>
        position === index ? { ...group, ...patch } : group,
      ),
    );
  const updateEvent = (group: number, index: number, patch: Partial<EventDraft>) =>
    setGroups((current) =>
      current.map((item, position) =>
        position === group
          ? {
              ...item,
              events: item.events.map((event, eventIndex) =>
                eventIndex === index ? { ...event, ...patch } : event,
              ),
            }
          : item,
      ),
    );
  const updateMethod = (index: number, patch: Partial<MethodDraft>) =>
    setMethods((current) =>
      current.map((method, position) =>
        position === index ? { ...method, ...patch } : method,
      ),
    );
  const updateArgument = (
    method: number,
    index: number,
    patch: Partial<ArgumentDraft>,
  ) =>
    setMethods((current) =>
      current.map((item, position) =>
        position === method
          ? {
              ...item,
              arguments: item.arguments.map((argument, argumentIndex) =>
                argumentIndex === index ? { ...argument, ...patch } : argument,
              ),
            }
          : item,
      ),
    );

  const updateField = (index: number, patch: Partial<FieldDraft>) =>
    setFields((current) =>
      current.map((field, position) =>
        position === index ? { ...field, ...patch } : field,
      ),
    );
  const updateConsumer = (index: number, patch: Partial<ConsumerDraft>) =>
    setConsumers((current) =>
      current.map((consumer, position) =>
        position === index ? { ...consumer, ...patch } : consumer,
      ),
    );

  const submit = async (event: Event) => {
    event.preventDefault();
    setError(null);
    if (name.trim() === "") {
      setError("服务需要一个名称。");
      return;
    }
    const ids = {
      service_id: Number(serviceId),
      instance_id: Number(instanceId),
      major_version: Number(major),
      minor_version: Number(minor),
    };
    for (const [label, value] of Object.entries(ids)) {
      if (!Number.isInteger(value) || value < 0) {
        setError(`${label} 必须是非负整数。`);
        return;
      }
    }
    if (ids.service_id > 0xffff || ids.instance_id > 0xffff) {
      setError("服务 ID 和实例 ID 必须能放入 16 位。");
      return;
    }
    const edit: SomeIpServiceEdit = {
      id,
      name: name.trim(),
      network: network === "" ? null : Number(network),
      provider: provider === "" ? null : Number(provider),
      ...ids,
      event_groups: groups.map((group) => ({
        id: Number(group.id) || 0,
        name: group.name.trim(),
        events: group.events.map((item) => ({
          id: Number(item.id) || 0,
          name: item.name.trim(),
          signal: item.signal === "" ? null : Number(item.signal),
        })),
      })),
      methods: methods.map((method) => ({
        id: Number(method.id) || 0,
        name: method.name.trim(),
        arguments: method.arguments.map((argument) => ({
          name: argument.name.trim(),
          signal: argument.signal === "" ? null : Number(argument.signal),
          direction: argument.direction,
        })),
      })),
      fields: fields.map((field) => ({
        id: Number(field.id) || 0,
        name: field.name.trim(),
        signal: field.signal === "" ? null : Number(field.signal),
        getter_id: field.getter === "" ? null : Number(field.getter),
        setter_id: field.setter === "" ? null : Number(field.setter),
        notifier_id: field.notifier === "" ? null : Number(field.notifier),
      })),
      consumers: consumers
        .filter((consumer) => consumer.ecu !== "")
        .map((consumer) => ({
          ecu: Number(consumer.ecu),
          socket: consumer.socket === "" ? null : Number(consumer.socket),
          event_groups: consumer.eventGroups
            .split(",")
            .map((value) => optionalNumber(value))
            .filter((value) => value > 0),
        })),
      sd: {
        multicast_address: optionalText(sd.multicast),
        multicast_port: sd.port === "" ? null : Number(sd.port),
        ttl: sd.ttl === "" ? null : Number(sd.ttl),
        initial_delay_min: sd.initialMin === "" ? null : Number(sd.initialMin),
        initial_delay_max: sd.initialMax === "" ? null : Number(sd.initialMax),
        repetition_base: sd.repetitionBase === "" ? null : Number(sd.repetitionBase),
        repetition_max: sd.repetitionMax === "" ? null : Number(sd.repetitionMax),
        cyclic_offer_delay: sd.cyclic === "" ? null : Number(sd.cyclic),
      },
    };
    setSaving(true);
    try {
      const response = await api.saveService(edit);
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
    if (!window.confirm("删除此 SOME/IP 服务实例？")) return;
    setSaving(true);
    try {
      const next = await api.deleteService(id);
      onSaved(next);
      onClose();
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : String(reason));
    } finally {
      setSaving(false);
    }
  };

  const signalOptions = (value: string, onChange: (value: string) => void) => (
    <select value={value} onChange={(event) => onChange(event.currentTarget.value)}>
      <option value="">（无信号）</option>
      {snapshot.comm.signals.map((signal) => (
        <option value={signal.id} key={signal.id}>
          {signal.name}
        </option>
      ))}
    </select>
  );

  return (
    <div
      className="modal-backdrop"
      onMouseDown={(event) => {
        if (event.target === event.currentTarget) onClose();
      }}
    >
      <form
        className="modal someip-modal"
        style={{ maxHeight: "calc(100vh - 24px)", overflowY: "auto" }}
        onSubmit={(event) => void submit(event)}
      >
        <div className="modal-head">
          <h2>{id == null ? "新建" : "编辑"} SOME/IP 服务</h2>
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
              value={network}
              onChange={(event) => setNetwork(event.currentTarget.value)}
            >
              <option value="">（无网络）</option>
              {networks.map((item) => (
                <option value={item.id} key={item.id}>
                  {item.name}
                </option>
              ))}
            </select>
          </label>
          <label className="field">
            <span>提供方 ECU</span>
            <select
              value={provider}
              onChange={(event) => setProvider(event.currentTarget.value)}
            >
              <option value="">（无提供方）</option>
              {snapshot.comm.ecus.map((ecu) => (
                <option value={ecu.id} key={ecu.id}>
                  {ecu.name}
                </option>
              ))}
            </select>
          </label>
          <label className="field">
            <span>服务 ID</span>
            <input
              value={serviceId}
              onInput={(event) => setServiceId((event.currentTarget as HTMLInputElement).value)}
            />
          </label>
          <label className="field">
            <span>实例 ID</span>
            <input
              value={instanceId}
              onInput={(event) => setInstanceId((event.currentTarget as HTMLInputElement).value)}
            />
          </label>
          <label className="field">
            <span>主版本</span>
            <input
              value={major}
              onInput={(event) => setMajor((event.currentTarget as HTMLInputElement).value)}
            />
          </label>
          <label className="field">
            <span>次版本</span>
            <input
              value={minor}
              onInput={(event) => setMinor((event.currentTarget as HTMLInputElement).value)}
            />
          </label>
        </div>

        <div className="form-grid">
          <div className="field span-2">
            <div className="panel-head">
              <span>事件组</span>
              <button
                type="button"
                className="link"
                onClick={() =>
                  setGroups((current) => [
                    ...current,
                    { id: String(current.length + 1), name: "", events: [] },
                  ])
                }
              >
                + 添加事件组
              </button>
            </div>
            {groups.map((group, index) => (
              <div
                key={index}
                style={{
                  border: "1px solid var(--line)",
                  borderRadius: "6px",
                  padding: "10px",
                  marginBottom: "8px",
                  display: "grid",
                  gap: "6px",
                }}
              >
                <div style={{ display: "grid", gridTemplateColumns: "90px 1fr auto", gap: "6px" }}>
                  <input
                    value={group.id}
                    placeholder="组 ID"
                    onInput={(event) =>
                      updateGroup(index, {
                        id: (event.currentTarget as HTMLInputElement).value,
                      })
                    }
                  />
                  <input
                    value={group.name}
                    placeholder="事件组名称"
                    onInput={(event) =>
                      updateGroup(index, {
                        name: (event.currentTarget as HTMLInputElement).value,
                      })
                    }
                  />
                  <button
                    type="button"
                    className="link"
                    onClick={() =>
                      setGroups((current) =>
                        current.filter((_, position) => position !== index),
                      )
                    }
                  >
                    移除
                  </button>
                </div>
                {group.events.map((item, eventIndex) => (
                  <div
                    key={eventIndex}
                    style={{
                      display: "grid",
                      gridTemplateColumns: "80px 1fr 1fr auto",
                      gap: "6px",
                    }}
                  >
                    <input
                      value={item.id}
                      placeholder="事件 ID"
                      onInput={(event) =>
                        updateEvent(index, eventIndex, {
                          id: (event.currentTarget as HTMLInputElement).value,
                        })
                      }
                    />
                    <input
                      value={item.name}
                      placeholder="事件名称"
                      onInput={(event) =>
                        updateEvent(index, eventIndex, {
                          name: (event.currentTarget as HTMLInputElement).value,
                        })
                      }
                    />
                    {signalOptions(item.signal, (value) =>
                      updateEvent(index, eventIndex, { signal: value }),
                    )}
                    <button
                      type="button"
                      className="link"
                      onClick={() =>
                        updateGroup(index, {
                          events: group.events.filter(
                            (_, position) => position !== eventIndex,
                          ),
                        })
                      }
                    >
                      移除
                    </button>
                  </div>
                ))}
                <button
                  type="button"
                  className="link"
                  onClick={() =>
                    updateGroup(index, {
                      events: [...group.events, { id: "1", name: "", signal: "" }],
                    })
                  }
                >
                  + 添加事件
                </button>
              </div>
            ))}
          </div>
        </div>

        <div className="form-grid">
          <div className="field span-2">
            <div className="panel-head">
              <span>方法</span>
              <button
                type="button"
                className="link"
                onClick={() =>
                  setMethods((current) => [
                    ...current,
                    { id: String(current.length + 1), name: "", arguments: [] },
                  ])
                }
              >
                + 添加方法
              </button>
            </div>
            {methods.map((method, index) => (
              <div
                key={index}
                style={{
                  border: "1px solid var(--line)",
                  borderRadius: "6px",
                  padding: "10px",
                  marginBottom: "8px",
                  display: "grid",
                  gap: "6px",
                }}
              >
                <div style={{ display: "grid", gridTemplateColumns: "90px 1fr auto", gap: "6px" }}>
                  <input
                    value={method.id}
                    placeholder="方法 ID"
                    onInput={(event) =>
                      updateMethod(index, {
                        id: (event.currentTarget as HTMLInputElement).value,
                      })
                    }
                  />
                  <input
                    value={method.name}
                    placeholder="方法名称"
                    onInput={(event) =>
                      updateMethod(index, {
                        name: (event.currentTarget as HTMLInputElement).value,
                      })
                    }
                  />
                  <button
                    type="button"
                    className="link"
                    onClick={() =>
                      setMethods((current) =>
                        current.filter((_, position) => position !== index),
                      )
                    }
                  >
                    移除
                  </button>
                </div>
                {method.arguments.map((argument, argumentIndex) => (
                  <div
                    key={argumentIndex}
                    style={{
                      display: "grid",
                      gridTemplateColumns: "1fr 1fr 90px auto",
                      gap: "6px",
                    }}
                  >
                    <input
                      value={argument.name}
                      placeholder="参数名称"
                      onInput={(event) =>
                        updateArgument(index, argumentIndex, {
                          name: (event.currentTarget as HTMLInputElement).value,
                        })
                      }
                    />
                    {signalOptions(argument.signal, (value) =>
                      updateArgument(index, argumentIndex, { signal: value }),
                    )}
                    <select
                      value={argument.direction}
                      onChange={(event) =>
                        updateArgument(index, argumentIndex, {
                          direction: event.currentTarget.value as SomeIpArgumentDirection,
                        })
                      }
                    >
                      {DIRECTIONS.map((direction) => (
                        <option value={direction} key={direction}>
                          {direction}
                        </option>
                      ))}
                    </select>
                    <button
                      type="button"
                      className="link"
                      onClick={() =>
                        updateMethod(index, {
                          arguments: method.arguments.filter(
                            (_, position) => position !== argumentIndex,
                          ),
                        })
                      }
                    >
                      移除
                    </button>
                  </div>
                ))}
                <button
                  type="button"
                  className="link"
                  onClick={() =>
                    updateMethod(index, {
                      arguments: [
                        ...method.arguments,
                        { name: "", signal: "", direction: "In" },
                      ],
                    })
                  }
                >
                  + 添加参数
                </button>
              </div>
            ))}
            <p className="hint">
              方法会生成客户端-服务器操作。事件组保留在矩阵中，不生成操作。
            </p>
          </div>
        </div>

        <div className="form-grid">
          <div className="field span-2">
            <div className="panel-head">
              <span>字段</span>
              <button
                type="button"
                className="link"
                onClick={() =>
                  setFields((current) => [
                    ...current,
                    { id: String(current.length + 1), name: "", signal: "", getter: "", setter: "", notifier: "" },
                  ])
                }
              >
                + 添加字段
              </button>
            </div>
            {fields.map((field, index) => (
              <div
                key={index}
                style={{
                  display: "grid",
                  gridTemplateColumns: "70px 1fr 1.2fr 70px 70px 80px auto",
                  gap: "6px",
                  marginBottom: "6px",
                }}
              >
                <input
                  value={field.id}
                  placeholder="字段 ID"
                  onInput={(event) =>
                    updateField(index, {
                      id: (event.currentTarget as HTMLInputElement).value,
                    })
                  }
                />
                <input
                  value={field.name}
                  placeholder="字段名称"
                  onInput={(event) =>
                    updateField(index, {
                      name: (event.currentTarget as HTMLInputElement).value,
                    })
                  }
                />
                {signalOptions(field.signal, (value) =>
                  updateField(index, { signal: value }),
                )}
                <input
                  value={field.getter}
                  placeholder="读取（Getter）"
                  onInput={(event) =>
                    updateField(index, {
                      getter: (event.currentTarget as HTMLInputElement).value,
                    })
                  }
                />
                <input
                  value={field.setter}
                  placeholder="设置（Setter）"
                  onInput={(event) =>
                    updateField(index, {
                      setter: (event.currentTarget as HTMLInputElement).value,
                    })
                  }
                />
                <input
                  value={field.notifier}
                  placeholder="通知（Notifier）"
                  onInput={(event) =>
                    updateField(index, {
                      notifier: (event.currentTarget as HTMLInputElement).value,
                    })
                  }
                />
                <button
                  type="button"
                  className="link"
                  onClick={() =>
                    setFields((current) =>
                      current.filter((_, position) => position !== index),
                    )
                  }
                >
                  移除
                </button>
              </div>
            ))}
            <p className="hint">
              Getter 在客户端-服务器接口中生成 OUT 操作，Setter 生成 IN
              操作；Notifier 保留在事件部署中。
            </p>
          </div>
        </div>

        <div className="form-grid">
          <div className="field span-2">
            <div className="panel-head">
              <span>消费方</span>
              <button
                type="button"
                className="link"
                onClick={() =>
                  setConsumers((current) => [
                    ...current,
                    { ecu: "", socket: "", eventGroups: "" },
                  ])
                }
              >
                + 添加消费方
              </button>
            </div>
            {consumers.map((consumer, index) => (
              <div
                key={index}
                style={{
                  display: "grid",
                  gridTemplateColumns: "1fr 1fr 1fr auto",
                  gap: "6px",
                  marginBottom: "6px",
                }}
              >
                <select
                  value={consumer.ecu}
                  onChange={(event) =>
                    updateConsumer(index, { ecu: event.currentTarget.value })
                  }
                >
                  <option value="">（选择 ECU）</option>
                  {snapshot.comm.ecus.map((ecu) => (
                    <option value={ecu.id} key={ecu.id}>
                      {ecu.name}
                    </option>
                  ))}
                </select>
                <select
                  value={consumer.socket}
                  onChange={(event) =>
                    updateConsumer(index, { socket: event.currentTarget.value })
                  }
                >
                  <option value="">（无套接字）</option>
                  {(snapshot.comm.socket_addresses ?? []).map((socket) => (
                    <option value={socket.id} key={socket.id}>
                      {socket.name}
                    </option>
                  ))}
                </select>
                <input
                  value={consumer.eventGroups}
                  placeholder="事件组 ID，例如 1, 2"
                  onInput={(event) =>
                    updateConsumer(index, {
                      eventGroups: (event.currentTarget as HTMLInputElement).value,
                    })
                  }
                />
                <button
                  type="button"
                  className="link"
                  onClick={() =>
                    setConsumers((current) =>
                      current.filter((_, position) => position !== index),
                    )
                  }
                >
                  移除
                </button>
              </div>
            ))}
          </div>
        </div>

        <div className="form-grid">
          <div className="field span-2">
            <span>服务发现</span>
            <div
              style={{
                display: "grid",
                gridTemplateColumns: "repeat(4, minmax(0, 1fr))",
                gap: "8px",
              }}
            >
              {[
                ["多播地址", "multicast", "239.0.0.1"],
                ["多播端口", "port", "30490"],
                ["TTL（秒）", "ttl", "3"],
                ["周期提供间隔（ms）", "cyclic", "1000"],
                ["初始时延下限（ms）", "initialMin", "10"],
                ["初始时延上限（ms）", "initialMax", "100"],
                ["重复间隔基数（ms）", "repetitionBase", "200"],
                ["最大重复次数", "repetitionMax", "3"],
              ].map(([label, key, placeholder]) => (
                <label className="field" key={key}>
                  <span>{label}</span>
                  <input
                    value={sd[key as keyof typeof sd]}
                    placeholder={placeholder}
                    onInput={(event) =>
                      setSd((current) => ({
                        ...current,
                        [key]: (event.currentTarget as HTMLInputElement).value,
                      }))
                    }
                  />
                </label>
              ))}
            </div>
            <p className="hint">
              服务发现时序与多播只保留在项目和 CSV 中；单播端点和端口仍由套接字承载。R23-11
              SystemTemplate 没有可移植的服务实例元素，因此导出矩阵 ARXML 不会写入该部署。
            </p>
          </div>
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
            {saving ? "保存中…" : id == null ? "创建服务" : "保存修改"}
          </button>
        </div>
      </form>
    </div>
  );
}
