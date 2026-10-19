import { useEffect, useState } from "preact/hooks";
import type {
  Grouping,
  Naming,
  RuleOptionsResponse,
  Rules,
  Snapshot,
  TypeMapping,
} from "../types";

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
        <h2>Mapping Rules</h2>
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
            onInput={(event) =>
              change("interface_prefix", (event.currentTarget as HTMLInputElement).value)
            }
            onBlur={() => onSave(rules)}
          />
        </label>
        <label className="field">
          <span>Package path</span>
          <input
            value={rules.package}
            onInput={(event) =>
              change("package", (event.currentTarget as HTMLInputElement).value)
            }
            onBlur={() => onSave(rules)}
          />
        </label>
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
      </div>

      <div className="rules-signals">
        <h3>Signal selection</h3>
        <p className="hint">Choose the PDUs that Generate Interfaces should include.</p>
        <div className="pdu-list">
          {snapshot.comm.pdus.map((pdu) => {
            const included = !rules.excluded_pdus.includes(pdu.id);
            return (
              <label className="check" key={pdu.id}>
                <input
                  type="checkbox"
                  disabled={busy}
                  checked={included}
                  onChange={(event) => {
                    const checked = (event.currentTarget as HTMLInputElement).checked;
                    const others = rules.excluded_pdus.filter((id) => id !== pdu.id);
                    commit({
                      ...rules,
                      excluded_pdus: checked ? others : [...others, pdu.id],
                    });
                  }}
                />
                {pdu.name}
              </label>
            );
          })}
        </div>
      </div>

      <div className="rules-options">
        {options?.sections.map((section, sectionIndex) => (
          <section className="rule-section" key={section.title}>
            <h3>{section.title}</h3>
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
