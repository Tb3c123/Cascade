import { useState } from "react";
import { errorText } from "../../auth/errorText";

/** Chạy một thao tác: khóa nút khi đang chạy, giữ lỗi để hiện ngay trong thẻ. */
export function useAction() {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const run = async (job: () => Promise<unknown>) => {
    setBusy(true);
    setError("");
    try {
      await job();
    } catch (e) {
      setError(errorText(e));
    } finally {
      setBusy(false);
    }
  };
  return { busy, error, run };
}
