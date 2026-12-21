import { useCallback, useEffect, useState } from "react";
import { getStored } from "./hooks/alertStorage";

export type Theme = "dark" | "light";

const KEY = "cascade_theme";
const META_COLOR: Record<Theme, string> = { dark: "#17171A", light: "#F4F3F0" };

function readStored(): Theme {
  try {
    return getStored(KEY) === "light" ? "light" : "dark";
  } catch {
    return "dark";
  }
}

function applyTheme(theme: Theme): void {
  const root = document.documentElement;
  if (theme === "light") root.dataset.theme = "light";
  else delete root.dataset.theme;
  document.querySelector('meta[name="theme-color"]')?.setAttribute("content", META_COLOR[theme]);
}

export function useTheme(): { theme: Theme; toggle: () => void; setTheme: (t: Theme) => void } {
  const [theme, setThemeState] = useState<Theme>(readStored);

  useEffect(() => {
    applyTheme(theme);
  }, [theme]);

  const setTheme = useCallback((t: Theme) => {
    try {
      localStorage.setItem(KEY, t);
    } catch {
      // Bỏ qua: không lưu được vẫn đổi theme cho phiên hiện tại.
    }
    setThemeState(t);
  }, []);

  const toggle = useCallback(() => setTheme(theme === "dark" ? "light" : "dark"), [theme, setTheme]);
  return { theme, toggle, setTheme };
}
