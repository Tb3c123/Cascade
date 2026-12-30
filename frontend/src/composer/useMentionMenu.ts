import { useEffect, useState } from "react";
import { type FileSearchItem, searchWorkspaceFiles } from "../api";
import { type MentionOption, mergeOptions, roleHandle } from "./roleMention";
import { useRoleOptions } from "./useRoleOptions";

const trigger = /(?:^|\s)@([^\s@]*)$/;

function matchMention(text: string, cursor: number) {
  return trigger.exec(text.slice(0, cursor));
}

export function useMentionMenu(workspaceId: string | null | undefined, text: string, cursor: number | null) {
  const match = cursor === null ? null : matchMention(text, cursor);
  const query = match?.[1];
  const key = `${workspaceId ?? ""}:${query ?? ""}`;
  const context = JSON.stringify([key, text, cursor]);
  const [dismissed, setDismissed] = useState<string>();
  const [loaded, setLoaded] = useState<{ key: string; items: FileSearchItem[] }>();
  const [active, setActive] = useState<{ context: string; index: number }>();
  const searching = query !== undefined && dismissed !== context;

  const roles = useRoleOptions(workspaceId, searching);

  useEffect(() => {
    if (dismissed !== undefined && dismissed !== context) setDismissed(undefined);
    if (active && active.context !== context) setActive(undefined);
  }, [active, context, dismissed]);

  useEffect(() => {
    if (!searching || query === undefined) return;
    let alive = true;
    const timer = window.setTimeout(() => {
      void searchWorkspaceFiles(query, workspaceId)
        .then((items) => {
          if (alive) setLoaded({ key, items });
        })
        .catch(() => {
          if (alive) setLoaded({ key, items: [] });
        });
    }, 120);
    return () => {
      alive = false;
      window.clearTimeout(timer);
    };
  }, [key, query, searching, workspaceId]);

  const files = loaded?.key === key ? loaded.items : [];
  const options = searching ? mergeOptions(roles, files, query) : [];
  const activeIndex = active?.context === context && active.index < options.length ? active.index : 0;

  return {
    options,
    activeIndex,
    open: options.length > 0,
    move(delta: number) {
      if (!options.length) return;
      setActive((prev) => {
        const index = prev?.context === context ? prev.index : 0;
        return { context, index: (index + delta + options.length) % options.length };
      });
    },
    select(option: MentionOption, value: string, position: number) {
      const token = matchMention(value, position);
      if (!token) return { nextText: value, nextCursor: position };
      const start = position - token[1].length - 1;
      const suffix = value.slice(position);
      const target = option.kind === "role" ? roleHandle(option.role) : option.item.path;
      const completion = `@${target}`;
      const sep = suffix.startsWith(" ") ? "" : " ";
      const nextText = value.slice(0, start) + completion + sep + suffix;
      const nextCursor = start + completion.length + 1;
      setActive(undefined);
      setDismissed(JSON.stringify([`${workspaceId ?? ""}:${target}`, nextText, nextCursor]));
      return { nextText, nextCursor };
    },
    close() {
      setDismissed(context);
      setActive(undefined);
    },
  };
}
