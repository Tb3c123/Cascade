import { useCallback, useEffect, useState } from "react";
import { listSecurity, type SecurityOverview } from "../api";
import { errorText } from "../auth/errorText";
import { vi } from "../shared/vi";
import { LinkedSection } from "./security/LinkedSection";
import { PasskeySection } from "./security/PasskeySection";
import { RecoverySection } from "./security/RecoverySection";
import "../auth/auth.css";
import "../storage/storage.css";
import "./security/security.css";

export function SecurityPage() {
  const [data, setData] = useState<SecurityOverview | null>(null);
  const [error, setError] = useState("");

  const reload = useCallback(async () => {
    try {
      setData(await listSecurity());
      setError("");
    } catch (e) {
      setError(errorText(e));
    }
  }, []);
  useEffect(() => { void reload(); }, [reload]);

  return (
    <div className="sec-page">
      <div className="sec-wrap">
        {error && <div className="auth-msg err" role="alert">{error}</div>}
        {!data ? (
          error ? <button type="button" className="btn" onClick={() => void reload()}>{vi.app.retry}</button> : <p className="empty">{vi.app.loading}</p>
        ) : (
          <>
            <PasskeySection items={data.passkeys} reload={reload} />
            <RecoverySection left={data.recovery_codes_left} reload={reload} />
            <LinkedSection data={data} reload={reload} />
          </>
        )}
      </div>
    </div>
  );
}
