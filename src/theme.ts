// Colour tokens from DESIGN.md, Nature Fox dark. Components use these names, never raw colours.
export const natureFoxDark = {
  bg: "#14110E",
  surface: "#1E1A16",
  surface2: "#2A2420",
  text: "#F2ECE4",
  textMuted: "#A89E92",
  accent: "#F28C3A",
  accentText: "#14110E",
  border: "#3A322B",
} as const;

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
