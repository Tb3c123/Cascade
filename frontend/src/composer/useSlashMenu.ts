import { useEffect, useState } from "react";
import { getSlashItems } from "../api";
import type { SlashItem } from "../api/types";
import { type SlashGroupSummary, buildGroupSummaries, filterSlashItems, isSlashGroup } from "./slashGroups";

const cache = new Map<string, Promise<SlashItem[]>>();
const trigger = /(?:^|\s)\/([^\s/]*(?: [^\s/]*)?)$/;

function matchSlash(text: string, cursor: number) {
  const match = trigger.exec(text.slice(0, cursor));
  if (!match) return null;
  const [group, keyword] = match[1].toLowerCase().split(" ");
  return keyword === undefined || isSlashGroup(group) ? match : null;
}

export function useSlashMenu(workspaceId: string | null | undefined, cli: string, text: string, cursor: number | null) {
  const key = `${workspaceId ?? ""}:${cli}`;
  const match = cursor === null ? null : matchSlash(text, cursor);
  const query = match?.[1].toLowerCase();
  const context = JSON.stringify([key, text, cursor]);
  const [dismissed, setDismissed] = useState<string>();
  const [loaded, setLoaded] = useState<{ key: string; items: SlashItem[] }>();
  const [active, setActive] = useState<{ context: string; index: number }>();
  const searching = query !== undefined && dismissed !== context;

  useEffect(() => {
    if (dismissed !== undefined && dismissed !== context) setDismissed(undefined);
    if (active && active.context !== context) setActive(undefined);
  }, [active, context, dismissed]);

  useEffect(() => {
    if (!searching) return;
    let current = true;
    let request = cache.get(key);
    if (!request) {
      request = getSlashItems(workspaceId, cli).catch(() => {
        cache.delete(key);
        return [];
      });
      cache.set(key, request);
    }
    void request.then((items) => {
      if (current) setLoaded({ key, items });
    });
    return () => {
      current = false;
    };
  }, [cli, key, searching, workspaceId]);

  const available = searching && loaded?.key === key ? loaded.items : [];
  const mode: "groups" | "items" = query === "" ? "groups" : "items";
  const groups = mode === "groups" ? buildGroupSummaries(available) : [];
  const items = mode === "items" && query !== undefined ? filterSlashItems(available, query) : [];
  const options = mode === "groups" ? groups : items;
  const activeIndex = active?.context === context && active.index < options.length ? active.index : 0;

  return {
    mode,
    groups,
    items,
    options,
    activeIndex,
    open: options.length > 0,
    move(delta: number) {
      if (!options.length) return;
      setActive((previous) => {
        const index = previous?.context === context ? previous.index : 0;
        return { context, index: (index + delta + options.length) % options.length };
      });
    },
    select(option: SlashItem | SlashGroupSummary, value: string, position: number) {
      const token = matchSlash(value, position);
      if (!token) return { nextText: value, nextCursor: position };
      const start = position - token[1].length - 1;
      const suffix = value.slice(position);
      const isItem = "name" in option;
      const completion = `/${isItem ? option.name : option.group}`;
      const separator = suffix.startsWith(" ") ? "" : " ";
      const nextText = value.slice(0, start) + completion + separator + suffix;
      const nextCursor = start + completion.length + 1;
      setActive(undefined);
      setDismissed(isItem ? JSON.stringify([key, nextText, nextCursor]) : undefined);
      return { nextText, nextCursor };
    },
    close() {
      setDismissed(context);
      setActive(undefined);
    },
  };
}
