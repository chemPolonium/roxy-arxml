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
        <h3>General</h3>
        <p className="hint">
          The numbers below come from the same generator as Generate Interfaces, on the
          matrix currently loaded.
        </p>
        {options?.example && <div className="example">{options.example}</div>}

        <label className="field">
          <span>Interface prefix</span>
          <input
            value={rules.interface_prefix}
            placeholder="(none)"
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
          <span>Package path</span>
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
          Prefix and package save when the field loses focus or you press Enter.
        </p>
      </div>

      <div className="rules-signals">
        <h3>Signal selection</h3>
        <p className="hint">Choose the PDUs that Generate Interfaces should include.</p>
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
          placeholder="Select PDUs…"
          empty="No PDUs in the matrix."
          summary={(selected, options) =>
            selected.length === 0
              ? "No PDUs selected"
              : selected.length === options.length
                ? `All ${options.length} PDUs`
                : `${selected.length} of ${options.length} PDUs`
          }
        />
        <h3 className="rules-subtitle">Signal handling</h3>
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
          Skip duplicate signal definitions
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
          Preserve exact signal width in numerictype
        </label>
        <p className="hint">
          Uses custom SW-BASE-TYPE sizes such as 3 or 12 bit instead of the next
          standard 8/16/32/64-bit platform type. Intended for Simulink numerictype
          workflows; verify the target importer accepts non-standard base types.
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
          Share data types with the same encoding
        </label>
        <p className="hint">
          Off by default: each data element owns its ApplicationDataType, so
          editing one type cannot change another. On: elements with the same base
          type, width, scaling, unit and text table share one type, named after
          the first signal that uses it.
        </p>
      </div>

      <div className="rules-options">
        {options?.sections.map((section, sectionIndex) => (
          <section className="rule-section" key={section.title}>
            <h3>{section.title}</h3>
            {section.title === "Data type mapping" && (
              <p className="hint rule-hint">
                Every data element gets its own ApplicationDataType, named after
                its signal, and a DATA-TYPE-MAP. These choices only decide
                whether a guessed storage type waits for review.
              </p>
            )}
            {section.options.map((option, index) => (
              <button
                key={option.name}
                disabled={busy}
                className={`rule-option ${option.current ? "current" : ""}`}
                onClick={() => chooseOption(sectionIndex, index)}
              >
                <span className="rule-name">{option.name}</span>
                <span className="rule-result">{option.result}</span>
                {option.current && <span className="current-tag">current</span>}
              </button>
            ))}
          </section>
        ))}
        {options == null && <p className="empty">Load a matrix to price the rule choices.</p>}
      </div>
    </div>
  );
}
