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
  onApply: (rules: Rules) => void;
}

export function RulesPage({ snapshot, options, busy, onApply }: Props) {
  const [rules, setRules] = useState<Rules>(snapshot.rules);

  useEffect(() => {
    setRules(snapshot.rules);
  }, [snapshot.rules]);

  const change = <K extends keyof Rules>(key: K, value: Rules[K]) =>
    setRules((current) => ({ ...current, [key]: value }));

  const chooseOption = (section: number, index: number) => {
    if (section === 0) change("grouping", GROUPINGS[index]);
    if (section === 1) change("naming", NAMINGS[index]);
    if (section === 2) change("type_mapping", TYPES[index]);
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
          />
        </label>
        <label className="field">
          <span>Package path</span>
          <input
            value={rules.package}
            onInput={(event) =>
              change("package", (event.currentTarget as HTMLInputElement).value)
            }
          />
        </label>
        <label className="check">
          <input
            type="checkbox"
            checked={rules.skip_duplicate_signals}
            onChange={(event) =>
              change(
                "skip_duplicate_signals",
                (event.currentTarget as HTMLInputElement).checked,
              )
            }
          />
          Skip duplicate signal definitions
        </label>
        <label className="check">
          <input
            type="checkbox"
            checked={rules.preserve_signal_width}
            onChange={(event) =>
              change(
                "preserve_signal_width",
                (event.currentTarget as HTMLInputElement).checked,
              )
            }
          />
          Preserve exact signal width in numerictype
        </label>
        <p className="hint">
          Uses custom SW-BASE-TYPE sizes such as 3 or 12 bit instead of the next
          standard 8/16/32/64-bit platform type. Intended for Simulink numerictype
          workflows; verify the target importer accepts non-standard base types.
        </p>

        <h3>Signal selection</h3>
        <div className="pdu-list">
          {snapshot.comm.pdus.map((pdu) => {
            const included = !rules.excluded_pdus.includes(pdu.id);
            return (
              <label className="check" key={pdu.id}>
                <input
                  type="checkbox"
                  checked={included}
                  onChange={(event) => {
                    const checked = (event.currentTarget as HTMLInputElement).checked;
                    const others = rules.excluded_pdus.filter((id) => id !== pdu.id);
                    change("excluded_pdus", checked ? others : [...others, pdu.id]);
                  }}
                />
                {pdu.name}
              </label>
            );
          })}
        </div>

        <button className="primary" disabled={busy} onClick={() => onApply(rules)}>
          Apply and Regenerate
        </button>
      </div>

      <div className="rules-options">
        {options?.sections.map((section, sectionIndex) => (
          <section className="rule-section" key={section.title}>
            <h3>{section.title}</h3>
            {section.options.map((option, index) => (
              <button
                key={option.name}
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
