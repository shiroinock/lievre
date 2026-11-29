// Checks a color scheme against contrast-rules.json (docs/color-scheme.md 2.1). The GPUI crate
// reads the same rules (written into packages/gpui/src/tokens.rs by `pnpm run tokens`), and both
// sides run the samples in fixtures/contrast/ and compare with fixtures/contrast/expected.json.
import { readFileSync } from 'node:fs';

const read = (name) => JSON.parse(readFileSync(new URL(name, import.meta.url), 'utf8'));

/** The pairs and their limits, in file order. */
export const RULES = read('./contrast-rules.json').rules;
export const MODES = ['paper', 'ink'];

const tokens = read('./tokens.json');
const colors = (scope) =>
  Object.fromEntries(
    Object.entries(scope)
      .filter(([, t]) => t.$type === 'color')
      .map(([name, t]) => [name, t.$value]),
  );
/** The default scheme, from tokens.json (Ink lists only what it changes, so Paper fills it). */
export const LIEVRE = {
  name: 'lievre',
  title: 'lievre',
  lievre: 1,
  paper: colors(tokens.paper),
  ink: { ...colors(tokens.paper), ...colors(tokens.ink) },
};

const ALIAS = /^var\(--lv-([a-z0-9-]+)\)$/;

const HEX = /^#[0-9a-f]{6}([0-9a-f]{2})?$/i;

/** The color of `name` in one theme, following var(--lv-…) aliases. */
export function resolve(set, name, seen = []) {
  const value = set[name];
  if (value === undefined) throw new Error(`${name} がない`);
  const alias = ALIAS.exec(value);
  if (!alias) {
    if (!HEX.test(value)) throw new Error(`${name} の値 ${value} は #rrggbb・#rrggbbaa でない`);
    return value;
  }
  if (seen.includes(name)) throw new Error(`${[...seen, name].join(' → ')} が輪になっている`);
  return resolve(set, alias[1], [...seen, name]);
}

const bytes = (hex) =>
  [1, 3, 5, 7].map((i) => (i < hex.length ? parseInt(hex.slice(i, i + 2), 16) : 255));
/** A translucent `#rrggbbaa` painted over an opaque `below`, as lievre-gpui's `Color::over`. */
export function over(hex, below) {
  const [r, g, b, a] = bytes(hex);
  if (a === 255) return hex.slice(0, 7);
  const alpha = a / 255;
  const under = bytes(below);
  return (
    '#' +
    [r, g, b]
      .map((v, i) => Math.round(v * alpha + under[i] * (1 - alpha)))
      .map((v) => v.toString(16).padStart(2, '0'))
      .join('')
  );
}
/** WCAG 2.x relative luminance of `#rrggbb` (an alpha byte is ignored). */
export function luminance(hex) {
  const [r, g, b] = bytes(hex)
    .slice(0, 3)
    .map((v) => v / 255)
    .map((c) => (c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4));
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}
/** WCAG 2.x contrast ratio. A translucent `fg` is first painted over `bg`, as in lievre-gpui. */
export function ratio(fg, bg) {
  const [lo, hi] = [luminance(over(fg, bg)), luminance(bg)].sort((x, y) => x - y);
  return (hi + 0.05) / (lo + 0.05);
}

/** Whether a measured ratio keeps the rule's limit. */
export function passes(rule, value) {
  if (rule.max !== undefined) return value <= rule.max;
  if (rule.above !== undefined) return value > rule.above;
  return value >= rule.min;
}

/**
 * `paper on-accent / accent 4.04 < 4.5`: the line both sides print for a failed pair, and what
 * expected.json lists. The ratio has two decimals.
 */
export function failureLine({ mode, fg, bg, value, ...rule }) {
  const [op, limit] =
    rule.max !== undefined
      ? ['>', rule.max]
      : rule.above !== undefined
        ? ['≤', rule.above]
        : ['<', rule.min];
  return `${mode} ${fg} / ${bg} ${value.toFixed(2)} ${op} ${limit}`;
}

/**
 * Every rule in both themes, colors left out filled from the default: `{ mode, fg, bg, min|above|max,
 * rule, value, ok }`, Paper first.
 */
export function measure(scheme) {
  const results = [];
  for (const mode of MODES) {
    // docs/color-scheme.md 1.3 b: a color the scheme leaves out is the default's, as in GPUI.
    const set = { ...LIEVRE[mode], ...scheme[mode] };
    for (const rule of RULES) {
      if (rule.modes && !rule.modes.includes(mode)) continue;
      const value = ratio(resolve(set, rule.fg), resolve(set, rule.bg));
      results.push({ mode, ...rule, value, ok: passes(rule, value) });
    }
  }
  return results;
}

/** The number of pairs measured and the failed ones, as `failureLine` lines with the rule. */
export function checkScheme(scheme) {
  const results = measure(scheme);
  const failed = results.filter((r) => !r.ok);
  return {
    total: results.length,
    failures: failed.map((r) => ({ line: failureLine(r), rule: r.rule })),
  };
}
