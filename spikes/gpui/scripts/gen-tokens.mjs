// Writes src/tokens.rs from @lievre/tokens' tokens.json, the schemes in schemes/ and the
// proposed tokens in proposed/tokens.json.
//
//   node scripts/gen-tokens.mjs           write src/tokens.rs
//   node scripts/gen-tokens.mjs --check   exit 1 when src/tokens.rs is stale
//
// Nothing is copied by hand: colors, sizes, weights, line heights, spacing, radii and density
// come from tokens.json; extra schemes (slate) come from schemes/*.json, the shape decided in
// docs/color-scheme.md (#74). The output has no gpui types, so the core stays renderer-free.
import { readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const root = join(here, '..');
const tokensPath = join(root, '../../packages/tokens/tokens.json');
const outPath = join(root, 'src/tokens.rs');

const tokens = JSON.parse(readFileSync(tokensPath, 'utf8'));
const MODES = ['paper', 'ink'];

const snake = (name) => name.replace(/-/g, '_');
const upper = (name) => snake(name).toUpperCase();

/** Colors of a mode, with var(--lv-x) aliases resolved inside the same mode. */
function resolveColors(values) {
  const out = {};
  const get = (name, seen = []) => {
    const value = values[name];
    if (value === undefined) throw new Error(`no color ${name}`);
    const alias = /^var\(--lv-(.+)\)$/.exec(value);
    if (!alias) return value;
    if (seen.includes(name)) throw new Error(`alias loop at ${name}`);
    return get(alias[1], [...seen, name]);
  };
  for (const name of Object.keys(values)) out[name] = get(name);
  return out;
}

function rgba(hex) {
  const m = /^#([0-9a-f]{6})([0-9a-f]{2})?$/i.exec(hex);
  if (!m) throw new Error(`not #rrggbb[aa]: ${hex}`);
  return `Color::rgba(0x${m[1].toLowerCase()}${(m[2] ?? 'ff').toLowerCase()})`;
}

// ---------------------------------------------------------------- colors

const tokenColorNames = Object.entries(tokens.paper)
  .filter(([, t]) => t.$type === 'color')
  .map(([name]) => name);
// Proposed tokens (diff colors) live in proposed/tokens.json until they move to tokens.css.
const proposed = JSON.parse(readFileSync(join(root, 'proposed/tokens.json'), 'utf8'));
const proposedNames = Object.keys(proposed.paper);
const colorNames = [...tokenColorNames, ...proposedNames];

const flat = (mode) => ({
  ...Object.fromEntries(
    tokenColorNames.map((name) => [name, (tokens[mode][name] ?? tokens.paper[name]).$value]),
  ),
  ...proposed[mode],
});

const schemes = [{ name: 'lievre', title: 'lievre', paper: flat('paper'), ink: flat('ink') }];
for (const file of readdirSync(join(root, 'schemes')).sort()) {
  if (!file.endsWith('.json')) continue;
  const scheme = JSON.parse(readFileSync(join(root, 'schemes', file), 'utf8'));
  for (const mode of MODES) {
    const missing = colorNames.filter((n) => !(n in scheme[mode]));
    const unknown = Object.keys(scheme[mode]).filter((n) => !colorNames.includes(n));
    // docs/color-scheme.md 1.3: fill what is missing from the default, ignore unknown names.
    // The proposed tokens are missing from every scheme for now, so only the others are reported.
    const reported = missing.filter((n) => !proposedNames.includes(n));
    if (reported.length) console.warn(`配色 ${scheme.name}：${reported.join('・')} を既定で補った`);
    if (unknown.length) console.warn(`配色 ${scheme.name}：${unknown.join('・')} は知らない名前`);
    for (const n of missing) scheme[mode][n] = flat(mode)[n];
  }
  schemes.push(scheme);
}

const palette = (values) =>
  [
    'Palette {',
    ...Object.entries(resolveColors(values))
      .filter(([name]) => colorNames.includes(name))
      .map(([name, hex]) => `        ${snake(name)}: ${rgba(hex)},`),
    '    }',
  ].join('\n');

// ---------------------------------------------------------------- the rest

const p = tokens.paper;
const value = (name) => p[name].$value;
const px = (v) => {
  const m = /^(-?[\d.]+)(px|rem)?$/.exec(v.trim());
  if (!m) throw new Error(`not a length: ${v}`);
  return Number(m[1]) * (m[2] === 'rem' ? 16 : 1);
};
const pair = (v) => {
  const parts = v.trim().split(/\s+/).map(px);
  return parts.length === 1 ? [parts[0], parts[0]] : parts;
};
const f = (n) => (Number.isInteger(n) ? `${n}.0` : String(n));
const family = (v) =>
  v
    .split(',')
    .map((s) => s.trim().replace(/^'|'$/g, ''))
    .map((s) => JSON.stringify(s))
    .join(', ');
const round = (v) => {
  const m = /^round\(([\d.]+)em, (\d+)px\)$/.exec(v);
  if (!m) throw new Error(`not round(Nem, Npx): ${v}`);
  return Number(m[1]);
};
const resolveLength = (v) => {
  const alias = /^var\(--lv-(.+)\)$/.exec(v);
  return alias ? px(value(alias[1])) : px(v);
};
const number = (v) => {
  const calc = /^calc\(([\d.]+) \/ ([\d.]+)\)$/.exec(v);
  return calc ? Number(calc[1]) / Number(calc[2]) : Number(v);
};

const byType = (type, prefix) =>
  Object.entries(p).filter(([name, t]) => t.$type === type && name.startsWith(prefix));

const lines = [];
const push = (s = '') => lines.push(s);

push(
  '// @generated by scripts/gen-tokens.mjs from packages/tokens/tokens.json, schemes/*.json and',
);
push('// proposed/tokens.json.');
push('// Do not edit; run `node scripts/gen-tokens.mjs`.');
push('#![allow(dead_code)]');
push();
push('use crate::core::color::Color;');
push();
push(
  `/// The ${tokenColorNames.length} color tokens of one theme (Paper or Ink), plus the proposed ones. Names are`,
);
push('/// tokens.json minus `--lv-`.');
push('#[derive(Clone, Copy, Debug, PartialEq)]');
push('pub struct Palette {');
for (const name of tokenColorNames) push(`    pub ${snake(name)}: Color,`);
push('    // Proposed (proposed/tokens.json), not in tokens.json yet.');
for (const name of proposedNames) push(`    pub ${snake(name)}: Color,`);
push('}');
push();
push('/// A color scheme: both themes of one set of colors (docs/color-scheme.md, #74).');
push('#[derive(Clone, Copy, Debug, PartialEq)]');
push('pub struct Scheme {');
push('    /// Name used in settings and file names (`[lievre] scheme = "slate"`).');
push("    pub name: &'static str,");
push('    /// Name shown in the UI.');
push("    pub title: &'static str,");
push('    pub paper: Palette,');
push('    pub ink: Palette,');
push('}');
push();
for (const s of schemes) {
  push(`pub const ${upper(s.name)}: Scheme = Scheme {`);
  push(`    name: ${JSON.stringify(s.name)},`);
  push(`    title: ${JSON.stringify(s.title)},`);
  for (const mode of MODES) push(`    ${mode}: ${palette(s[mode])},`);
  push('};');
  push();
}
push('/// Every built-in scheme; the first is the default.');
push(`pub const SCHEMES: &[Scheme] = &[${schemes.map((s) => upper(s.name)).join(', ')}];`);
push();
push('/// Color token names in tokens.json order, then the proposed ones.');
push(`pub const COLOR_NAMES: &[&str] = &[${colorNames.map((n) => JSON.stringify(n)).join(', ')}];`);
push('/// The proposed color tokens (proposed/tokens.json).');
push(
  `pub const PROPOSED_NAMES: &[&str] = &[${proposedNames.map((n) => JSON.stringify(n)).join(', ')}];`,
);
push();
push('impl Palette {');
push('    /// Looks a color up by its token name (`"surface-sunken"`).');
push('    pub fn get(&self, name: &str) -> Option<Color> {');
push('        Some(match name {');
for (const name of colorNames) push(`            ${JSON.stringify(name)} => self.${snake(name)},`);
push('            _ => return None,');
push('        })');
push('    }');
push('}');
push();
push('/// Font family stacks, in CSS order. GPUI takes the first as the family and the rest as');
push('/// fallbacks; CSS generic names (system-ui, monospace) are left for the platform.');
push('pub mod font {');
push(`    pub const SANS: &[&str] = &[${family(value('font-sans'))}];`);
push(`    pub const MONO: &[&str] = &[${family(value('font-mono'))}];`);
push('}');
push();
push('/// Font sizes in px (1rem = 16px).');
push('pub mod text {');
for (const [name, t] of byType('dimension', 'text-'))
  push(
    `    pub const ${upper(name.slice(5)).replace(/^(\d)(XL)$/, 'XL$1')}: f32 = ${f(px(t.$value))};`,
  );
push('}');
push();
push('/// Font weights.');
push('pub mod weight {');
for (const [name, t] of byType('fontWeight', 'weight-'))
  push(`    pub const ${upper(name.slice(7))}: u16 = ${t.$value};`);
push('}');
push();
push('/// Line heights as a factor of the font size, rounded to the 4px grid by core::line.');
push('pub mod line {');
push(`    /// --lv-line-tight: ${value('line-tight')}`);
push(`    pub const TIGHT: f32 = ${f(round(value('line-tight')))};`);
push(`    /// --lv-line-body: ${value('line-body')}`);
push(`    pub const BODY: f32 = ${f(round(value('line-body')))};`);
push(`    pub const LEADING_TIGHT: f32 = ${f(number(value('leading-tight')))};`);
push(`    pub const LEADING_BODY: f32 = ${f(number(value('leading-body')))};`);
push('    /// Letter spacing of headings, in em.');
push(`    pub const TRACKING_HEADING: f32 = ${f(parseFloat(value('tracking-heading')))};`);
push('    /// The grid every line box snaps to.');
push('    pub const GRID: f32 = 4.0;');
push('}');
push();
push('/// Spacing in px.');
push('pub mod space {');
for (const [name, t] of byType('dimension', 'space-'))
  push(`    pub const S${name.slice(6)}: f32 = ${f(px(t.$value))};`);
push('}');
push();
push('/// Corner radii in px.');
push('pub mod radius {');
for (const [name, t] of byType('dimension', 'radius-'))
  push(`    pub const ${upper(name.slice(7))}: f32 = ${f(px(t.$value))};`);
push('}');
push();
const density = (src) => {
  const get = (n) => (src[n] ?? p[n]).$value;
  const [cpY, cpX] = pair(get('control-padding'));
  const [ipY, ipX] = pair(get('input-padding'));
  const [cellY, cellX] = pair(get('cell-padding'));
  return [
    'Density {',
    `    control_height: ${f(px(get('control-height')))},`,
    `    control_padding: [${f(cpY)}, ${f(cpX)}],`,
    `    input_padding: [${f(ipY)}, ${f(ipX)}],`,
    `    panel_padding: ${f(px(get('panel-padding')))},`,
    `    stack_gap: ${f(px(get('stack-gap')))},`,
    `    cell_padding: [${f(cellY)}, ${f(cellX)}],`,
    '}',
  ].join('\n');
};
push('/// Sizes that change with density. Pairs are [vertical, horizontal] in px.');
push('#[derive(Clone, Copy, Debug, PartialEq)]');
push('pub struct Density {');
for (const field of [
  'control_height: f32',
  'control_padding: [f32; 2]',
  'input_padding: [f32; 2]',
  'panel_padding: f32',
  'stack_gap: f32',
  'cell_padding: [f32; 2]',
])
  push(`    pub ${field},`);
push('}');
push(`pub const COMFORTABLE: Density = ${density({})};`);
push(`pub const COMPACT: Density = ${density(tokens.compact)};`);
push();
push('/// Body text size and leading per typography setting.');
push('#[derive(Clone, Copy, Debug, PartialEq)]');
push('pub struct Typography {');
push('    pub body: f32,');
push('    pub leading_body: f32,');
push('}');
push(
  `pub const STANDARD: Typography = Typography { body: ${f(resolveLength(value('body')))}, leading_body: ${f(number(value('leading-body')))} };`,
);
push(
  `pub const INTERFACE: Typography = Typography { body: ${f(resolveLength(tokens.interface.body.$value))}, leading_body: ${f(number(tokens.interface['leading-body'].$value))} };`,
);
push();
push('/// Motion.');
push('pub mod motion {');
push(`    pub const DURATION_MS: u64 = ${parseInt(value('motion'), 10)};`);
const ease = /cubic-bezier\(([^)]+)\)/.exec(value('ease'))[1].split(',').map(Number);
push(`    pub const EASE: [f32; 4] = [${ease.map(f).join(', ')}];`);
push('}');

const out = lines.join('\n') + '\n';
if (process.argv.includes('--check')) {
  let current = '';
  try {
    current = readFileSync(outPath, 'utf8');
  } catch {}
  if (current !== out) {
    console.error(
      'src/tokens.rs が tokens.json と合っていない。node scripts/gen-tokens.mjs で書き出す',
    );
    process.exit(1);
  }
  console.log('src/tokens.rs は最新');
} else {
  writeFileSync(outPath, out);
  console.log(`wrote ${outPath.slice(root.length + 1)} (${schemes.map((s) => s.name).join(', ')})`);
}
