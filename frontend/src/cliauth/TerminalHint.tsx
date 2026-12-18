import type { CliName } from "../api";
import { CopyButton } from "./CopyButton";
import { authVi as t } from "./text";

/** claude, agy: đăng nhập thẳng với CLI trong terminal; Cascade không trung chuyển mã đăng nhập. */
export function TerminalHint({ cli, loggedIn }: { cli: CliName; loggedIn: boolean }) {
  const rows: [string, string][] = [
    [t.installer, `./install/cascade.sh login ${cli}`],
    [t.inContainer, `cascade-login ${loggedIn ? "-f " : ""}${cli}`],
  ];
  const body = (
    <div className="cb-term">
      <span className="cb-dim">{t.terminalNote}</span>
      {rows.map(([label, cmd]) => (
        <div className="cb-term-row" key={label}>
          <small>{label}</small>
          <code className="cb-cmd">{cmd}</code>
          <CopyButton text={cmd} />
        </div>
      ))}
    </div>
  );
  return loggedIn ? <details className="cb-more"><summary>{t.switchAccount}</summary>{body}</details> : body;
}
