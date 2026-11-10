import { useRef, useState } from "preact/hooks";
import { api, download } from "../api";
import { toCsv } from "../csv";
import type {
  BaselineDiff,
  BaselineEntry,
  BaselineMatrixChange,
  BaselinePortChange,
  ElementDiff,
  ExportEcuPorts,
  ExportMissing,
  ExportPlan,
  ExportPort,
  ExportSignal,
  InterfaceDiff,
  InterfaceDiffEntry,
  Key,
  SchemaVersion,
  SwcDiff,
} from "../types";

interface Props {
  plan: ExportPlan | null;
  summary: string;
  baseline: BaselineDiff | null;
  schema: SchemaVersion;
  busy: boolean;
  onExport: () => void;
  onSetBaseline: () => void;
  onTraceability: () => void;
  onSchema: (schema: SchemaVersion) => void;
  onSelect: (key: Key) => void;
}

export function ExportPreview({
  plan,
  summary,
  baseline,
  schema,
  busy,
  onExport,
  onSetBaseline,
  onTraceability,
  onSchema,
  onSelect,
}: Props) {
  if (plan == null) return <div className="empty">请先生成接口。</div>;
  const blocked = plan.blockers.some((blocker) => blocker.severity === "Error");
  const nothing = plan.elements.length === 0;
  const disabled = busy || blocked || nothing;
  const title = blocked
    ? "请先修复阻塞问题"
    : nothing
      ? "请先生成接口"
      : undefined;
  return (
    <div className="export-preview">
      <div className="main-head inside">
        <div>
          <h3>将要写入的内容</h3>
          <span className="subtle">{summary}</span>
        </div>
        <div className="actions">
          <label
            className="scope-field"
            title="matrix ARXML 和 Interface ARXML 写出的 AUTOSAR schema"
          >
            Schema
            <select
              value={schema}
              disabled={busy}
              onChange={(event) =>
                onSchema(event.currentTarget.value as SchemaVersion)
              }
            >
              <option value="r21-11">R21-11 (00050)</option>
              <option value="r23-11">R23-11 (00052)</option>
              <option value="r4-3-1">AUTOSAR 4.3.1 (00044)</option>
            </select>
          </label>
          <button
            type="button"
            disabled={busy}
            title="信号 → PDU → 帧 → ECU → 接口 → 数据元素 → 类型"
            onClick={onTraceability}
          >
            可追溯性 CSV
          </button>
          <button
            className="primary"
            disabled={disabled}
            title={title}
            onClick={onExport}
          >
            导出接口 ARXML
          </button>
        </div>
      </div>
      {nothing ? (
        <p className="hint">
          还没有可导出的内容。请先导入矩阵并生成接口；此页面会列出该文件将包含的确切内容。
        </p>
      ) : (
        <p className="hint">
          只写入接口绑定所需的内容：接口、数据类型和数据类型映射集。应用组件在 System
          Composer 中构建
          {plan.mappings > 0
            ? `；请将其数据类型映射引用指向 <package>/DataTypeMappings/RoxyDataTypeMappings，对应 ${plan.mappings} 个应用数据类型。`
            : "；当所有类型都是实现数据类型时，无需数据类型映射。"}
        </p>
      )}
      {plan.blockers.length > 0 && (
        <div className="panel">
          <h3>阻塞问题</h3>
          {plan.blockers.map((blocker) => (
            <div className="note tone-error" key={blocker.code + blocker.message}>
              <strong>{blocker.code}</strong> {blocker.message}
              {blocker.suggested_action && (
                <span className="muted"> — {blocker.suggested_action}</span>
              )}
            </div>
          ))}
        </div>
      )}
      <PortMap ecus={plan.ecus} onSelect={onSelect} />
      <GatewayMapping routes={plan.gateway_routes ?? []} />
      <ServiceMapping services={plan.services ?? []} />
      <BaselineChanges
        baseline={baseline}
        busy={busy}
        onSetBaseline={onSetBaseline}
        onSelect={onSelect}
      />
      <InterfaceDrift onSelect={onSelect} />
      <SwcPortCheck />
      <div className="overview-row">
        <PlanGroup title="接口" items={plan.interfaces} onSelect={onSelect} />
        <PlanGroup title="数据元素" items={plan.elements} onSelect={onSelect} />
      </div>
      <PlanGroup title="数据类型" items={plan.types} onSelect={onSelect} />
      {plan.multiplexed.length > 0 && (
        <div className="panel">
          <h3>多路复用变体</h3>
          <p className="hint">
            每个选择器分支都作为普通数据元素写入。组件必须依据选择器值选择激活的分支。
          </p>
          {plan.multiplexed.map((mux) => (
            <div className="mux-preview" key={`${mux.pdu.kind}-${mux.pdu.id}`}>
              <div className="mux-preview-head">
                <button className="link" onClick={() => onSelect(mux.pdu)}>
                  {mux.name}
                </button>
                <span className="muted">
                  选择器：
                  {mux.selector ? (
                    <button
                      className="link"
                      onClick={() => onSelect(mux.selector!.key)}
                    >
                      {mux.selector.name}
                      {!mux.selector.exported ? "（未导出）" : ""}
                    </button>
                  ) : (
                    "—"
                  )}
                </span>
              </div>
              <div className="table-wrap compact">
                <table>
                  <thead>
                    <tr>
                      <th>分支</th>
                      <th>信号</th>
                    </tr>
                  </thead>
                  <tbody>
                    {mux.dynamic.map((variant) => (
                      <tr key={variant.code}>
                        <td>
                          m{variant.code}
                          {variant.initial ? " · 初始" : ""}
                        </td>
                        <td>
                          <VariantSignals
                            signals={variant.signals}
                            onSelect={onSelect}
                          />
                        </td>
                      </tr>
                    ))}
                    {mux.static_signals.length > 0 && (
                      <tr>
                        <td>静态</td>
                        <td>
                          <VariantSignals
                            signals={mux.static_signals}
                            onSelect={onSelect}
                          />
                        </td>
                      </tr>
                    )}
                  </tbody>
                </table>
              </div>
            </div>
          ))}
        </div>
      )}
      {plan.excluded.length > 0 && (
        <div className="panel">
          <h3>已排除</h3>
          <div className="table-wrap compact">
            <table>
              <thead>
                <tr>
                  <th>对象</th>
                  <th>排除原因</th>
                  <th>建议操作</th>
                </tr>
              </thead>
              <tbody>
                {plan.excluded.map(([key, name, reason, action]) => (
                  <tr key={`${key.kind}-${key.id}`}>
                    <td>
                      <button className="link" onClick={() => onSelect(key)}>
                        {name}
                      </button>
                    </td>
                    <td className="muted">{reason}</td>
                    <td className="muted">{action}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </div>
      )}
    </div>
  );
}

function BaselineChanges({
  baseline,
  busy,
  onSetBaseline,
  onSelect,
}: {
  baseline: BaselineDiff | null;
  busy: boolean;
  onSetBaseline: () => void;
  onSelect: (key: Key) => void;
}) {
  const differences =
    baseline?.entries.filter((entry) => entry.status !== "Unchanged") ?? [];
  const portChanges = baseline?.ports ?? [];
  const matrixChanges = baseline?.matrix_changes ?? [];
  const hasChanges =
    differences.length > 0 ||
    portChanges.length > 0 ||
    matrixChanges.length > 0;
  const downloadBaseline = () => {
    if (!baseline) return;
    const rows: string[][] = [["Kind", "Name", "Status", "Change"]];
    for (const entry of differences) {
      rows.push([entry.kind, entry.name, entry.status, entry.changes.join("; ")]);
    }
    for (const port of portChanges) {
      rows.push(["ECU port", port.ecu, "Changed", port.changes.join("; ")]);
    }
    for (const change of matrixChanges) {
      rows.push([
        change.kind,
        change.name,
        change.status,
        change.changes.join("; "),
      ]);
    }
    download(
      "baseline-changes.csv",
      `\uFEFF${toCsv(rows)}`,
      "text/csv;charset=utf-8",
    );
  };
  return (
    <div className="panel">
      <div className="panel-head">
        <h3>相对基线的变更</h3>
        <div className="actions">
          <button type="button" disabled={!baseline} onClick={downloadBaseline}>
            下载 CSV
          </button>
          <button type="button" disabled={busy} onClick={onSetBaseline}>
            设为基线
          </button>
        </div>
      </div>
      <p className="hint">
        导出接口 ARXML 时会自动记录基线，也可使用上方按钮手动设置。对比当前接口、服务操作、数据元素、类型引用和 ECU 端口与那次交付的差异。
      </p>
      {!baseline ? (
        <p className="hint">尚无基线。请在下次修改前设置基线。</p>
      ) : !hasChanges ? (
        <div className="drift-summary tone-success">
          {`与基线一致（${baseline.stamp}）：${baseline.unchanged} 个接口，${baseline.current_services} 个服务。`}
        </div>
      ) : (
        <>
          <div className="drift-summary tone-warning">
            {baseline.changed} 个接口已更改 · {baseline.added} 个新增 ·{" "}
            {baseline.removed} 个移除 · {baseline.services_changed} 个服务已更改 ·{" "}
            {baseline.services_added} 个服务新增 ·{" "}
            {baseline.services_removed} 个服务移除 ·{" "}
            {baseline.ports_changed} 个 ECU 端口已更改 ·{" "}
            {baseline.matrix_changed} 个矩阵变更 ·{" "}
            {baseline.unchanged} 个未更改（基线 {baseline.stamp}）
          </div>
          {differences.length > 0 && (
            <div className="table-wrap compact">
              <table>
                <thead>
                  <tr>
                    <th>对象</th>
                    <th>种类</th>
                    <th>状态</th>
                    <th>变更</th>
                  </tr>
                </thead>
                <tbody>
                  {differences.map((entry) => (
                    <BaselineRow
                      entry={entry}
                      onSelect={onSelect}
                      key={`${entry.kind}-${entry.name}`}
                    />
                  ))}
                </tbody>
              </table>
            </div>
          )}
          {portChanges.length > 0 && (
            <div className="table-wrap compact">
              <table>
                <thead>
                  <tr>
                    <th>ECU 端口</th>
                    <th>变更</th>
                  </tr>
                </thead>
                <tbody>
                  {portChanges.map((port) => (
                    <BaselinePortRow port={port} key={port.ecu} />
                  ))}
                </tbody>
              </table>
            </div>
          )}
          {matrixChanges.length > 0 && (
            <div className="table-wrap compact">
              <table>
                <thead>
                  <tr>
                    <th>矩阵对象</th>
                    <th>状态</th>
                    <th>变更</th>
                  </tr>
                </thead>
                <tbody>
                  {matrixChanges.map((change) => (
                    <BaselineMatrixRow
                      change={change}
                      key={`${change.kind}-${change.name}`}
                    />
                  ))}
                </tbody>
              </table>
            </div>
          )}
        </>
      )}
    </div>
  );
}

function BaselineRow({
  entry,
  onSelect,
}: {
  entry: BaselineEntry;
  onSelect: (key: Key) => void;
}) {
  return (
    <tr>
      <td>
        {entry.key ? (
          <button className="link" onClick={() => onSelect(entry.key!)}>
            {entry.name}
          </button>
        ) : (
          entry.name
        )}
      </td>
      <td className="muted">{entry.kind}</td>
      <td className={baselineTone(entry.status)}>
        {baselineLabel(entry.status)}
      </td>
      <td>
        {entry.changes.length === 0 ? (
          <span className="muted">
            {entry.status === "Added"
              ? `新增 ${entry.kind.toLowerCase()}`
              : entry.status === "Removed"
                ? `自基线以来移除 ${entry.kind.toLowerCase()}`
                : "—"}
          </span>
        ) : (
          <div className="diff-list">
            {entry.changes.map((change) => (
              <div key={change}>{change}</div>
            ))}
          </div>
        )}
      </td>
    </tr>
  );
}

function BaselineMatrixRow({ change }: { change: BaselineMatrixChange }) {
  return (
    <tr>
      <td>
        {change.kind} {change.name}
      </td>
      <td className={baselineTone(change.status)}>
        {baselineLabel(change.status)}
      </td>
      <td>
        {change.changes.length === 0 ? (
          <span className="muted">
            {change.status === "Added" ? "自基线以来新增" : "自基线以来移除"}
          </span>
        ) : (
          <div className="diff-list">
            {change.changes.map((item) => (
              <div key={item}>{item}</div>
            ))}
          </div>
        )}
      </td>
    </tr>
  );
}

function BaselinePortRow({ port }: { port: BaselinePortChange }) {
  return (
    <tr>
      <td>{port.ecu}</td>
      <td>
        <div className="diff-list">
          {port.changes.map((change) => (
            <div key={change}>{change}</div>
          ))}
        </div>
      </td>
    </tr>
  );
}

function baselineLabel(status: BaselineEntry["status"]): string {
  switch (status) {
    case "Added":
      return "新增";
    case "Changed":
      return "已更改";
    case "Removed":
      return "已移除";
    case "Unchanged":
      return "未更改";
    default:
      return status;
  }
}

function baselineTone(status: BaselineEntry["status"]): string {
  switch (status) {
    case "Added":
      return "tone-success";
    case "Changed":
    case "Removed":
      return "tone-warning";
    default:
      return "tone-muted";
  }
}

function InterfaceDrift({ onSelect }: { onSelect: (key: Key) => void }) {
  const input = useRef<HTMLInputElement>(null);
  const [diff, setDiff] = useState<InterfaceDiff | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const compare = async (file: File | undefined) => {
    if (!file) return;
    setBusy(true);
    setError(null);
    try {
      setDiff(await api.compareInterfaces(file.name, await file.text()));
    } catch (reason) {
      setDiff(null);
      setError(reason instanceof Error ? reason.message : String(reason));
    } finally {
      setBusy(false);
      if (input.current) input.current.value = "";
    }
  };

  const differences =
    diff?.entries.filter((entry) => entry.status !== "Match") ?? [];
  return (
    <div className="panel">
      <div className="panel-head">
        <h3>接口差异检查</h3>
        <button
          type="button"
          disabled={busy}
          onClick={() => input.current?.click()}
        >
          {busy ? "比较中…" : "比较 ARXML…"}
        </button>
        <input
          ref={input}
          type="file"
          accept=".arxml,.xml"
          hidden
          onChange={(event) => void compare(event.currentTarget.files?.[0])}
        />
      </div>
      <p className="hint">
        将 System Composer 中当前使用的接口 ARXML 与此处生成的模型进行比较。Roxy 会报告重命名的发送方-接收方/客户端-服务器接口、新增或移除的元素/操作，以及类型或参数签名变更；不会合并该文件。
      </p>
      {error && <div className="form-error">{error}</div>}
      {diff && (
        <>
          <div
            className={`drift-summary ${
              differences.length === 0 ? "tone-success" : "tone-warning"
            }`}
          >
            {differences.length === 0
              ? `与 ${diff.file_name} 一致：${diff.matching} 个接口，模型中共 ${diff.model_interfaces} 个。`
              : `${diff.matching} 个一致 · ${diff.changed} 个已更改 · ${diff.missing} 个文件中缺失 · ${diff.extra} 个仅存在于文件（${diff.file_name}）`}
          </div>
          {differences.length > 0 && (
            <div className="table-wrap compact">
              <table>
                <thead>
                  <tr>
                    <th>接口</th>
                    <th>种类</th>
                    <th>状态</th>
                    <th>模型元素</th>
                    <th>文件元素</th>
                    <th>差异</th>
                  </tr>
                </thead>
                <tbody>
                  {differences.map((entry) => (
                    <tr key={entry.name}>
                      <td>
                        {entry.key ? (
                          <button
                            className="link"
                            onClick={() => onSelect(entry.key!)}
                          >
                            {entry.name}
                          </button>
                        ) : (
                          <>
                            {entry.name}{" "}
                            <span className="muted">（未生成）</span>
                          </>
                        )}
                      </td>
                      <td className="muted">
                        {entry.kind === "ClientServer"
                          ? "客户端-服务器"
                          : "发送方-接收方"}
                      </td>
                      <td className="tone-warning">
                        {diffStatusLabel(entry.status)}
                      </td>
                      <td>{entry.model_elements}</td>
                      <td>{entry.file_elements}</td>
                      <td>
                        <DiffDetails entry={entry} />
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          )}
        </>
      )}
    </div>
  );
}

function SwcPortCheck() {
  const input = useRef<HTMLInputElement>(null);
  const [diff, setDiff] = useState<SwcDiff | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const compare = async (file: File | undefined) => {
    if (!file) return;
    setBusy(true);
    setError(null);
    try {
      setDiff(await api.compareSwc(file.name, await file.text()));
    } catch (reason) {
      setDiff(null);
      setError(reason instanceof Error ? reason.message : String(reason));
    } finally {
      setBusy(false);
      if (input.current) input.current.value = "";
    }
  };

  const downloadCsv = () => {
    if (!diff) return;
    const rows: string[][] = [["Ecu", "Direction", "Interface", "Status", "Detail"]];
    for (const entry of diff.entries) {
      rows.push([
        entry.ecu,
        entry.direction,
        entry.interface,
        entry.status,
        entry.detail ?? "",
      ]);
    }
    download(`swc-port-check-${diff.file_name}.csv`, toCsv(rows));
  };

  const differences =
    diff?.entries.filter((entry) => entry.status !== "Match") ?? [];
  return (
    <div className="panel">
      <div className="panel-head">
        <h3>SWC 端口检查</h3>
        <div className="actions">
          <button type="button" disabled={!diff || differences.length === 0} onClick={downloadCsv}>
            下载 CSV
          </button>
          <button
            type="button"
            disabled={busy}
            onClick={() => input.current?.click()}
          >
            {busy ? "比较中…" : "比较 SWC ARXML…"}
          </button>
        </div>
        <input
          ref={input}
          type="file"
          accept=".arxml,.xml"
          hidden
          onChange={(event) => void compare(event.currentTarget.files?.[0])}
        />
      </div>
      <p className="hint">
        上传 System Composer 导出的 SWC ARXML（含组件与端口，可与接口定义同一文件），
        按当前导出 ECU 范围比较组件、端口方向、接口引用及元素/操作是否一致。
        接口定义不在文件中时按名称匹配，不比较元素。只检查，不合并。
      </p>
      {error && <div className="form-error">{error}</div>}
      {diff && (
        <>
          <div
            className={`drift-summary ${
              differences.length === 0 ? "tone-success" : "tone-warning"
            }`}
          >
            {differences.length === 0
              ? `与 ${diff.file_name} 一致：${diff.matching} 个端口，导出范围共 ${diff.model_ports} 个。`
              : `${diff.matching} 个一致 · ${diff.changed} 个已更改 · ${diff.missing} 个文件中缺失 · ${diff.extra} 个仅存在于文件（${diff.file_name}）`}
            {diff.unresolved > 0
              ? ` · ${diff.unresolved} 个端口的接口不在文件中也未生成，未比较`
              : ""}
          </div>
          {differences.length > 0 && (
            <div className="table-wrap compact">
              <table>
                <thead>
                  <tr>
                    <th>ECU / 组件</th>
                    <th>方向</th>
                    <th>接口</th>
                    <th>状态</th>
                    <th>差异</th>
                  </tr>
                </thead>
                <tbody>
                  {differences.map((entry) => (
                    <tr key={`${entry.ecu}-${entry.direction}-${entry.interface}`}>
                      <td>{entry.ecu}</td>
                      <td className="muted">{entry.direction}</td>
                      <td>{entry.interface}</td>
                      <td className="tone-warning">
                        {diffStatusLabel(entry.status)}
                      </td>
                      <td>{entry.detail ?? ""}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          )}
        </>
      )}
    </div>
  );
}

function DiffDetails({ entry }: { entry: InterfaceDiffEntry }) {
  const changed = entry.elements
    .filter((element) => element.status !== "Match")
    .slice(0, 4);
  return (
    <div className="diff-list">
      {changed.map((element) => (
        <div key={element.name}>
          <strong>{element.name}</strong> {describeElement(element)}
        </div>
      ))}
      {entry.elements.filter((element) => element.status !== "Match").length >
        changed.length && (
        <span className="muted">
          +
          {entry.elements.filter((element) => element.status !== "Match")
            .length - changed.length}{" "}
          项
        </span>
      )}
    </div>
  );
}

function describeElement(element: ElementDiff): string {
  switch (element.status) {
    case "TypeChanged":
      return `类型 ${element.model_type ?? "—"} → ${element.file_type ?? "—"}`;
    case "MissingInFile":
      return "文件中缺失";
    case "OnlyInFile":
      return "仅存在于文件";
    default:
      return "一致";
  }
}

function diffStatusLabel(status: InterfaceDiffEntry["status"]): string {
  switch (status) {
    case "Changed":
      return "已更改";
    case "MissingInFile":
      return "文件中缺失";
    case "OnlyInFile":
      return "仅存在于文件";
    default:
      return "一致";
  }
}

function PortMap({
  ecus,
  onSelect,
}: {
  ecus: ExportEcuPorts[];
  onSelect: (key: Key) => void;
}) {
  if (ecus.length === 0) return null;
  const downloadCsv = () => {
    const rows: string[][] = [
      ["Ecu", "Direction", "Interface", "Package", "Name", "Exported", "Note"],
    ];
    for (const ecu of ecus) {
      for (const port of ecu.sent) {
        rows.push([
          ecu.name,
          "Tx",
          port.name,
          port.package,
          port.elements.join("; "),
          port.exported ? "yes" : "no",
          "",
        ]);
      }
      for (const port of ecu.received) {
        rows.push([
          ecu.name,
          "Rx",
          port.name,
          port.package,
          port.elements.join("; "),
          port.exported ? "yes" : "no",
          "",
        ]);
      }
      for (const port of ecu.provided_services) {
        rows.push([
          ecu.name,
          "Server",
          port.name,
          "",
          "",
          "yes",
          `service ${port.service_id}/${port.instance_id}`,
        ]);
      }
      for (const port of ecu.required_services) {
        rows.push([
          ecu.name,
          "Client",
          port.name,
          "",
          "",
          "yes",
          `service ${port.service_id}/${port.instance_id}${
            port.event_groups.length > 0
              ? ` · groups ${port.event_groups.join(", ")}`
              : ""
          }`,
        ]);
      }
      for (const item of ecu.missing) {
        rows.push([ecu.name, "Missing", "", "", item.name, "no", item.reason]);
      }
    }
    download("port-map.csv", `\uFEFF${toCsv(rows)}`, "text/csv;charset=utf-8");
  };
  return (
    <div className="panel">
      <div className="panel-head">
        <h3>ECU 端口映射</h3>
        <button type="button" onClick={downloadCsv}>
          下载 CSV
        </button>
      </div>
      <p className="hint">
        每个所选 ECU 在 System Composer 中作为组件端口需要的接口。接口在此导出；组件、其端口和行为在 System Composer 中构建。缺失条目表示该信号已到达 ECU，但没有可绑定的已生成数据元素。
      </p>
      <div className="table-wrap compact port-map">
        <table>
          <thead>
            <tr>
              <th>ECU</th>
              <th>发送（Tx）</th>
              <th>接收（Rx）</th>
              <th>服务器（提供）</th>
              <th>客户端（需要）</th>
              <th>缺失接口</th>
            </tr>
          </thead>
          <tbody>
            {ecus.map((ecu) => (
              <tr key={`${ecu.key.kind}-${ecu.key.id}`}>
                <td>
                  <button className="link" onClick={() => onSelect(ecu.key)}>
                    {ecu.name}
                  </button>
                </td>
                <td>
                  <PortList ports={ecu.sent} onSelect={onSelect} />
                </td>
                <td>
                  <PortList ports={ecu.received} onSelect={onSelect} />
                </td>
                <td>
                  <ServicePortList ports={ecu.provided_services} />
                </td>
                <td>
                  <ServicePortList ports={ecu.required_services} />
                </td>
                <td>
                  <MissingList items={ecu.missing} onSelect={onSelect} />
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </div>
  );
}

function GatewayMapping({
  routes,
}: {
  routes: ExportPlan["gateway_routes"];
}) {
  if (routes.length === 0) return null;
  const cycle = (value: number | null) => (value == null ? "—" : `${value} ms`);
  return (
    <div className="panel">
      <h3>网关映射</h3>
      <p className="hint">
        跨网络的 PDU 路由和可选信号级映射保留在矩阵和 Gateways CSV 中；接口 ARXML 不包含这些路由。
      </p>
      <div className="table-wrap compact">
        <table>
          <thead>
            <tr>
              <th>网关</th>
              <th>源</th>
              <th>源周期</th>
              <th>目标</th>
              <th>目标周期</th>
              <th>信号映射</th>
            </tr>
          </thead>
          <tbody>
            {routes.map((route, index) => (
              <tr key={`${route.gateway}-${route.source_pdu}-${route.target_pdu}-${index}`}>
                <td>{route.gateway}</td>
                <td className="muted">
                  {route.source_network} · {route.source_pdu}
                </td>
                <td>{cycle(route.source_cycle_ms)}</td>
                <td className="muted">
                  {route.target_network} · {route.target_pdu}
                </td>
                <td>{cycle(route.target_cycle_ms)}</td>
                <td>{route.signal_mappings}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </div>
  );
}

function ServiceMapping({
  services,
}: {
  services: ExportPlan["services"];
}) {
  if (services.length === 0) return null;
  return (
    <div className="panel">
      <h3>SOME/IP 服务</h3>
      <p className="hint">
        方法部署会成为客户端-服务器接口操作；事件组保留在矩阵中，服务发现时序不会导出。
      </p>
      <div className="table-wrap compact">
        <table>
          <thead>
            <tr>
              <th>服务</th>
              <th>服务 / 实例</th>
              <th>版本</th>
              <th>提供方</th>
              <th>事件组 / 事件</th>
              <th>字段 / 消费方</th>
              <th>方法 / 参数</th>
              <th>客户端-服务器</th>
            </tr>
          </thead>
          <tbody>
            {services.map((service) => (
              <tr key={`${service.service_id}-${service.instance_id}`}>
                <td>{service.name}</td>
                <td className="muted">
                  {`0x${service.service_id.toString(16).toUpperCase()}`} /{" "}
                  {service.instance_id}
                </td>
                <td>
                  {service.major_version}.{service.minor_version}
                </td>
                <td>{service.provider ?? "—"}</td>
                <td>
                  {service.event_groups} / {service.events}
                </td>
                <td>
                  {service.fields} / {service.consumers}
                </td>
                <td>
                  {service.methods} / {service.arguments}
                </td>
                <td>{service.exported ? "是" : "仅事件"}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </div>
  );
}

function ServicePortList({
  ports,
}: {
  ports: ExportPlan["ecus"][number]["provided_services"];
}) {
  if (ports.length === 0) return <span className="muted">—</span>;
  return (
    <div className="port-list">
      {ports.map((port) => (
        <span
          className="port-chip"
          key={`${port.name}-${port.event_groups.join(",")}`}
          title={`服务 ${port.service_id}/${port.instance_id}${
            port.event_groups.length > 0
              ? ` · 事件组 ${port.event_groups.join(", ")}`
              : ""
          }`}
        >
          {port.name}
        </span>
      ))}
    </div>
  );
}

function PortList({
  ports,
  onSelect,
}: {
  ports: ExportPort[];
  onSelect: (key: Key) => void;
}) {
  if (ports.length === 0) return <span className="muted">—</span>;
  return (
    <div className="port-list">
      {ports.map((port) => (
        <button
          key={`${port.key.kind}-${port.key.id}`}
          className="link port-chip"
          title={`${port.package} · ${port.elements.join(", ")}${
            port.exported ? "" : " · 未导出"
          }`}
          onClick={() => onSelect(port.key)}
        >
          {port.name}
          <span className="muted"> · {port.elements.length}</span>
          {!port.exported && <span className="muted">（未包含）</span>}
        </button>
      ))}
    </div>
  );
}

function MissingList({
  items,
  onSelect,
}: {
  items: ExportMissing[];
  onSelect: (key: Key) => void;
}) {
  if (items.length === 0) return <span className="muted">—</span>;
  const shown = items.slice(0, 3);
  return (
    <div className="port-list">
      {shown.map((item) => (
        <button
          key={`${item.key.kind}-${item.key.id}`}
          className="link port-missing"
          title={item.reason}
          onClick={() => onSelect(item.key)}
        >
          {item.name}
        </button>
      ))}
      {items.length > shown.length && (
        <span
          className="muted"
          title={items
            .slice(shown.length)
            .map((item) => item.name)
            .join(", ")}
        >
          +{items.length - shown.length}
        </span>
      )}
    </div>
  );
}

function PlanGroup({
  title,
  items,
  onSelect,
}: {
  title: string;
  items: ExportPlan["interfaces"];
  onSelect: (key: Key) => void;
}) {
  return (
    <section className="panel">
      <h3>{title}</h3>
      {items.length === 0 ? (
        <p className="hint">无。</p>
      ) : (
        <div className="plan-list">
          {items.map((item) => (
            <button key={`${item.key.kind}-${item.key.id}`} className="plan-item" onClick={() => onSelect(item.key)}>
              <span>{item.name}</span>
              <span className="muted">{item.detail}</span>
            </button>
          ))}
        </div>
      )}
    </section>
  );
}

function VariantSignals({
  signals,
  onSelect,
}: {
  signals: ExportSignal[];
  onSelect: (key: Key) => void;
}) {
  if (signals.length === 0) return <span className="muted">—</span>;
  return (
    <div className="mux-signals">
      {signals.map((signal) => (
        <button
          key={`${signal.key.kind}-${signal.key.id}`}
          className="link"
          title={signal.exported ? undefined : "所选 ECU 未导出该信号"}
          onClick={() => onSelect(signal.key)}
        >
          {signal.name}
          {!signal.exported ? "（未导出）" : ""}
        </button>
      ))}
    </div>
  );
}
