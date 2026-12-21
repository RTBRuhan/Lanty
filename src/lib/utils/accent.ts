/**
 * Turns one color the user picks into the palette tokens that depend on it,
 * for both the light and the dark theme. Any color must stay usable, so shades
 * are moved lighter or darker until they stand out from the background.
 */

export const DEFAULT_ACCENT = "#a3e635";

/** `id` names the label under `theme.accent.presets`. */
export const ACCENT_PRESETS = [
  { id: "lime", color: DEFAULT_ACCENT },
  { id: "mint", color: "#34d399" },
  { id: "sky", color: "#38bdf8" },
  { id: "indigo", color: "#818cf8" },
  { id: "violet", color: "#c084fc" },
  { id: "pink", color: "#f472b6" },
  { id: "orange", color: "#fb923c" },
  { id: "silver", color: "#d4d4d8" },
] as const;

type Rgb = [number, number, number];
type Hsl = [number, number, number];

const HEX = /^#[0-9a-f]{6}$/i;

/** The color as lowercase `#rrggbb`, or `null` if it isn't one. */
export const normalizeAccent = (value: unknown): string | null =>
  typeof value === "string" && HEX.test(value) ? value.toLowerCase() : null;

const toRgb = (hex: string): Rgb => [
  parseInt(hex.slice(1, 3), 16),
  parseInt(hex.slice(3, 5), 16),
  parseInt(hex.slice(5, 7), 16),
];

const toHsl = (hex: string): Hsl => {
  const [r, g, b] = toRgb(hex).map((c) => c / 255);
  const max = Math.max(r, g, b);
  const min = Math.min(r, g, b);
  const d = max - min;
  const l = (max + min) / 2;
  if (d === 0) return [0, 0, l];
  const s = d / (1 - Math.abs(2 * l - 1));
  const h =
    max === r
      ? ((g - b) / d + 6) % 6
      : max === g
        ? (b - r) / d + 2
        : (r - g) / d + 4;
  return [h * 60, s, l];
};

const fromHsl = ([h, s, l]: Hsl): string => {
  const a = s * Math.min(l, 1 - l);
  const channel = (n: number) => {
    const k = (n + h / 30) % 12;
    const c = l - a * Math.max(-1, Math.min(k - 3, 9 - k, 1));
    return Math.round(c * 255)
      .toString(16)
      .padStart(2, "0");
  };
  return `#${channel(0)}${channel(8)}${channel(4)}`;
};

const luminance = (hex: string): number => {
  const [r, g, b] = toRgb(hex).map((c) => {
    const v = c / 255;
    return v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
};

/** WCAG contrast ratio, from 1 (same) to 21 (black on white). */
export const contrast = (a: string, b: string): number => {
  const [hi, lo] = [luminance(a), luminance(b)].sort((x, y) => y - x);
  return (hi + 0.05) / (lo + 0.05);
};

/** Steps the lightness of `hex` until it reaches `ratio` against `background`. */
const standOut = (
  hex: string,
  background: string,
  ratio: number,
  step: number,
): string => {
  const [h, s, l] = toHsl(hex);
  let shade = hex;
  for (
    let next = l;
    contrast(shade, background) < ratio && next >= 0 && next <= 1;
    next += step
  ) {
    shade = fromHsl([h, s, next]);
  }
  return shade;
};

/** The CSS variables to set for `accent`; empty for the built-in lime. */
export const accentTokens = (accent: string): Record<string, string> => {
  if (accent === DEFAULT_ACCENT) return {};
  const [h, s] = toHsl(accent);

  // The same faint tint the lime palette's surfaces have.
  const darkBackground = fromHsl([h, s * 0.18, 0.094]);
  const lightBackground = fromHsl([h, s * 0.5, 0.975]);

  const onDark = standOut(accent, darkBackground, 4.5, 0.02);
  const onLight = standOut(accent, lightBackground, 2.2, -0.02);
  // One fill for both themes.
  const fill = standOut(onLight, darkBackground, 3, 0.02);

  // Text on any of the three; whichever is readable on the worst of them.
  const ink = fromHsl([h, s * 0.5, 0.08]);
  const worst = (text: string) =>
    Math.min(...[onDark, onLight, fill].map((c) => contrast(text, c)));
  const onAccent = worst(ink) >= worst("#ffffff") ? ink : "#ffffff";

  return {
    "--dark-color-background": darkBackground,
    "--light-color-background": lightBackground,
    "--dark-color-logo-primary": onDark,
    "--light-color-logo-primary": onLight,
    "--light-color-logo-stroke": fromHsl([h, s * 0.55, 0.11]),
    "--color-background-ui": fill,
    "--color-on-accent": onAccent,
  };
};
