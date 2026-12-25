import type { SecurityOverview } from "../../api";
import { ProviderCard } from "./ProviderCard";
import { secText } from "./text";

export function LinkedSection({ data, reload }: { data: SecurityOverview; reload: () => Promise<void> }) {
  const linked = (p: "github" | "google") => data.linked.find((a) => a.provider === p);
  return (
    <section className="ds-card">
      <div className="ds-card-head"><h3>{secText.linkedTitle}</h3></div>
      <p className="sec-hint">{secText.linkedHint}</p>
      <ProviderCard provider="github" clientId={data.oauth.github_client_id} hasSecret={false} account={linked("github")} reload={reload} />
      <ProviderCard provider="google" clientId={data.oauth.google_client_id} hasSecret={data.oauth.google_has_secret} account={linked("google")} reload={reload} />
    </section>
  );
}
