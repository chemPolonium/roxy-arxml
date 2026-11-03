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
      setError("A service needs a name.");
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
        setError(`${label} must be a non-negative integer.`);
        return;
      }
    }
    if (ids.service_id > 0xffff || ids.instance_id > 0xffff) {
      setError("Service and instance IDs must fit in 16 bits.");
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
    if (!window.confirm("Delete this SOME/IP service instance?")) return;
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
      <option value="">(no signal)</option>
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
          <h2>{id == null ? "New" : "Edit"} SOME/IP service</h2>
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
              value={network}
              onChange={(event) => setNetwork(event.currentTarget.value)}
            >
              <option value="">(no network)</option>
              {networks.map((item) => (
                <option value={item.id} key={item.id}>
                  {item.name}
                </option>
              ))}
            </select>
          </label>
          <label className="field">
            <span>Provider ECU</span>
            <select
              value={provider}
              onChange={(event) => setProvider(event.currentTarget.value)}
            >
              <option value="">(no provider)</option>
              {snapshot.comm.ecus.map((ecu) => (
                <option value={ecu.id} key={ecu.id}>
                  {ecu.name}
                </option>
              ))}
            </select>
          </label>
          <label className="field">
            <span>Service ID</span>
            <input
              value={serviceId}
              onInput={(event) => setServiceId((event.currentTarget as HTMLInputElement).value)}
            />
          </label>
          <label className="field">
            <span>Instance ID</span>
            <input
              value={instanceId}
              onInput={(event) => setInstanceId((event.currentTarget as HTMLInputElement).value)}
            />
          </label>
          <label className="field">
            <span>Major version</span>
            <input
              value={major}
              onInput={(event) => setMajor((event.currentTarget as HTMLInputElement).value)}
            />
          </label>
          <label className="field">
            <span>Minor version</span>
            <input
              value={minor}
              onInput={(event) => setMinor((event.currentTarget as HTMLInputElement).value)}
            />
          </label>
        </div>

        <div className="form-grid">
          <div className="field span-2">
            <div className="panel-head">
              <span>Event groups</span>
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
                + Add event group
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
                    placeholder="Group ID"
                    onInput={(event) =>
                      updateGroup(index, {
                        id: (event.currentTarget as HTMLInputElement).value,
                      })
                    }
                  />
                  <input
                    value={group.name}
                    placeholder="Event group name"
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
                    Remove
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
                      placeholder="Event ID"
                      onInput={(event) =>
                        updateEvent(index, eventIndex, {
                          id: (event.currentTarget as HTMLInputElement).value,
                        })
                      }
                    />
                    <input
                      value={item.name}
                      placeholder="Event name"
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
                      Remove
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
                  + Add event
                </button>
              </div>
            ))}
          </div>
        </div>

        <div className="form-grid">
          <div className="field span-2">
            <div className="panel-head">
              <span>Methods</span>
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
                + Add method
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
                    placeholder="Method ID"
                    onInput={(event) =>
                      updateMethod(index, {
                        id: (event.currentTarget as HTMLInputElement).value,
                      })
                    }
                  />
                  <input
                    value={method.name}
                    placeholder="Method name"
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
                    Remove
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
                      placeholder="Argument name"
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
                      Remove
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
                  + Add argument
                </button>
              </div>
            ))}
            <p className="hint">
              Methods become Client-Server operations. Event groups remain in the
              matrix and are not operations.
            </p>
          </div>
        </div>

        <div className="form-grid">
          <div className="field span-2">
            <div className="panel-head">
              <span>Fields</span>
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
                + Add field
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
                  placeholder="Field ID"
                  onInput={(event) =>
                    updateField(index, {
                      id: (event.currentTarget as HTMLInputElement).value,
                    })
                  }
                />
                <input
                  value={field.name}
                  placeholder="Field name"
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
                  placeholder="Getter"
                  onInput={(event) =>
                    updateField(index, {
                      getter: (event.currentTarget as HTMLInputElement).value,
                    })
                  }
                />
                <input
                  value={field.setter}
                  placeholder="Setter"
                  onInput={(event) =>
                    updateField(index, {
                      setter: (event.currentTarget as HTMLInputElement).value,
                    })
                  }
                />
                <input
                  value={field.notifier}
                  placeholder="Notifier"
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
                  Remove
                </button>
              </div>
            ))}
            <p className="hint">
              A getter becomes an OUT operation and a setter an IN operation in the
              Client-Server interface; the notifier stays in the event deployment.
            </p>
          </div>
        </div>

        <div className="form-grid">
          <div className="field span-2">
            <div className="panel-head">
              <span>Consumers</span>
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
                + Add consumer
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
                  <option value="">(choose ECU)</option>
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
                  <option value="">(no socket)</option>
                  {(snapshot.comm.socket_addresses ?? []).map((socket) => (
                    <option value={socket.id} key={socket.id}>
                      {socket.name}
                    </option>
                  ))}
                </select>
                <input
                  value={consumer.eventGroups}
                  placeholder="Event group IDs, e.g. 1, 2"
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
                  Remove
                </button>
              </div>
            ))}
          </div>
        </div>

        <div className="form-grid">
          <div className="field span-2">
            <span>Service discovery</span>
            <div
              style={{
                display: "grid",
                gridTemplateColumns: "repeat(4, minmax(0, 1fr))",
                gap: "8px",
              }}
            >
              {[
                ["Multicast address", "multicast", "239.0.0.1"],
                ["Multicast port", "port", "30490"],
                ["TTL (s)", "ttl", "3"],
                ["Cyclic offer (ms)", "cyclic", "1000"],
                ["Initial delay min (ms)", "initialMin", "10"],
                ["Initial delay max (ms)", "initialMax", "100"],
                ["Repetition base (ms)", "repetitionBase", "200"],
                ["Repetition max", "repetitionMax", "3"],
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
              SD timing and multicast are written with the service instance; the
              socket still carries the unicast endpoint and port.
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
              Delete
            </button>
          )}
          <button type="button" onClick={onClose}>
            Cancel
          </button>
          <button type="submit" className="primary" disabled={saving}>
            {saving ? "Saving…" : id == null ? "Create service" : "Save changes"}
          </button>
        </div>
      </form>
    </div>
  );
}
