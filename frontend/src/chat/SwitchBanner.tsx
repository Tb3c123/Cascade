import type { SwitchBannerInfo } from "../api/types";
import { IconBolt } from "../shared/icons";
import { vi } from "../shared/vi";

// biome-ignore format: Keep this component or hook within the agreed file line cap.
export function SwitchBanner({ banner }: { banner: SwitchBannerInfo }) {
  return <div className="switch-banner" aria-live="polite">
    <IconBolt /><span>{vi.chat.switched(banner.from, banner.to).split(/(agy|claude|codex)/g).map((part, i) => {
      // biome-ignore lint/suspicious/noArrayIndexKey: Sentence fragments have fixed positions.
      return <span key={`${part}-${i}`} className={`c-${part}`} style={{ color: "var(--c, inherit)" }}>{part}</span>;
    })}</span>
    <span>{banner.reason}</span>
  </div>;
}
