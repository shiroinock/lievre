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

/** The color token names, in tokens.json order. */
export const NAMES = Object.keys(LIEVRE.paper);
// Only overlay may be translucent: the rules measure the six opaque digits of a text color.
const TRANSLUCENT = new Set(['overlay']);
const OPAQUE = /^#[0-9a-f]{6}$/i;
const NAME = /^[a-z][a-z0-9-]*$/;
const isTable = (v) => typeof v === 'object' && v !== null && !Array.isArray(v);
const shown = (v) => (v === undefined ? 'なし' : JSON.stringify(v));

/**
 * Reads a scheme file's parsed JSON the way the apps do (docs/color-scheme.md 1.3): `errors` are
 * shape errors (the scheme is not used); otherwise `scheme` has every color, those left out filled
 * from the default, and `warnings` say what was filled and which names were ignored. lievre-gpui's
 * core::schemes gives the same lines (fixtures/shape/expected.json).
 *
 * `proposed` names colors a renderer has before they are in tokens.css (lievre-gpui's
 * proposed/tokens.json): they are read and checked like the others, but not filled or reported
 * when left out, the same as lievre-gpui does.
 */
export function readScheme(json, { proposed = [] } = {}) {
  const known = [...NAMES, ...proposed.filter((n) => !NAMES.includes(n))];
  if (!isTable(json)) return { errors: ['配色の JSON が表でない'], warnings: [] };
  const errors = [];
  const warnings = [];
  if (typeof json.name !== 'string' || !NAME.test(json.name))
    errors.push(`name ${shown(json.name)} は英小文字と - の名前でない`);
  if (json.lievre !== 1) errors.push(`lievre ${shown(json.lievre)} は 1 でない`);
  if (json.title !== undefined && typeof json.title !== 'string')
    errors.push(`title ${shown(json.title)} は文字列でない`);
  const filled = new Set();
  const unknown = new Set();
  const scheme = { name: json.name, title: json.title ?? json.name };
  for (const mode of MODES) {
    const given = json[mode];
    if (!isTable(given)) {
      errors.push(`${mode} ${given === undefined ? 'がない' : 'が表でない'}`);
      continue;
    }
    for (const name of Object.keys(given)) if (!known.includes(name)) unknown.add(name);
    const set = {};
    for (const name of known) {
      if (!(name in given)) {
        if (!NAMES.includes(name)) continue;
        filled.add(name);
        set[name] = LIEVRE[mode][name];
        continue;
      }
      const value = given[name];
      if (typeof value !== 'string') {
        errors.push(`${mode} ${name} の値 ${shown(value)} は文字列でない`);
        continue;
      }
      const alias = ALIAS.exec(value)?.[1];
      if (alias !== undefined && !known.includes(alias))
        errors.push(`${mode} ${name} の別名の先 ${alias} は lievre のトークンにない`);
      else if (alias === undefined && !(TRANSLUCENT.has(name) ? HEX : OPAQUE).test(value))
        errors.push(
          `${mode} ${name} の値 ${value} は ${TRANSLUCENT.has(name) ? '#rrggbb・#rrggbbaa' : '#rrggbb'}・var(--lv-…) のどれでもない`,
        );
      set[name] = value;
    }
    // Where each alias ends, once every name has a value: a loop, or a solid color that ends on a
    // translucent one (text pointing at overlay), is an error.
    for (const name of known) {
      const alias = ALIAS.exec(set[name] ?? '')?.[1];
      if (alias === undefined || !known.includes(alias)) continue;
      const chain = [name];
      let end = set[name];
      for (let next = alias; next !== undefined; next = ALIAS.exec(end)?.[1]) {
        if (chain.includes(next) || !known.includes(next)) break;
        chain.push(next);
        end = set[next] ?? '';
      }
      const last = ALIAS.exec(end)?.[1];
      if (last !== undefined && chain.includes(last)) {
        errors.push(`${mode} ${[...chain, last].join(' → ')} が輪になっている`);
        continue;
      }
      // An alias to a bad value or an unknown name is already an error at that name.
      if (!HEX.test(end)) continue;
      if (!TRANSLUCENT.has(name) && !OPAQUE.test(end))
        errors.push(
          `${mode} ${name} の別名の先 ${alias} は透明度つきの ${end}。透明度つきは overlay だけ`,
        );
    }
    scheme[mode] = set;
  }
  if (filled.size)
    warnings.push(
      `配色 ${json.name}：${NAMES.filter((n) => filled.has(n)).join('・')} を既定で補った`,
    );
  if (unknown.size)
    warnings.push(`配色 ${json.name}：${[...unknown].sort().join('・')} は知らない名前`);
  return errors.length ? { errors: [...new Set(errors)], warnings } : { scheme, errors, warnings };
}

/**
 * The one line an app prints when it does not use a scheme (docs/color-scheme.md 2.2):
 * `配色 slate を使わない：paper on-accent / accent 4.04 < 4.5 ほか 3 件`.
 */
export function refusal(name, reasons) {
  const more = reasons.length > 1 ? ` ほか ${reasons.length - 1} 件` : '';
  return `配色 ${name} を使わない：${reasons[0]}${more}`;
}
