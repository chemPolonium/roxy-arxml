import { useEffect, useState } from "preact/hooks";
import type {
  Grouping,
  Naming,
  RuleOptionsResponse,
  Rules,
  Snapshot,
  TypeMapping,
} from "../types";
import { Checklist } from "./Checklist";

const GROUPINGS: Grouping[] = [
  "PerFrame",
  "PerSendingEcu",
  "PerNetwork",
  "PerSignalGroup",
  "SingleInterface",
];
const NAMINGS: Naming[] = ["KeepSignalName", "UpperCamel", "PrefixEcu"];
const TYPES: TypeMapping[] = ["Conservative", "WithApplicationTypes"];

function ruleText(text: string): string {
  return text
    .replace(/^Signal: (.*)  →  Data Element: (.*)  →  Interface: (.*)$/, "信号：$1 → 数据元素：$2 → 接口：$3")
    .replace(/^Signal: (.*)  →  its PDU is not in the matrix, so nothing can be shown yet\.$/, "信号：$1 → 其 PDU 不在矩阵中，暂时无法显示。")
    .replace(/(\d+) interfaces · (\d+) data elements/, "$1 个接口 · $2 个数据元素")
    .replace(/(\d+) data types · (\d+) flagged for review/, "$1 个数据类型 · $2 个需复核")
    .replace(/(\d+) name conflict\(s\)/, "$1 个名称冲突")
    .replace(" · this matrix cannot satisfy it", " · 当前矩阵无法满足")
    .replace("no data elements", "无数据元素")
    .replace("blocked by an invalid rule input", "规则输入无效，已阻断");
}

const RULE_TITLE: Record<string, string> = {
  "Interface grouping": "接口分组",
  "Data element naming": "数据元素命名",
  "Data type mapping": "数据类型映射",
};

const RULE_NAME: Record<string, string> = {
  "One interface per frame": "每帧一个接口",
  "One interface per sending ECU": "每个发送 ECU 一个接口",
  "One interface per network": "每个网络一个接口",
  "One interface per signal group": "每个信号组一个接口",
  "One common interface": "所有信号共用一个接口",
  "Keep the signal name": "沿用信号名称",
  "Upper camel case": "大驼峰命名",
  "Prefix with sending ECU": "添加发送 ECU 前缀",
  "Guess the type from the bit length and flag it for review": "按位宽推断类型并标记为需复核",
  "Guess the type from the bit length and accept it": "按位宽推断类型并直接采用",
};

interface Props {
  snapshot: Snapshot;
  options: RuleOptionsResponse | null;
  busy: boolean;
  onSave: (rules: Rules) => void;
}

export function RulesPage({ snapshot, options, busy, onSave }: Props) {
  const [rules, setRules] = useState<Rules>(snapshot.rules);

  useEffect(() => {
    setRules(snapshot.rules);
  }, [snapshot.rules]);

  const change = <K extends keyof Rules>(key: K, value: Rules[K]) =>
    setRules((current) => ({ ...current, [key]: value }));

  const commit = (next: Rules) => {
    setRules(next);
    onSave(next);
  };

  const chooseOption = (section: number, index: number) => {
    const next = { ...rules };
    if (section === 0) next.grouping = GROUPINGS[index];
    if (section === 1) next.naming = NAMINGS[index];
    if (section === 2) next.type_mapping = TYPES[index];
    commit(next);
  };

  return (
    <div className="rules-page">
      <div className="rules-form">
        <h3>常规</h3>
        <p className="hint">
          下面的数字来自与“生成接口”相同的生成器，基于当前载入的矩阵计算。
        </p>
        {options?.example && <div className="example">{ruleText(options.example)}</div>}

        <label className="field">
          <span>接口前缀</span>
          <input
            value={rules.interface_prefix}
            placeholder="（无）"
            disabled={busy}
            onInput={(event) =>
              change("interface_prefix", (event.currentTarget as HTMLInputElement).value)
            }
            onBlur={(event) =>
              onSave({
                ...rules,
                interface_prefix: (event.currentTarget as HTMLInputElement).value,
              })
            }
            onKeyDown={(event) => {
              if (event.key === "Enter") {
                (event.currentTarget as HTMLInputElement).blur();
              }
            }}
          />
        </label>
        <label className="field">
          <span>包路径</span>
          <input
            value={rules.package}
            disabled={busy}
            onInput={(event) =>
              change("package", (event.currentTarget as HTMLInputElement).value)
            }
            onBlur={(event) =>
              onSave({ ...rules, package: (event.currentTarget as HTMLInputElement).value })
            }
            onKeyDown={(event) => {
              if (event.key === "Enter") {
                (event.currentTarget as HTMLInputElement).blur();
              }
            }}
          />
        </label>
        <p className="hint">
          前缀和包路径在失去焦点或按 Enter 时保存。
        </p>
      </div>

      <div className="rules-signals">
        <h3>信号选择</h3>
        <p className="hint">选择“生成接口”要包含的 PDU。</p>
        <Checklist
          options={snapshot.comm.pdus.map((pdu) => ({ id: pdu.id, label: pdu.name }))}
          selected={snapshot.comm.pdus
            .filter((pdu) => !rules.excluded_pdus.includes(pdu.id))
            .map((pdu) => pdu.id)}
          onChange={(ids) => {
            const excluded = snapshot.comm.pdus
              .filter((pdu) => !ids.includes(pdu.id))
              .map((pdu) => pdu.id);
            commit({ ...rules, excluded_pdus: excluded });
          }}
          disabled={busy}
          placeholder="选择 PDU…"
          empty="矩阵中没有 PDU。"
          summary={(selected, options) =>
            selected.length === 0
              ? "未选择 PDU"
              : selected.length === options.length
                ? `全部 ${options.length} 个 PDU`
                : `${selected.length} of ${options.length} PDUs`
          }
        />
        <h3 className="rules-subtitle">信号处理</h3>
        <label className="check">
          <input
            type="checkbox"
            disabled={busy}
            checked={rules.skip_duplicate_signals}
            onChange={(event) =>
              commit({
                ...rules,
                skip_duplicate_signals: (event.currentTarget as HTMLInputElement).checked,
              })
            }
          />
          跳过重复的信号定义
        </label>
        <label className="check">
          <input
            type="checkbox"
            disabled={busy}
            checked={rules.preserve_signal_width}
            onChange={(event) =>
              commit({
                ...rules,
                preserve_signal_width: (event.currentTarget as HTMLInputElement).checked,
              })
            }
          />
          在 numerictype 中保留精确信号位宽
        </label>
        <p className="hint">
          使用 3 位、12 位等自定义 SW-BASE-TYPE 位宽，而不是向上取到 8/16/32/64 位平台类型。适用于 Simulink numerictype 流程；请确认目标导入器支持非标准基础类型。
        </p>
        <label className="check">
          <input
            type="checkbox"
            disabled={busy}
            checked={rules.data_type_sharing === "PerEncoding"}
            onChange={(event) =>
              commit({
                ...rules,
                data_type_sharing: (event.currentTarget as HTMLInputElement).checked
                  ? "PerEncoding"
                  : "PerElement",
              })
            }
          />
          共享编码相同的数据类型
        </label>
        <p className="hint">
          默认关闭：每个数据元素拥有自己的应用数据类型，修改一个类型不会影响另一个。开启后，基础类型、位宽、缩放、单位和文本表都相同的元素共用一个类型，名称取第一个使用它的信号。
        </p>
      </div>

      <div className="rules-options">
        {options?.sections.map((section, sectionIndex) => (
          <section className="rule-section" key={section.title}>
            <h3>{RULE_TITLE[section.title] ?? section.title}</h3>
            {RULE_TITLE[section.title] === "数据类型映射" && (
              <p className="hint rule-hint">
                每个数据元素都会得到以信号命名的应用数据类型和 DATA-TYPE-MAP。这里的选项只决定推断出的存储类型是否需要复核。
              </p>
            )}
            {section.options.map((option, index) => (
              <button
                key={option.name}
                disabled={busy}
                className={`rule-option ${option.current ? "current" : ""}`}
                onClick={() => chooseOption(sectionIndex, index)}
              >
                <span className="rule-name">{RULE_NAME[option.name] ?? option.name}</span>
                <span className="rule-result">{ruleText(option.result)}</span>
                {option.current && <span className="current-tag">当前</span>}
              </button>
            ))}
          </section>
        ))}
        {options == null && <p className="empty">载入矩阵后可估算这些规则选项。</p>}
      </div>
    </div>
  );
}
