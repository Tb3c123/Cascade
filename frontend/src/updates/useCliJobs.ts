import { useRef, useState } from "react";
import type { CliName } from "../api/types";
import { runUpdate } from "../api/updates";
import { updatesVi as t } from "./text";

export type CliAction = "update" | "rollback" | "check";
export interface CliJob {
  running?: CliAction;
  message?: string;
}

export function useCliJobs(refresh: (force?: boolean) => Promise<boolean>) {
  const [jobs, setJobs] = useState<Partial<Record<CliName, CliJob>>>({});
  const locks = useRef(new Set<CliName>());

  const act = async (cli: CliName, action: CliAction) => {
    if (locks.current.has(cli)) return;
    locks.current.add(cli);
    const put = (job: CliJob) => setJobs((old) => ({ ...old, [cli]: job }));
    put({ running: action, message: action === "check" ? t.checking : t.working });
    try {
      if (action === "check") {
        put({ message: (await refresh(true)) ? t.checked : t.unknown });
        return;
      }
      const r = await runUpdate(cli, action);
      await refresh();
      put({ message: t.done(r.version ?? "?") });
    } catch (err) {
      put({ message: err instanceof Error && err.message ? err.message : t.failed });
    } finally {
      locks.current.delete(cli);
    }
  };

  return { jobs, act };
}
