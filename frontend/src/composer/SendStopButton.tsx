import { useBusy } from "../shared/busy/useBusy";
import { IconSend, IconStop } from "../shared/icons";
import { vi } from "../shared/vi";

interface Props {
  running: boolean;
  sending: boolean;
  disabled: boolean;
  onSend: () => void;
  onStop: () => unknown;
}

export function SendStopButton({ running, sending, disabled, onSend, onStop }: Props) {
  const [stopping, run] = useBusy();
  if (running && !sending)
    // chưa gửi xong thì chưa có lượt để dừng
    return (
      <button
        type="button"
        id="stop-btn"
        className="btn danger round"
        aria-label={vi.composer.stop}
        aria-busy={!!stopping}
        onClick={() => void run("stop", onStop)}
      >
        <IconStop />
      </button>
    );
  return (
    <button
      type="button"
      id="send-btn"
      className="btn primary round"
      aria-label={vi.composer.send}
      aria-busy={sending}
      disabled={disabled || sending}
      onClick={onSend}
    >
      <IconSend />
    </button>
  );
}
