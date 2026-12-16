import { useState } from "react";
import type { QuestionPrompt } from "../../api/types";

export interface QuestionCardProps {
  prompt: QuestionPrompt;
  busy?: boolean;
  onAnswer: (text: string) => Promise<boolean>;
}

export function QuestionCard({ prompt, busy = false, onAnswer }: QuestionCardProps) {
  const [selected, setSelected] = useState<Record<number, string[]>>({});
  const [custom, setCustom] = useState<Record<number, string>>({});
  const [answered, setAnswered] = useState(false);

  const toggle = (qi: number, label: string, multi: boolean) => {
    setSelected((prev) => {
      const cur = prev[qi] ?? [];
      if (!multi) return { ...prev, [qi]: [label] };
      const next = cur.includes(label) ? cur.filter((x) => x !== label) : [...cur, label];
      return { ...prev, [qi]: next };
    });
    if (!multi) setCustom((prev) => ({ ...prev, [qi]: "" }));
  };

  const setCustomText = (qi: number, val: string, multi: boolean) => {
    setCustom((prev) => ({ ...prev, [qi]: val }));
    if (!multi && val.trim()) setSelected((prev) => ({ ...prev, [qi]: [] }));
  };

  const hasAnswer = prompt.questions.some((_, i) => (selected[i]?.length ?? 0) > 0 || Boolean(custom[i]?.trim()));

  const submit = async () => {
    if (answered || busy || !hasAnswer) return;
    const lines = prompt.questions
      .map((q, i) => {
        const picks = [...(selected[i] ?? [])];
        const extra = custom[i]?.trim();
        if (extra) picks.push(extra);
        if (picks.length === 0) return null;
        return `- **${q.header || q.question}**: ${picks.join(", ")}`;
      })
      .filter((line): line is string => line !== null);
    if (lines.length === 0) return;
    setAnswered(true);
    if (!(await onAnswer(lines.join("\n")))) setAnswered(false);
  };

  return (
    <div
      className="question-card"
      style={{
        marginTop: 10,
        padding: 12,
        borderRadius: 10,
        border: "1px solid var(--border, #334155)",
        background: "var(--surface-2, rgba(148,163,184,0.08))",
      }}
    >
      {prompt.questions.map((q, qi) => (
        <fieldset
          key={`${prompt.id}-${qi}`}
          disabled={answered || busy}
          style={{ border: 0, margin: qi > 0 ? "12px 0 0" : 0, padding: 0 }}
        >
          {q.header && <div style={{ fontSize: 12, fontWeight: 600, opacity: 0.75, marginBottom: 4 }}>{q.header}</div>}
          <legend style={{ fontWeight: 600, marginBottom: 8 }}>{q.question}</legend>
          <div style={{ display: "grid", gap: 6 }}>
            {q.options.map((opt) => {
              const checked = (selected[qi] ?? []).includes(opt.label);
              return (
                <label
                  key={opt.label}
                  style={{
                    display: "flex",
                    alignItems: "flex-start",
                    gap: 8,
                    cursor: answered || busy ? "default" : "pointer",
                  }}
                >
                  <input
                    type={q.multi_select ? "checkbox" : "radio"}
                    name={`q-${prompt.id}-${qi}`}
                    checked={checked}
                    onChange={() => toggle(qi, opt.label, q.multi_select)}
                    style={{ marginTop: 3 }}
                  />
                  <span>
                    <b>{opt.label}</b>
                    {opt.description && (
                      <span style={{ display: "block", fontSize: 12, opacity: 0.75 }}>{opt.description}</span>
                    )}
                  </span>
                </label>
              );
            })}
            <input
              type="text"
              value={custom[qi] ?? ""}
              onChange={(e) => setCustomText(qi, e.target.value, q.multi_select)}
              placeholder="Khác..."
              aria-label={`${q.header || q.question} - Khác`}
              style={{
                marginTop: 2,
                padding: "6px 8px",
                borderRadius: 6,
                border: "1px solid var(--border, #334155)",
                background: "transparent",
                color: "inherit",
              }}
            />
          </div>
        </fieldset>
      ))}
      <div style={{ marginTop: 10, display: "flex", justifyContent: "flex-end" }}>
        <button type="button" className="btn primary" disabled={answered || busy || !hasAnswer} onClick={submit}>
          {answered ? "Đã gửi câu trả lời" : "Gửi câu trả lời"}
        </button>
      </div>
    </div>
  );
}
