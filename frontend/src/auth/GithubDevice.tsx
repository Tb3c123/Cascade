import { useEffect, useRef, useState } from "react";
import { ApiError, type DeviceStart, pollGithubDevice, startGithubDevice } from "../api";
import { errorText } from "./errorText";
import { authText } from "./text";

/** GitHub Device Flow: hiện mã, hỏi máy chủ theo nhịp `interval` cho tới khi xong. */
export function GithubDevice({ mode, onDone }: { mode: "link" | "recover"; onDone: () => void }) {
  const [flow, setFlow] = useState<DeviceStart | null>(null);
  const [error, setError] = useState("");
  const done = useRef(onDone);
  done.current = onDone;

  useEffect(() => {
    let alive = true;
    let timer = 0;
    const fail = (e: unknown) => { if (alive) setError(errorText(e)); };
    const wait = (id: string, seconds: number) => {
      timer = window.setTimeout(async () => {
        try {
          const r = await pollGithubDevice(id);
          if (!alive) return;
          if (r.status === "pending") wait(id, r.interval);
          else done.current();
        } catch (e) {
          if (alive && e instanceof ApiError && e.status === 0) wait(id, seconds);
          else fail(e);
        }
      }, seconds * 1000 + 500);
    };
    startGithubDevice(mode).then((r) => {
      if (!alive) return;
      setFlow(r);
      wait(r.device_id, r.interval);
    }, fail);
    return () => { alive = false; window.clearTimeout(timer); };
  }, [mode]);

  if (error) return <div className="auth-msg err" role="alert">{error}</div>;
  if (!flow) return <div className="auth-msg" role="status">{authText.githubStarting}</div>;
  return (
    <div className="auth-box">
      <span>{authText.githubStep}</span>
      <code className="auth-code">{flow.user_code}</code>
      <a className="btn ghost" href={flow.verification_uri} target="_blank" rel="noreferrer">{authText.githubOpen}</a>
      <span className="auth-hint" role="status">{authText.githubWaiting}</span>
    </div>
  );
}
