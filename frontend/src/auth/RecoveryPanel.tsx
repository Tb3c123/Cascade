import type { AuthMe } from "../api";
import { RecoveryCodeForm } from "./RecoveryCodeForm";
import { authText } from "./text";

interface Props { me: AuthMe | null; onActive: () => void; onBack: () => void }

export function RecoveryPanel({ me, onActive, onBack }: Props) {
  return (
    <div>
      <p>{authText.recoverIntro}</p>
      <section className="auth-way" aria-labelledby="way1">
        <h3 id="way1">{authText.way1}</h3>
        <p>{me?.recovery_codes_left === 0 ? authText.noCodes : authText.way1Hint}</p>
        <RecoveryCodeForm onActive={onActive} />
      </section>
      <section className="auth-way" aria-labelledby="way2">
        <h3 id="way2">{authText.way2}</h3>
        <p>{authText.way2Hint}</p>
        <ol>{authText.steps.map((s) => <li key={s}>{s}</li>)}</ol>
        <p><b>{authText.keep}</b></p>
        <button type="button" className="btn auth-alt" onClick={() => window.location.reload()}>{authText.reload}</button>
      </section>
      <button type="button" className="auth-link" onClick={onBack}>{authText.back}</button>
    </div>
  );
}
