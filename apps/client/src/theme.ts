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

/** Template warna dan gambar latar. CSP melarang atribut style, jadi lewat CSSOM. */
export function useAppearance(settings: Settings | undefined, image: string | null | undefined) {
  const template = settings?.template;
  const pattern = settings?.pattern;
  const opacity = settings?.panelOpacity;
  useEffect(() => {
    const { dataset } = document.documentElement;
    if (template) dataset.template = template;
    if (pattern) dataset.pattern = pattern;
  }, [template, pattern]);
  useEffect(() => {
    const { style, dataset } = document.documentElement;
    if (image) dataset.image = "";
    else delete dataset.image;
    style.setProperty("--wallpaper", image ? `url("${image}")` : "none");
    // Tanpa gambar tidak ada yang perlu ditembus, jadi panel solid.
    style.setProperty("--solid", image && opacity !== undefined ? `${clampOpacity(opacity)}%` : "100%");
  }, [image, opacity]);
}

export const MIN_OPACITY = 60;
export const clampOpacity = (percent: number) => Math.min(100, Math.max(MIN_OPACITY, percent));
