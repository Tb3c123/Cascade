import { useEffect, useState } from "react";
import { loadSlash } from "./useSlashMenu";

const EMPTY = new Set<string>();

/** Tên lệnh "/" mà CLI này nhận được; rỗng khi chưa biết CLI. */
export function useSlashNames(workspaceId: string | null | undefined, cli: string | undefined): Set<string> {
  const key = `${workspaceId ?? ""}:${cli ?? ""}`;
  const [got, setGot] = useState<{ key: string; names: Set<string> }>();
  useEffect(() => {
    if (!cli) return;
    let live = true;
    void loadSlash(workspaceId, cli).then((items) => {
      if (live) setGot({ key, names: new Set(items.map((item) => item.name)) });
    });
    return () => {
      live = false;
    };
  }, [cli, key, workspaceId]);
  return cli && got?.key === key ? got.names : EMPTY;
}
