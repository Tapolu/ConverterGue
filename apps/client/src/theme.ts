import { useEffect } from "react";
import type { Theme } from "./bindings";

/** Memasang tema di <html>. "system" ikut perubahan tema OS selama app terbuka. */
export function applyTheme(theme: Theme) {
  const media = window.matchMedia("(prefers-color-scheme: dark)");
  const apply = () => {
    const dark = theme === "dark" || (theme === "system" && media.matches);
    document.documentElement.dataset.theme = dark ? "dark" : "light";
  };
  apply();
  media.addEventListener("change", apply);
  return () => media.removeEventListener("change", apply);
}

export function useTheme(theme: Theme) {
  useEffect(() => applyTheme(theme), [theme]);
}
