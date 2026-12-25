import { useState } from "react";
import { type AuthMe, googleStartUrl } from "../api";
import { GithubDevice } from "./GithubDevice";
import { authText } from "./text";

/** Chỉ hiện nút cho nhà cung cấp đã liên kết và còn cấu hình OAuth. */
export function OAuthLogin({ me, onActive }: { me: AuthMe; onActive: () => void }) {
  const [github, setGithub] = useState(false);
  const usable = (p: "github" | "google") => !!me.linked_providers?.includes(p) && !!me.oauth_configured?.[p];
  if (!usable("github") && !usable("google")) return null;
  return (
    <div className="auth-stack">
      {usable("github") && (
        <button type="button" className="btn auth-alt" aria-expanded={github} onClick={() => setGithub((v) => !v)}>
          {authText.githubLogin}
        </button>
      )}
      {github && <GithubDevice mode="recover" onDone={onActive} />}
      {usable("google") && (
        <button type="button" className="btn auth-alt" onClick={() => window.location.assign(googleStartUrl("recover"))}>
          {authText.googleLogin}
        </button>
      )}
    </div>
  );
}
