import { vi } from "../shared/vi";

export interface OlderProps {
  hasOlder?: boolean;
  loadingOlder?: boolean;
  /** Lần tải trước lỗi: ngừng tự tải khi cuộn, chỉ còn nút bấm. */
  olderFailed?: boolean;
  totalCount?: number;
  loadOlder?: () => unknown;
}

export function OlderButton({ shown, total, busy, onLoad }: { shown: number; total: number; busy?: boolean; onLoad: () => void }) {
  return (
    <button type="button" className="btn outline load-older" aria-busy={busy} disabled={busy} onClick={onLoad}>
      {busy ? vi.app.loading : vi.chat.loadOlder(shown, total)}
    </button>
  );
}
