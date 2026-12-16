// localStorage helpers for sidebar pin/unread/read-at state.

/** Reads a `cascade_*` key. May throw if storage is blocked. */
export function getStored(key: string): string | null {
  return localStorage.getItem(key);
}

export function loadSet(key: string): Set<string> {
  try {
    const raw = getStored(key);
    const parsed = raw ? (JSON.parse(raw) as unknown) : [];
    return Array.isArray(parsed) ? new Set(parsed.filter((x): x is string => typeof x === "string")) : new Set();
  } catch {
    return new Set();
  }
}

export function loadMap(key: string): Record<string, number> {
  try {
    const raw = getStored(key);
    const parsed = raw ? (JSON.parse(raw) as unknown) : null;
    return parsed && typeof parsed === "object" && !Array.isArray(parsed) ? (parsed as Record<string, number>) : {};
  } catch {
    return {};
  }
}

export function saveJson(key: string, val: unknown) {
  try {
    localStorage.setItem(key, JSON.stringify(val));
  } catch {
    /* ignore */
  }
}
