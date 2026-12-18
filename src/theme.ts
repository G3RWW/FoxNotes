// Colour tokens from DESIGN.md: two themes, each dark and light. Components use these names,
// never raw colours.
const natureFoxDark = {
  bg: "#14110E",
  surface: "#1E1A16",
  surface2: "#2A2420",
  text: "#F2ECE4",
  textMuted: "#A89E92",
  accent: "#F28C3A",
  accentText: "#14110E",
  border: "#3A322B",
};

export const themes = {
  "nature-dark": { name: "Nature Fox, dark", tokens: natureFoxDark },
  "nature-light": {
    name: "Nature Fox, light",
    tokens: {
      bg: "#FBF7F1",
      surface: "#FFFFFF",
      surface2: "#F1EAE0",
      text: "#1E1A16",
      textMuted: "#6B6259",
      accent: "#A84E0E",
      accentText: "#FFFFFF",
      border: "#E0D6C8",
    },
  },
  "space-dark": {
    name: "Space Fox, dark",
    tokens: {
      bg: "#0E0B17",
      surface: "#17132A",
      surface2: "#231D3B",
      text: "#ECE9F5",
      textMuted: "#9A94AD",
      accent: "#A98BFF",
      accentText: "#0E0B17",
      border: "#332B4D",
    },
  },
  "space-light": {
    name: "Space Fox, light",
    tokens: {
      bg: "#F7F5FC",
      surface: "#FFFFFF",
      surface2: "#ECE8F6",
      text: "#1B1726",
      textMuted: "#6A6480",
      accent: "#5B34C9",
      accentText: "#FFFFFF",
      border: "#D9D3E8",
    },
  },
} satisfies Record<string, { name: string; tokens: typeof natureFoxDark }>;

export type ThemeId = keyof typeof themes;
const KEY = "foxnotes.theme";

/** This device's chosen look (DESIGN.md: each device keeps its own), Nature Fox dark by default. */
export function savedTheme(): ThemeId {
  const id = localStorage.getItem(KEY);
  return id && id in themes ? (id as ThemeId) : "nature-dark";
}

/** Switch the whole app to a look and remember it on this device. */
export function applyTheme(id: ThemeId) {
  document.documentElement.style.cssText = tokensToCss(themes[id].tokens);
  document.documentElement.style.colorScheme = id.endsWith("light") ? "light" : "dark";
  localStorage.setItem(KEY, id);
}

export function tokensToCss(tokens: Record<string, string>): string {
  const names: Record<string, string> = {
    bg: "--bg",
    surface: "--surface",
    surface2: "--surface-2",
    text: "--text",
    textMuted: "--text-muted",
    accent: "--accent",
    accentText: "--accent-text",
    border: "--border",
  };
  return Object.entries(tokens)
    .map(([key, value]) => `${names[key]}: ${value};`)
    .join(" ");
}
