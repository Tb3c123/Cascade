import { useEffect, useState } from "react";
import { ApiError, type FileReadResp, readWorkspaceFile, searchWorkspaceFiles } from "../api";
import { fileVi as t } from "./fileText";

/** Đọc tệp; không thấy đúng đường dẫn thì tìm theo tên trong workspace. */
export function useFileContent(path: string, workspaceId?: string | null) {
  const [data, setData] = useState<FileReadResp | null>(null);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(true);
  const [choices, setChoices] = useState<string[]>([]);
  const [picked, setPicked] = useState<string | null>(null);

  useEffect(() => {
    let alive = true;
    const target = picked ?? path;
    const load = async () => {
      try {
        const res = await readWorkspaceFile(target, workspaceId);
        if (alive) setData(res);
      } catch (e) {
        const name = target.split("/").pop() ?? target;
        const tail = target.replace(/^(\.\/)+/, "");
        // Chỉ tìm theo tên khi không thấy tệp; lỗi quyền/mạng thì báo đúng lỗi.
        const missing = e instanceof ApiError && e.status === 404;
        const found = !missing || target.startsWith("/") ? [] : await searchWorkspaceFiles(name, workspaceId).catch(() => []);
        const hits = found.filter((f) => !f.is_dir && (f.path === tail || f.path.endsWith(`/${tail}`))).map((f) => f.path);
        if (!alive) return;
        // Backend cắt ở 25 kết quả: khi đó không tự chọn hộ người dùng.
        if (hits.length === 1 && found.length < 25 && hits[0] !== target) return setPicked(hits[0]);
        if (hits.length > 0 && hits[0] !== target) return setChoices(hits);
        setError(e instanceof Error && e.message ? e.message : t.failed);
      }
      if (alive) setBusy(false);
    };
    setBusy(true);
    setError("");
    setChoices([]);
    void load();
    return () => {
      alive = false;
    };
  }, [path, picked, workspaceId]);

  return { data, error, busy: busy && choices.length === 0, choices, pick: setPicked, resolved: picked ?? path };
}
