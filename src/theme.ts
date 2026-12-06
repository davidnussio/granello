import { editorPalettes } from "./editorPalettes";

export const colorKeys = [
  "bg",
  "panel",
  "card",
  "line",
  "text",
  "muted",
  "accent",
  "on-accent",
  "accent-soft",
  "ai",
  "rec",
  "on-rec",
] as const;
export type ColorKey = (typeof colorKeys)[number];
export type Colors = Record<ColorKey, string>;
export interface CustomTheme {
  id: string;
  name: string;
  colors: Colors;
}
export interface Themes {
  selected: string;
  custom: CustomTheme[];
}

const key = "granello.themes.v1";
const system = window.matchMedia("(prefers-color-scheme: dark)");
export const isColor = (value: unknown): value is string =>
  typeof value === "string" && /^#[0-9a-f]{6}$/i.test(value);

function luminance(hex: string): number {
  const [r, g, b] = [1, 3, 5].map((i) => {
    const c = parseInt(hex.slice(i, i + 2), 16) / 255;
    return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

// Mantiene il colore scelto se raggiunge 4.5:1, altrimenti sceglie tra nero e bianco.
export function readableLabel(background: string, preferred?: string): string {
  const bg = luminance(background) + 0.05;
  if (preferred && isColor(preferred)) {
    const fg = luminance(preferred) + 0.05;
    if (Math.max(bg, fg) / Math.min(bg, fg) >= 4.5) return preferred;
  }
  return bg / 0.05 > 1.05 / bg ? "#000000" : "#ffffff";
}

export const editorThemes: CustomTheme[] = editorPalettes.map(({ id, name, colors }) => ({
  id,
  name,
  colors: { ...colors, "on-accent": readableLabel(colors.accent), "on-rec": readableLabel(colors.rec) },
}));

function readTheme(value: unknown): CustomTheme[] {
  if (!value || typeof value !== "object") return [];
  const theme = value as Partial<CustomTheme>;
  if (
    typeof theme.id !== "string" ||
    !theme.id.startsWith("user-") ||
    typeof theme.name !== "string" ||
    !theme.name.trim() ||
    !theme.colors
  )
    return [];
  const colors = { ...theme.colors };
  // Le palette salvate prima dei colori delle etichette hanno dieci campi.
  if (colors["on-accent"] === undefined && isColor(colors.accent))
    colors["on-accent"] = readableLabel(colors.accent);
  if (colors["on-rec"] === undefined && isColor(colors.rec)) colors["on-rec"] = readableLabel(colors.rec);
  return colorKeys.every((k) => isColor(colors[k])) ? [{ id: theme.id, name: theme.name, colors }] : [];
}

export function loadThemes(): Themes {
  try {
    const raw = JSON.parse(localStorage.getItem(key) ?? "null");
    const custom: CustomTheme[] = Array.isArray(raw?.custom) ? raw.custom.flatMap(readTheme) : [];
    const selected =
      ["system", "light", "dark", "ink"].includes(raw?.selected) ||
      editorThemes.some((th) => th.id === raw?.selected) ||
      custom.some((th) => th.id === raw?.selected)
        ? raw.selected
        : "system";
    return { selected, custom };
  } catch {
    return { selected: "system", custom: [] };
  }
}

export function currentColors(): Colors {
  const style = getComputedStyle(document.documentElement);
  return Object.fromEntries(colorKeys.map((k) => [k, style.getPropertyValue("--" + k).trim()])) as Colors;
}

function applyThemes(themes: Themes) {
  const root = document.documentElement;
  const palette =
    editorThemes.find((th) => th.id === themes.selected) ??
    themes.custom.find((th) => th.id === themes.selected);
  let dark = themes.selected === "dark" || (themes.selected === "system" && system.matches);
  if (palette) {
    const [r, g, b] = [1, 3, 5].map((i) => parseInt(palette.colors.bg.slice(i, i + 2), 16));
    dark = 0.299 * r + 0.587 * g + 0.114 * b < 128;
  }
  root.dataset.theme = themes.selected;
  root.dataset.scheme = dark ? "dark" : "light";
  root.toggleAttribute("data-custom-theme", !!palette);
  for (const k of colorKeys) {
    if (palette) root.style.setProperty("--custom-" + k, palette.colors[k]);
    else root.style.removeProperty("--custom-" + k);
  }
}

export function saveThemes(themes: Themes) {
  localStorage.setItem(key, JSON.stringify(themes));
  applyThemes(themes);
}

const refresh = () => applyThemes(loadThemes());

export function initTheme() {
  refresh();
  system.addEventListener("change", refresh);
}
