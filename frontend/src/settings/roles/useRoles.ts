import { useCallback, useEffect, useRef, useState } from "react";
import { type RoleItem, deleteRole, listRoles, resetRoles, saveRole } from "../../api/roles";
import { ApiError } from "../../api/client";
import { type RoleDraft, emptyDraft, toBody, toDraft } from "./model";
import { rolesText as t } from "./text";

const message = (e: unknown, fallback: string) => (e instanceof ApiError && e.status > 0 && e.message ? e.message : fallback);

interface Editing {
  draft: RoleDraft;
  base: RoleDraft;
  isNew: boolean;
}
const edit = (draft: RoleDraft, isNew = false): Editing => ({ draft, base: draft, isNew });

/** Danh sách vai của một phạm vi (`""` là toàn cục) và vai đang sửa. */
export function useRoles(workspaceId: string) {
  const [items, setItems] = useState<RoleItem[]>([]);
  const [maxBytes, setMaxBytes] = useState(4096);
  const [editing, setEditing] = useState<Editing | null>(null);
  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");
  const scope = useRef(workspaceId);
  scope.current = workspaceId;

  const load = useCallback(async (selectId?: string) => {
    const res = await listRoles(workspaceId || null);
    if (scope.current !== workspaceId) return;
    setItems(res.items);
    setMaxBytes(res.max_prompt_bytes);
    const found = res.items.find((r) => r.id === selectId);
    setEditing(found ? edit(toDraft(found)) : null);
  }, [workspaceId]);

  useEffect(() => {
    setItems([]);
    setEditing(null);
    setError("");
    setNotice("");
    setLoading(true);
    load()
      .catch((e) => { if (scope.current === workspaceId) setError(message(e, t.loadFailed)); })
      .finally(() => { if (scope.current === workspaceId) setLoading(false); });
  }, [load, workspaceId]);

  const dirty = !!editing && JSON.stringify(editing.draft) !== JSON.stringify(editing.base);
  const mayLeave = () => !dirty || window.confirm(t.confirmDiscard);
  const open = (next: Editing) => {
    if (!mayLeave()) return;
    setError("");
    setNotice("");
    setEditing(next);
  };

  const run = async (job: () => Promise<unknown>, selectId?: string, done = "") => {
    setBusy(true);
    setError("");
    setNotice("");
    try {
      await job();
      await load(selectId);
      setNotice(done);
    } catch (e) {
      setError(message(e, t.saveFailed));
    } finally {
      setBusy(false);
    }
  };

  const ws = workspaceId || null;
  return {
    items, maxBytes, editing, loading, busy, error, notice, mayLeave,
    select: (r: RoleItem) => { if (editing?.isNew || editing?.draft.id !== r.id) open(edit(toDraft(r))); },
    create: () => open(edit(emptyDraft(), true)),
    change: (patch: Partial<RoleDraft>) => {
      setNotice("");
      setEditing((old) => old && { ...old, draft: { ...old.draft, ...patch } });
    },
    save: () => {
      if (!editing) return;
      const { draft } = editing;
      void run(() => saveRole(draft.id, toBody(draft), ws), draft.id, t.saved);
    },
    reset: (r: RoleItem) => {
      if (window.confirm(t.confirmReset(r.name))) void run(() => deleteRole(r.id, ws), r.id);
    },
    remove: (r: RoleItem) => {
      if (window.confirm(t.confirmDelete(r.name))) void run(() => deleteRole(r.id, ws));
    },
    resetAll: () => {
      if (window.confirm(ws ? t.confirmResetProject : t.confirmResetGlobal)) void run(() => resetRoles(ws));
    },
  };
}
