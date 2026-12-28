import { useEffect, useState } from "react";
import { getStorageLifecycle, type LifecycleReport } from "../api/storage";
import { cliLabel } from "../shared/format";
import { oracleText } from "../shared/oracle";
import { kindLabel, STATUS, vnDeadline } from "./lifecycleModel";
import "./lifecycle.css";

/** `stamp` đổi (kiểm kê vừa tải lại) thì đọc lại báo cáo. */
export function LifecycleSection({ stamp }: { stamp: unknown }) {
  const [report, setReport] = useState<LifecycleReport | null>(null);
  const [failed, setFailed] = useState(false);
  useEffect(() => {
    if (!stamp) return;
    let alive = true;
    setFailed(false);
    getStorageLifecycle().then((r) => { if (alive) setReport(r); }, () => { if (alive) { setReport(null); setFailed(true); } });
    return () => { alive = false; };
  }, [stamp]);
  const sum = report?.summary;
  return (
    <section className="ds-card lc-card" aria-label="Vòng đời phiên ẩn 3 CLI">
      <div className="ds-card-head">
        <h3>Vòng đời phiên ẩn 3 CLI</h3>
        {report?.dry_run && <span className="ds-pill is-warn">Chế độ Chỉ ghi log (Dry-run)</span>}
      </div>
      {!report && <p className="st-meta">{failed ? "Không tải được báo cáo vòng đời." : "Đang phân loại phiên…"}</p>}
      {report && sum && (
        <>
          <div className="lc-boxes">
            <div className="ds-kpi"><span>🛡️ Bảo vệ OracleAgent</span><b>{sum.protected_oracle}</b></div>
            <div className="ds-kpi"><span>❄️ Đóng băng (phiên cũ)</span><b>{sum.frozen}</b></div>
            <div className="ds-kpi"><span>🧹 Dự kiến dọn</span><b>{sum.scheduled_cleanup}</b></div>
          </div>
          <details>
            <summary>Danh sách {report.items.length} phiên · {sum.active} đang giữ</summary>
            <div className="lc-scroll">
              <table className="lc-table">
                <thead><tr><th>Phiên</th><th>CLI</th><th>Loại</th><th>Trạng thái</th><th>Hạn xóa (giờ VN)</th><th>Lý do</th></tr></thead>
                <tbody>
                  {report.items.map((i) => (
                    <tr key={`${i.cli}:${i.native_id}`}>
                      <td className="lc-name"><b>{i.title || "(không tên)"}</b><small>{i.native_id.slice(0, 8)}</small></td>
                      <td data-label="CLI"><span><span className={`dot c-${i.cli}`} /> {cliLabel(i.cli)}</span></td>
                      <td data-label="Loại">{kindLabel(i.kind)}</td>
                      <td data-label="Trạng thái"><span className={`ds-pill ${STATUS[i.status].tone}`}>{STATUS[i.status].label}</span></td>
                      <td data-label="Hạn xóa">{vnDeadline(i.delete_after)}</td>
                      <td data-label="Lý do">{oracleText(i.reason)}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          </details>
        </>
      )}
    </section>
  );
}
