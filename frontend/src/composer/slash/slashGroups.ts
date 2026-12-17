import type { SlashItem } from "../../api/types";

function scoreMatch(item: SlashItem, q: string): number {
  const name = item.name.toLowerCase();
  if (name.startsWith(q)) return 0;
  if (name.includes(q)) return 1;
  if (item.description.toLowerCase().includes(q) || item.source.toLowerCase().includes(q)) return 2;
  return 3;
}

export function filterSlashItems(items: SlashItem[], rawQuery: string): SlashItem[] {
  const q = rawQuery.replace(/^\//, "").trim().toLowerCase();
  if (!q) return items.slice(0, 25);
  return items
    .map((item) => ({ item, score: scoreMatch(item, q) }))
    .filter(({ score }) => score < 3)
    .sort((a, b) => a.score - b.score || a.item.name.localeCompare(b.item.name))
    .slice(0, 25)
    .map(({ item }) => item);
}
