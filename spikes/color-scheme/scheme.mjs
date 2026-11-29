#!/usr/bin/env node
// A prototype of the colour scheme tool. Not part of any package; see README.md.
//   node scheme.mjs check <scheme.json>...    every rule, both modes; exit 1 on a failure
//   node scheme.mjs suggest <scheme.json>     values that would pass (never written back)
//   node scheme.mjs generate <seed.json>      a full scheme from a few seeds, on stdout
//   node scheme.mjs table <scheme.json>...    the contrast of each rule, as a Markdown table
//   node scheme.mjs css <scheme.json>         the scheme as a CSS layer for @lievre/react
import { readFileSync } from 'node:fs';
import { basename } from 'node:path';
import { pathToFileURL } from 'node:url';
import { fromOklch, ratio, toOklch } from './color.mjs';
import { RULES } from './rules.mjs';

const MODES = ['paper', 'ink'];
const read = (file) => JSON.parse(readFileSync(file, 'utf8'));
const tokens = read(new URL('../../packages/tokens/tokens.json', import.meta.url));
const colours = (scope) =>
  Object.fromEntries(
    Object.entries(scope)
      .filter(([, v]) => v.$type === 'color')
      .map(([k, v]) => [k, v.$value]),
  );
/** The default scheme, read from tokens.json (Ink only lists what it changes). */
export const LIEVRE = {
  name: 'lievre',
  lievre: 1,
  paper: colours(tokens.paper),
  ink: { ...colours(tokens.paper), ...colours(tokens.ink) },
};
export const NAMES = Object.keys(LIEVRE.paper);

const ALIAS = /^var\(--lv-([a-z0-9-]+)\)$/;
// Only overlay may be translucent: the ratios below read the six opaque digits, so a translucent
// text colour would pass while the ground shows through it.
const TRANSLUCENT = new Set(['overlay']);
const OPAQUE = /^#[0-9a-f]{6}$/i;
const WITH_ALPHA = /^#[0-9a-f]{6}([0-9a-f]{2})?$/i;

export function resolve(set, key, seen = []) {
  const value = set[key];
  if (value === undefined) throw new Error(`${key} がない`);
  const alias = ALIAS.exec(value);
  if (!alias) return value;
  if (seen.includes(key)) throw new Error(`${[...seen, key].join(' → ')} が輪になっている`);
  return resolve(set, alias[1], [...seen, key]);
}

/** Shape errors first (the schema's rules, plus where each alias points), then the rules. */
export function check(scheme) {
  const shape = [];
  if (typeof scheme.name !== 'string' || !/^[a-z][a-z0-9-]*$/.test(scheme.name)) shape.push(`name ${scheme.name} は英小文字と - の名前でない`);
  if (scheme.lievre !== 1) shape.push(`lievre ${scheme.lievre} は 1 でない`);
  for (const mode of MODES) {
    const set = scheme[mode] ?? {};
    for (const name of NAMES) if (!(name in set)) shape.push(`${mode} ${name} がない`);
    for (const [name, value] of Object.entries(set)) {
      if (!NAMES.includes(name)) { shape.push(`${mode} ${name} は lievre のトークンにない`); continue; }
      const alias = ALIAS.exec(value)?.[1];
      if (alias !== undefined) {
        if (!NAMES.includes(alias)) shape.push(`${mode} ${name} の別名の先 ${alias} は lievre のトークンにない`);
        else {
          // An alias may not lead a solid token to a translucent one (text pointing at overlay).
          let end;
          try { end = resolve(set, name); } catch (e) { shape.push(`${mode} ${e.message}`); continue; }
          if (!TRANSLUCENT.has(name) && !OPAQUE.test(end) && (WITH_ALPHA.test(end)))
            shape.push(`${mode} ${name} の別名の先 ${alias} は透明度つきの ${end}。透明度つきは overlay だけ`);
        }
      } else if (!(TRANSLUCENT.has(name) ? WITH_ALPHA : OPAQUE).test(value))
        shape.push(`${mode} ${name} の値 ${value} は ${TRANSLUCENT.has(name) ? '#rrggbb・#rrggbbaa' : '#rrggbb'}・var(--lv-…) のどれでもない`);
    }
  }
  // A missing alias target is reported once, as missing.
  if (shape.length) return { shape: [...new Set(shape)], results: [] };
  const results = [];
  for (const mode of MODES)
    for (const r of RULES) {
      if (r.modes && !r.modes.includes(mode)) continue;
      const value = ratio(resolve(scheme[mode], r.fg), resolve(scheme[mode], r.bg));
      const ok = r.max !== undefined ? value <= r.max : r.above ? value > r.min : value >= r.min;
      results.push({ mode, ...r, value, ok });
    }
  return { shape, results };
}

// Grounds stay put too (1.4 step 3), so a failing badge moves the status colour, not the card.
const FIXED = new Set(['bg', 'surface', 'surface-raised', 'surface-sunken', 'on-accent', 'on-frame', 'frame-selected', 'on-danger']);
/**
 * Moves one side of each failing pair in OKLCH lightness, keeping hue and chroma, until every rule
 * passes. The side that moves is the foreground, unless it is pinned (white, or a frame's light
 * marks).
 */
export function suggest(scheme, rounds = 400) {
  const next = structuredClone(scheme);
  // A scheme with shape errors has no pairs to fix; say so instead of returning nothing.
  const { shape } = check(next);
  if (shape.length) return { next, shape };
  for (let i = 0; i < rounds; i++) {
    // Pairs that must stay close go first: moving them changes what the others are measured on.
    const failing = check(next).results.filter((r) => !r.ok);
    const bad = failing.find((r) => r.max !== undefined) ?? failing[0];
    if (!bad) break;
    const set = next[bad.mode];
    // An alias moves the token it points at (focus moves the accent).
    const target = (k) => ALIAS.exec(set[k])?.[1] ?? k;
    const [fg, bg] = [target(bad.fg), target(bad.bg)];
    const key = FIXED.has(fg) ? bg : fg;
    const other = key === fg ? bg : fg;
    const [L, C, H] = toOklch(resolve(set, key));
    // Away from the other side for a minimum, toward it for a maximum.
    const away = (L >= toOklch(resolve(set, other))[0] ? 0.005 : -0.005) * (bad.max === undefined ? 1 : -1);
    if (L + away < 0 || L + away > 1) return { next, stuck: bad };
    set[key] = fromOklch(L + away, C, H);
  }
  // Out of rounds (dark steps can round to the same #rrggbb): what is still failing is stuck.
  const left = check(next).results.find((r) => !r.ok);
  if (left) return { next, stuck: left };
  const changed = [];
  for (const mode of MODES)
    for (const k of NAMES) if (next[mode][k] !== scheme[mode][k]) changed.push({ mode, k, from: scheme[mode][k], to: next[mode][k] });
  return { next, changed };
}

const NEUTRAL = ['bg', 'surface', 'surface-raised', 'surface-sunken', 'text', 'muted', 'subtle', 'border', 'border-strong', 'skeleton', 'overlay'];
const ACCENT = ['accent', 'accent-hover', 'accent-soft', 'on-accent', 'selected'];
const FRAME = ['frame', 'frame-hover', 'frame-inset', 'frame-line', 'on-frame', 'frame-muted', 'frame-selected', 'on-frame-selected'];
/**
 * Seeds to a full scheme. Each token keeps the default's OKLCH lightness, so its contrast with the
 * others stays close to the default's; hue comes from its role's seed, and chroma is the seed's,
 * scaled by how much of its role's reference chroma the token had in the default (paper text for
 * the neutrals, each mode's accent for the accent). Status colours stay as they are. Then
 * suggest() closes whatever gap is left.
 */
export function generate(seed) {
  const refNeutral = toOklch(LIEVRE.paper.text)[1];
  const role = (k) =>
    NEUTRAL.includes(k) ? 'neutral' : ACCENT.includes(k) ? 'accent' : FRAME.includes(k) ? (seed.frame === 'neutral' ? 'neutral' : 'accent') : 'keep';
  const out = { $schema: '../color-scheme.schema.json', name: seed.name, title: seed.title, lievre: 1, seed: seed, paper: {}, ink: {} };
  for (const mode of MODES) {
    const refAccent = toOklch(LIEVRE[mode].accent)[1];
    for (const [k, v] of Object.entries(LIEVRE[mode])) {
      const r = role(k);
      if (r === 'keep' || v.startsWith('var(')) { out[mode][k] = v; continue; }
      const [L, C] = toOklch(v.slice(0, 7));
      const s = r === 'neutral' ? seed.neutral : seed.accent[mode];
      const c = (C / (r === 'neutral' ? refNeutral : refAccent)) * s.chroma;
      out[mode][k] = fromOklch(L, c, s.hue) + v.slice(7);
    }
  }
  const { next, changed, stuck, shape } = suggest(out);
  if (shape) throw new Error(shape.join('\n'));
  if (stuck) throw new Error(`直せない：${stuck.mode} ${stuck.fg} / ${stuck.bg}`);
  return { scheme: next, nudged: changed };
}

function table(schemes) {
  const cols = schemes.flatMap((s) => MODES.map((m) => `${s.name} ${m === 'paper' ? 'Paper' : 'Ink'}`));
  const rows = new Map();
  schemes.forEach((s, i) => {
    for (const r of check(s).results) {
      const limit = r.max !== undefined ? `≤${r.max}` : `${r.above ? '>' : ''}${r.min}`;
      const key = `${r.rule}|${r.fg}|${limit}`;
      const row = rows.get(key) ?? { r, limit, bgs: new Set(), v: [] };
      row.bgs.add(r.bg);
      const at = i * 2 + MODES.indexOf(r.mode);
      // The worst case: the lowest ratio for a minimum, the highest for a maximum.
      row.v[at] = r.max !== undefined ? Math.max(row.v[at] ?? 0, r.value) : Math.min(row.v[at] ?? Infinity, r.value);
      rows.set(key, row);
    }
  });
  const lines = [`| 決まり | 文字・印 | 地 | 限り | ${cols.join(' | ')} |`, `| --- | --- | --- | ---: | ${cols.map(() => '---:').join(' | ')} |`];
  for (const { r, limit, bgs, v } of rows.values())
    lines.push(`| ${r.rule} | \`${r.fg}\` | ${[...bgs].map((b) => `\`${b}\``).join('・')} | ${limit} | ${cols.map((_, i) => (v[i] === undefined ? '—' : v[i].toFixed(2))).join(' | ')} |`);
  return lines.join('\n');
}

function css(scheme) {
  // Both sides list every token: a side that listed only its differences would tie with the default
  // .lievre[data-theme='ink'] (same specificity, same layer), and the load order would pick.
  const body = (set) => Object.entries(set).map(([k, v]) => `    --lv-${k}: ${v};`).join('\n');
  const sel = `.lievre[data-scheme='${scheme.name}']`;
  return `@layer lievre.tokens {\n  ${sel} {\n${body(scheme.paper)}\n  }\n  ${sel}[data-theme='ink'] {\n${body(scheme.ink)}\n  }\n}\n`;
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const [command, ...files] = process.argv.slice(2);
  if (command === 'check') {
    let failed = false;
    for (const file of files) {
      const scheme = file === 'lievre' ? LIEVRE : read(file);
      const { shape, results } = check(scheme);
      const bad = results.filter((r) => !r.ok);
      const name = scheme.name ?? basename(file, '.json');
      if (shape.length || bad.length) {
        failed = true;
        console.log(`${name} ✗ ${shape.length ? '形' : `${bad.length}/${results.length}`}`);
        for (const s of shape) console.log(`  ${s}`);
        for (const r of bad) console.log(`  ${r.mode} ${r.fg} / ${r.bg} ${r.value.toFixed(2)} ${r.max !== undefined ? `> ${r.max}` : `< ${r.min}`}（${r.rule}）`);
      } else console.log(`${name} ✓ ${results.length}`);
    }
    process.exit(failed ? 1 : 0);
  } else if (command === 'suggest') {
    const scheme = read(files[0]);
    const { changed, stuck, shape } = suggest(scheme);
    if (shape) {
      console.log(`${scheme.name ?? basename(files[0], '.json')} ✗ 形`);
      for (const line of shape) console.log(`  ${line}`);
      process.exit(1);
    }
    if (stuck) console.log(`直せない：${stuck.mode} ${stuck.fg} / ${stuck.bg}`);
    for (const c of changed ?? []) console.log(`${c.mode} ${c.k} ${c.from} → ${c.to}`);
  } else if (command === 'generate') {
    const { scheme, nudged } = generate(read(files[0]));
    if (nudged.length) console.error(`直した：${nudged.map((c) => `${c.mode} ${c.k}`).join('、')}`);
    console.log(JSON.stringify(scheme, null, 2));
  } else if (command === 'table') {
    console.log(table(files.map((f) => (f === 'lievre' ? LIEVRE : read(f)))));
  } else if (command === 'css') {
    process.stdout.write(css(read(files[0])));
  } else {
    console.error('使い方：node scheme.mjs check|suggest|generate|table|css <file>');
    process.exit(2);
  }
}
