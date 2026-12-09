import DOMPurify from "dompurify";
import QRCode from "qrcode";
import { useEffect, useState } from "react";
import { extractTotpSecret } from "../shared/format";
import { IconCheck, IconCopy } from "../shared/icons";
import { vi } from "../shared/vi";

export function QrPreview({ otpauthUri }: { otpauthUri: string }) {
  const [svg, setSvg] = useState("");
  const [showSecret, setShowSecret] = useState(false);
  const [copied, setCopied] = useState(false);
  const secret = extractTotpSecret(otpauthUri);

  useEffect(() => {
    let alive = true;
    QRCode.toString(otpauthUri, { type: "svg", margin: 1, width: 168 })
      .then((raw) => {
        if (alive) setSvg(DOMPurify.sanitize(raw, { USE_PROFILES: { svg: true } }));
      })
      .catch(() => {
        if (alive) setSvg("");
      });
    return () => {
      alive = false;
    };
  }, [otpauthUri]);

  const copy = async () => {
    try {
      await navigator.clipboard.writeText(secret);
      setCopied(true);
      window.setTimeout(() => setCopied(false), 1500);
    } catch {
      setShowSecret(true);
    }
  };

  return (
    <div>
      <div className="qr-box" role="img" aria-label={vi.auth.qrAlt} dangerouslySetInnerHTML={{ __html: svg }} />
      <div style={{ textAlign: "center", marginBottom: 12 }}>
        <button type="button" className="btn ghost" aria-expanded={showSecret} onClick={() => setShowSecret((v) => !v)}>
          {showSecret ? vi.auth.hideSecret : vi.auth.showSecret}
        </button>
      </div>
      {showSecret && (
        <div className="qr-secret">
          <span className="sr-only">{vi.auth.secretLabel}</span>
          <code>{secret}</code>
          <button type="button" className="btn icon ghost" aria-label={vi.app.copy} onClick={copy}>
            {copied ? <IconCheck /> : <IconCopy />}
          </button>
          <span aria-live="polite" className="sr-only">
            {copied ? vi.app.copied : ""}
          </span>
        </div>
      )}
    </div>
  );
}
