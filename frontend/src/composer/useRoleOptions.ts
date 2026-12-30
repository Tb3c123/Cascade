import { useEffect, useState } from "react";
import { type RoleItem, listRolesCached } from "../api/roles";

/** Vai của dự án đang soạn, chỉ tải khi popup `@` cần; lỗi thì coi như không có vai. */
export function useRoleOptions(workspaceId: string | null | undefined, active: boolean): RoleItem[] {
  const key = workspaceId ?? "";
  const [loaded, setLoaded] = useState<{ key: string; items: RoleItem[] }>();
  useEffect(() => {
    if (!active) return;
    let alive = true;
    listRolesCached(key || null).then(
      (items) => { if (alive) setLoaded({ key, items }); },
      () => { if (alive) setLoaded({ key, items: [] }); },
    );
    return () => { alive = false; };
  }, [key, active]);
  return loaded?.key === key ? loaded.items : [];
}
