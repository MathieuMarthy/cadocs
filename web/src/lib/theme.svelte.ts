/** `web/public/theme.js` applies the choice before the first paint, and this changes it. */

const KEY = "cadocs-theme";
export const ORDER = ["auto", "light", "dark"] as const;

export type Theme = (typeof ORDER)[number];

function stored(): Theme {
  const value = document.documentElement.dataset.theme;
  return value === "light" || value === "dark" ? value : "auto"; // i18n-ignore
}

export const theme = $state({ current: stored() });

export function nextTheme() {
  setTheme(ORDER[(ORDER.indexOf(theme.current) + 1) % ORDER.length]!);
}

export function setTheme(next: Theme) {
  theme.current = next;
  if (next === "auto") delete document.documentElement.dataset.theme;
  else document.documentElement.dataset.theme = next;
  try {
    if (next === "auto") localStorage.removeItem(KEY);
    else localStorage.setItem(KEY, next);
  } catch {
    // Storage can be blocked. The choice then lasts until the page closes.
  }
}
