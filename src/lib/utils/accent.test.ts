// Run with: bun src/lib/utils/accent.test.ts
import assert from "node:assert/strict";
import {
  ACCENT_PRESETS,
  accentTokens,
  contrast,
  DEFAULT_ACCENT,
  normalizeAccent,
} from "./accent";

assert.equal(normalizeAccent("#A3E635"), "#a3e635");
for (const bad of ["red", "#fff", "#12345g", "", null, undefined, 5])
  assert.equal(normalizeAccent(bad), null, String(bad));

assert.deepEqual(accentTokens(DEFAULT_ACCENT), {}, "lime is the stylesheet's");

// Every preset, the extremes, and a sweep of the color cube stay readable.
const colors = [
  ...ACCENT_PRESETS.map((p) => p.color).filter((c) => c !== DEFAULT_ACCENT),
  "#000000",
  "#ffffff",
  "#000080",
  "#ffff00",
];
const channel = [0, 51, 102, 153, 204, 255];
for (const r of channel)
  for (const g of channel)
    for (const b of channel)
      colors.push(
        `#${[r, g, b].map((c) => c.toString(16).padStart(2, "0")).join("")}`,
      );

for (const color of colors) {
  const t = accentTokens(color);
  const check = (a: string, b: string, min: number) => {
    const ratio = contrast(t[a], t[b]);
    assert.ok(ratio >= min, `${color}: ${a} on ${b} is ${ratio.toFixed(2)}`);
  };
  check("--dark-color-logo-primary", "--dark-color-background", 4.5);
  check("--light-color-logo-primary", "--light-color-background", 2.2);
  check("--color-background-ui", "--dark-color-background", 3);
  check("--color-background-ui", "--light-color-background", 1.9);
  for (const fill of [
    "--dark-color-logo-primary",
    "--light-color-logo-primary",
    "--color-background-ui",
  ])
    check("--color-on-accent", fill, 3);
}

console.log(`accent: ${colors.length} colors passed`);
