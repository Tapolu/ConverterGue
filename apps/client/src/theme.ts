import { useEffect } from "react";
import type { Settings, Theme } from "./bindings";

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

/** Warna aksen, kepekatan panel, dan gambar latar. CSP melarang atribut style, jadi lewat CSSOM. */
export function useAppearance(settings: Settings | undefined, image: string | null | undefined) {
  const accent = settings?.accent;
  const opacity = settings?.panelOpacity;
  useEffect(() => {
    const root = document.documentElement;
    if (accent) root.dataset.accent = accent;
    if (opacity !== undefined) root.style.setProperty("--solid", `${clampOpacity(opacity)}%`);
  }, [accent, opacity]);
  useEffect(() => {
    document.documentElement.style.setProperty("--wallpaper", image ? `url("${image}")` : "none");
  }, [image]);
}

export const MIN_OPACITY = 60;
export const clampOpacity = (percent: number) => Math.min(100, Math.max(MIN_OPACITY, percent));
