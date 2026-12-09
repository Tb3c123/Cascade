import { type ClipboardEvent, type KeyboardEvent, useEffect, useRef, useState } from "react";
import { vi } from "../shared/vi";

const LEN = 6;

interface OtpInputProps {
  onComplete: (code: string) => void;
  onChange?: (code: string) => void;
  disabled?: boolean;
  error?: boolean;
  resetKey?: number;
}

export function OtpInput({ onComplete, onChange, disabled, error, resetKey = 0 }: OtpInputProps) {
  const [digits, setDigits] = useState<string[]>(() => Array(LEN).fill(""));
  const refs = useRef<Array<HTMLInputElement | null>>([]);

  // biome-ignore lint/correctness/useExhaustiveDependencies: chỉ xóa ô khi cha đổi resetKey
  useEffect(() => {
    setDigits(Array(LEN).fill(""));
    refs.current[0]?.focus();
  }, [resetKey]);

  const commit = (next: string[]) => {
    setDigits(next);
    const code = next.join("");
    onChange?.(code);
    if (code.length === LEN) onComplete(code);
  };

  const fill = (start: number, raw: string) => {
    const chars = raw
      .replace(/\D/g, "")
      .slice(0, LEN - start)
      .split("");
    if (chars.length === 0) return;
    const next = [...digits];
    chars.forEach((c, i) => {
      next[start + i] = c;
    });
    commit(next);
    refs.current[Math.min(start + chars.length, LEN - 1)]?.focus();
  };

  const onKeyDown = (i: number, e: KeyboardEvent<HTMLInputElement>) => {
    if (e.key === "Backspace" && !digits[i] && i > 0) {
      e.preventDefault();
      const next = [...digits];
      next[i - 1] = "";
      commit(next);
      refs.current[i - 1]?.focus();
    } else if (e.key === "ArrowLeft" && i > 0) refs.current[i - 1]?.focus();
    else if (e.key === "ArrowRight" && i < LEN - 1) refs.current[i + 1]?.focus();
  };

  const onPaste = (e: ClipboardEvent<HTMLInputElement>) => {
    e.preventDefault();
    fill(0, e.clipboardData.getData("text"));
  };

  return (
    <div className={error ? "otp err" : "otp"}>
      {digits.map((d, i) => (
        <input
          // biome-ignore lint/suspicious/noArrayIndexKey: 6 ô cố định theo vị trí
          key={i}
          ref={(el) => {
            refs.current[i] = el;
          }}
          type="text"
          inputMode="numeric"
          autoComplete={i === 0 ? "one-time-code" : "off"}
          maxLength={1}
          value={d}
          disabled={disabled}
          aria-label={vi.auth.digit(i + 1)}
          aria-invalid={error || undefined}
          onFocus={(e) => e.currentTarget.select()}
          onChange={(e) => {
            if (e.target.value === "") {
              const next = [...digits];
              next[i] = "";
              commit(next);
            } else fill(i, e.target.value.slice(-1));
          }}
          onKeyDown={(e) => onKeyDown(i, e)}
          onPaste={onPaste}
        />
      ))}
    </div>
  );
}
