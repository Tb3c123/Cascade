import type { SlashItem } from "../api/types";

export interface SlashGroupSummary {
  group: string;
  label: string;
  description: string;
  count: number;
}

const groups = [
  ["cli", "Lệnh CLI", "Lệnh có sẵn của công cụ dòng lệnh"],
  ["ws", "Không gian làm việc", "Lệnh và kỹ năng của dự án hiện tại"],
  ["agy", "Antigravity", "Lệnh và kỹ năng của Antigravity"],
  ["claude", "Claude", "Lệnh và kỹ năng của Claude Code"],
  ["codex", "Codex", "Lệnh và kỹ năng của Codex"],
  ["arch", "Kiến trúc", "Thiết kế hệ thống và tổ chức mã nguồn"],
  ["backend", "Máy chủ", "Dịch vụ, API và cơ sở dữ liệu"],
  ["frontend", "Giao diện", "Phát triển giao diện và trải nghiệm người dùng"],
  ["qa", "Kiểm thử", "Kiểm thử và đảm bảo chất lượng"],
  ["security", "Bảo mật", "Đánh giá và cải thiện bảo mật"],
  ["devops", "Vận hành", "Triển khai, hạ tầng và tự động hóa"],
  ["docs", "Tài liệu", "Viết và cập nhật tài liệu"],
  ["ai", "Trí tuệ nhân tạo", "Mô hình AI và quy trình làm việc với AI"],
  ["other", "Khác", "Lệnh và kỹ năng thuộc các chủ đề khác"],
] as const;

export function isSlashGroup(group: string): boolean {
  return groups.some(([key]) => key === group);
}

function itemGroup(item: SlashItem): string {
  const group = (item.group || item.source).toLowerCase();
  return isSlashGroup(group) ? group : "other";
}

export function buildGroupSummaries(items: SlashItem[]): SlashGroupSummary[] {
  const counts = new Map<string, number>();
  for (const item of items) {
    const group = itemGroup(item);
    counts.set(group, (counts.get(group) ?? 0) + 1);
  }
  return groups
    .map(([group, label, description]) => ({ group, label, description, count: counts.get(group) ?? 0 }))
    .filter(({ count }) => count > 0);
}

export function filterSlashItems(items: SlashItem[], rawQuery: string): SlashItem[] {
  const query = rawQuery.replace(/^\//, "").toLowerCase();
  const space = query.indexOf(" ");
  const prefix = space === -1 ? query : query.slice(0, space);
  const exact = isSlashGroup(prefix);
  const scoped = exact || (prefix !== "" && groups.some(([group]) => group.startsWith(prefix)));

  return items
    .filter((item) => {
      const group = itemGroup(item);
      const fields = [item.name, item.description];
      if (space !== -1) {
        const keyword = query.slice(space + 1);
        return exact && group === prefix && fields.some((field) => field.toLowerCase().includes(keyword));
      }
      if (scoped) return exact ? group === prefix : group.startsWith(prefix);
      return [...fields, group, item.group ?? "", item.source].some((field) => field.toLowerCase().includes(query));
    })
    .slice(0, 14);
}
