import { useState } from "react";
import { vi } from "../../shared/vi";

/** Bấm hai lần mới thực hiện: lần đầu đổi nhãn thành "Xác nhận". */
export function ConfirmButton({ label, disabled, onConfirm }: { label: string; disabled?: boolean; onConfirm: () => void }) {
  const [armed, setArmed] = useState(false);
  return (
    <button
      type="button"
      className={armed ? "btn sec-danger" : "btn ghost"}
      disabled={disabled}
      onBlur={() => setArmed(false)}
      onClick={() => {
        setArmed(!armed);
        if (armed) onConfirm();
      }}
    >
      {armed ? `${vi.app.confirm}: ${label}` : label}
    </button>
  );
}
