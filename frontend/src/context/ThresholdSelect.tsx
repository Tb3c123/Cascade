import type { CliName } from "../api/types";
import { CLI_TITLE, thresholdLabel, thresholdOptions } from "./model";
import { ctxText } from "./text";
import "./context.css";

interface Props {
  cli: CliName;
  value: number;
  /** Mốc đang áp dụng, hiện kèm mục "Tự động". */
  limit?: number;
  disabled?: boolean;
  onChange: (tokens: number) => void;
}

export function ThresholdSelect({ cli, value, limit, disabled, onChange }: Props) {
  return (
    <select className="ctxi-select" aria-label={ctxText.thresholdOf(CLI_TITLE[cli])} value={value} disabled={disabled}
      onChange={(e) => onChange(Number(e.target.value))}>
      {thresholdOptions(value).map((n) => (
        <option key={n} value={n}>
          {`${ctxText.threshold}: ${thresholdLabel(n, n === 0 && value === 0 ? limit : undefined)}`}
        </option>
      ))}
    </select>
  );
}
