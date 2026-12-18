import { useState } from "react";
import { authVi as t } from "./text";

export function CopyButton({ text }: { text: string }) {
  const [done, setDone] = useState(false);
  const copy = () => {
    void navigator.clipboard?.writeText(text).then(() => { setDone(true); window.setTimeout(() => setDone(false), 1500); });
  };
  return <button type="button" className="ctl" onClick={copy}>{done ? t.copied : t.copy}</button>;
}
