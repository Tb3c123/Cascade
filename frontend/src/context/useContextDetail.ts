import { useCallback, useEffect, useRef, useState } from "react";
import type { CliName } from "../api/types";
import { getContextDetail, measureContext, setContextThreshold } from "./api";
import { needsMeasure } from "./model";
import { ctxText } from "./text";
import type { ContextCliDetail, ContextDetail } from "./types";

const merge = (old: ContextDetail | null, row: ContextCliDetail) =>
  old && { ...old, clis: old.clis.map((c) => (c.cli === row.cli ? row : c)) };

/** Đọc số ngay (`version` đổi thì đọc lại); chỉ đo thật Claude khi bảng đang mở, đóng hoặc đổi thread thì hủy. */
export function useContextDetail(threadId: string | null, version: string, open: boolean) {
  const [data, setData] = useState<ContextDetail | null>(null);
  const [loading, setLoading] = useState(false);
  const [measuring, setMeasuring] = useState(false);
  const [error, setError] = useState("");
  const [force, setForce] = useState(0);
  const forced = useRef(0);
  const abort = useRef<AbortController | null>(null);

  const load = useCallback(async () => {
    abort.current?.abort();
    const ctl = new AbortController();
    abort.current = ctl;
    setError("");
    if (!threadId) return;
    setLoading(true);
    try {
      const detail = await getContextDetail(threadId, ctl.signal);
      if (!ctl.signal.aborted) setData(detail);
    } catch {
      if (!ctl.signal.aborted) setError(ctxText.loadFailed);
    }
    if (!ctl.signal.aborted) setLoading(false);
  }, [threadId]);

  // biome-ignore lint/correctness/useExhaustiveDependencies: `version` và mở bảng buộc đọc lại.
  useEffect(() => { void load(); return () => abort.current?.abort(); }, [load, version, open]);

  const current = data && data.thread_id === threadId ? data : null;
  const claude = current?.clis.find((c) => c.cli === "claude");
  const canForce = !!claude?.has_session && claude.state !== "running";
  const wanted = open && (needsMeasure(claude) || force !== forced.current);
  useEffect(() => {
    if (!threadId || !wanted) return;
    const ctl = new AbortController();
    const again = force !== forced.current;
    setMeasuring(true);
    measureContext(threadId, again, ctl.signal)
      .then((row) => { if (!ctl.signal.aborted) setData((old) => merge(old, row)); })
      .catch(() => { if (!ctl.signal.aborted) setError(ctxText.measureFailed); })
      .finally(() => { if (ctl.signal.aborted) return; forced.current = force; setMeasuring(false); });
    return () => { ctl.abort(); setMeasuring(false); };
  }, [threadId, wanted, force]);

  const setThreshold = useCallback(async (cli: CliName, tokens: number) => {
    try {
      await setContextThreshold(cli, tokens);
      await load();
      return true;
    } catch {
      setError(ctxText.saveFailed);
      return false;
    }
  }, [load]);

  const refresh = () => { void load(); if (canForce) setForce((n) => n + 1); };
  return { data: current, loading, measuring, error, refresh, setThreshold };
}
