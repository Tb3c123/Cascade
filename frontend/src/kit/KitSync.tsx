import { useState } from "react";
import type { KitStatus } from "./api";
import { ProjectSync } from "./ProjectSync";
import { kitStateLabel, kitVi as t } from "./text";

export function KitSync({ st, rev, libStat }: {
  st: KitStatus; rev: number; libStat: { agents: number; skills: number; rules: number };
}) {
  const [projStat, setProjStat] = useState({ total: 0, stale: 0 });
  const libraryCount = libStat.agents + libStat.skills + libStat.rules;
  return (
    <>
      <div className="ds-kpis kit-kpis">
        <div className={`ds-kpi ${st.state === "ok" ? "is-ok" : "is-warn"}`}>
          <span>Trạng thái</span><b>{kitStateLabel[st.state]}</b>
          <small>{st.conflict_files ? `${st.conflict_files} tệp cần xử lý` : "Nguồn kiến thức"}</small>
        </div>
        <div className={`ds-kpi ${projStat.stale ? "is-warn" : "is-ok"}`}>
          <span>Dự án đồng bộ</span><b>{projStat.total ? `${projStat.total - projStat.stale}/${projStat.total}` : "—"}</b>
          <small>{projStat.stale ? t.someDrift(projStat.stale) : "Đúng chuẩn kit"}</small>
        </div>
        <div className="ds-kpi is-acc">
          <span>Thư viện kit</span><b>{libraryCount}</b>
          <small>{libStat.agents} Agent · {libStat.skills} Skill · {libStat.rules} Luật</small>
        </div>
      </div>
      <ProjectSync rev={rev} onStats={setProjStat} />
    </>
  );
}
