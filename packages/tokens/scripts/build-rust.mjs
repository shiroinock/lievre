// Writes the Rust side of the tokens (packages/gpui/src/tokens.rs) from tokens.json, for lievre-gpui.
// build-tokens.mjs calls it, so `pnpm run tokens` writes tokens.json and tokens.rs together, and
// test/tokens.test.mjs fails when tokens.rs is stale.
//
// Nothing is copied by hand: colors, sizes, weights, line heights, spacing, radii and density
// come from tokens.json; extra schemes (slate) come from @lievre/tokens' schemes/*.json, the shape
// decided in docs/color-scheme.md (#74); proposed tokens from packages/gpui/proposed/tokens.json;
// the contrast rules from contrast-rules.json, with the samples of fixtures/contrast/ for the tests
// that hold the TypeScript and Rust checks to the same answers.
// The output has no gpui types, so lievre-gpui's core stays renderer-free.
import { readFileSync, readdirSync } from 'node:fs';

/** Where lievre-gpui keeps the generated file and its extra inputs. */
export const GPUI = new URL('../../gpui/', import.meta.url);
export const RUST_OUT = new URL('src/tokens.rs', GPUI);

const TOKENS = new URL('../', import.meta.url);

/**
 * The extra schemes (@lievre/tokens' schemes/*.json, by file name) and the proposed tokens of
 * lievre-gpui.
 */
export function readGpuiInputs(dir = GPUI, tokensDir = TOKENS) {
  const schemesDir = new URL('schemes/', tokensDir);
  const files = readdirSync(schemesDir)
    .filter((file) => file.endsWith('.json'))
    .sort()
    .map((file) => ({ file, text: readFileSync(new URL(file, schemesDir), 'utf8') }));
  const schemes = files.map(({ text }) => JSON.parse(text));
  const proposed = JSON.parse(readFileSync(new URL('proposed/tokens.json', dir), 'utf8'));
  return { schemes, files, proposed };
}

/** The contrast rules, and the sample schemes with what checking them must give. */
export function readContrastInputs(dir = TOKENS) {
  const json = (path) => JSON.parse(readFileSync(new URL(path, dir), 'utf8'));
  const samplesDir = new URL('fixtures/contrast/', dir);
  const samples = readdirSync(samplesDir)
    .filter((file) => file.endsWith('.json') && file !== 'expected.json')
    .sort()
    .map((file) => json(`fixtures/contrast/${file}`));
  const shapeDir = new URL('fixtures/shape/', dir);
  const files = readdirSync(shapeDir)
    .filter((file) => file.endsWith('.json') && file !== 'expected.json')
    .sort()
    .map((file) => ({ file, text: readFileSync(new URL(file, shapeDir), 'utf8') }));
  return {
    rules: json('contrast-rules.json').rules,
    samples,
    expected: json('fixtures/contrast/expected.json'),
    shapes: { files, expected: json('fixtures/shape/expected.json') },
  };
}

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

/**
 * The source of tokens.rs. `schemes` are the extra schemes in the shape of #74 (missing colors
 * are filled from the default, as docs/color-scheme.md 1.3 says); `proposed` holds the colors not in
 * tokens.json yet. Returns the source and the warnings about filled or unknown names.
 */
export function buildRust(
  tokens,
  { schemes: extraSchemes = [], files: schemeFiles = [], proposed = { paper: {}, ink: {} } } = {},
  {
    rules = [],
    samples = [],
    expected = { pairs: 0, schemes: {} },
    shapes = { files: [], expected: { files: {} } },
  } = {},
) {
  const warnings = [];
  // ---------------------------------------------------------------- colors

  const tokenColorNames = Object.entries(tokens.paper)
    .filter(([, t]) => t.$type === 'color')
    .map(([name]) => name);
  const proposedNames = Object.keys(proposed.paper);
  const colorNames = [...tokenColorNames, ...proposedNames];

  const flat = (mode) => ({
    ...Object.fromEntries(
      tokenColorNames.map((name) => [name, (tokens[mode][name] ?? tokens.paper[name]).$value]),
    ),
    ...proposed[mode],
  });

  const fill = (source) => {
    const scheme = structuredClone(source);
    for (const mode of MODES) {
      const missing = colorNames.filter((n) => !(n in scheme[mode]));
      const unknown = Object.keys(scheme[mode]).filter((n) => !colorNames.includes(n));
      // docs/color-scheme.md 1.3: fill what is missing from the default, ignore unknown names.
      // The proposed tokens are missing from every scheme for now, so only the others are reported.
      const reported = missing.filter((n) => !proposedNames.includes(n));
      if (reported.length)
        warnings.push(`配色 ${scheme.name}：${reported.join('・')} を既定で補った`);
      if (unknown.length)
        warnings.push(`配色 ${scheme.name}：${unknown.join('・')} は知らない名前`);
      for (const n of missing) scheme[mode][n] = flat(mode)[n];
    }
    return scheme;
  };
  const schemes = [
    { name: 'lievre', title: 'lievre', paper: flat('paper'), ink: flat('ink') },
    ...extraSchemes.map(fill),
  ];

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

  push('// @generated by packages/tokens/scripts/build-rust.mjs from packages/tokens/tokens.json,');
  push('// packages/tokens/contrast-rules.json, packages/tokens/fixtures/contrast/*.json,');
  push('// packages/tokens/schemes/*.json and packages/gpui/proposed/tokens.json.');
  push('// Do not edit; run `pnpm run tokens` at the repository root.');
  push('#![allow(dead_code)]');
  push();
  push('use std::borrow::Cow;');
  push();
  push('use crate::core::color::Color;');
  push('use crate::core::rules::{Limit, Rule};');
  push('use crate::core::theme::Mode;');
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
  push(
    '/// A color scheme: both themes of one set of colors (docs/color-scheme.md, #74). A value, not',
  );
  push(
    '/// a constant the components bake in: the built-in ones below, or one made at run time (read',
  );
  push('/// from JSON by core::schemes) go into `Theme` the same way.');
  push('#[derive(Clone, Debug, PartialEq)]');
  push('pub struct Scheme {');
  push('    /// Name used in settings and file names (`[lievre] scheme = "slate"`).');
  push("    pub name: Cow<'static, str>,");
  push('    /// Name shown in the UI.');
  push("    pub title: Cow<'static, str>,");
  push('    pub paper: Palette,');
  push('    pub ink: Palette,');
  push('}');
  push();
  const schemeConst = (s, indent = '') => {
    const palette_ = (values) => palette(values).replace(/\n/g, `\n${indent}`);
    push(`${indent}pub const ${upper(s.name)}: Scheme = Scheme {`);
    push(`${indent}    name: Cow::Borrowed(${JSON.stringify(s.name)}),`);
    push(`${indent}    title: Cow::Borrowed(${JSON.stringify(s.title)}),`);
    for (const mode of MODES) push(`${indent}    ${mode}: ${palette_(s[mode])},`);
    push(`${indent}};`);
  };
  for (const s of schemes) {
    schemeConst(s);
    push();
  }
  push('/// Every built-in scheme; the first (`LIEVRE`, from tokens.json) is the default.');
  push(`pub const SCHEMES: &[Scheme] = &[${schemes.map((s) => upper(s.name)).join(', ')}];`);
  push();
  push('/// Color token names in tokens.json order, then the proposed ones.');
  push(
    `pub const COLOR_NAMES: &[&str] = &[${colorNames.map((n) => JSON.stringify(n)).join(', ')}];`,
  );
  push(
    '/// The default scheme as written (Paper, Ink), aliases kept: what a scheme read at run time',
  );
  push('/// is filled from when it leaves a color out (docs/color-scheme.md 1.3 b).');
  push('pub const DEFAULT_VALUES: [&[(&str, &str)]; 2] = [');
  for (const mode of MODES)
    push(
      `    &[${Object.entries(flat(mode))
        .map(([n, v]) => `(${JSON.stringify(n)}, ${JSON.stringify(v)})`)
        .join(', ')}],`,
    );
  push('];');
  push('/// The proposed color tokens (proposed/tokens.json).');
  push(
    `pub const PROPOSED_NAMES: &[&str] = &[${proposedNames.map((n) => JSON.stringify(n)).join(', ')}];`,
  );
  push();
  push('impl Palette {');
  push('    /// Looks a color up by its token name (`"surface-sunken"`).');
  push('    pub fn get(&self, name: &str) -> Option<Color> {');
  push('        Some(match name {');
  for (const name of colorNames)
    push(`            ${JSON.stringify(name)} => self.${snake(name)},`);
  push('            _ => return None,');
  push('        })');
  push('    }');
  push();
  push('    /// Sets a color by its token name; false for a name that is not a color token.');
  push('    pub fn set(&mut self, name: &str, color: Color) -> bool {');
  push('        match name {');
  for (const name of colorNames)
    push(`            ${JSON.stringify(name)} => self.${snake(name)} = color,`);
  push('            _ => return false,');
  push('        }');
  push('        true');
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
  push();

  // ---------------------------------------------------------------- contrast rules

  const limit = (r) =>
    r.max !== undefined
      ? `Limit::Max(${f(r.max)})`
      : r.above !== undefined
        ? `Limit::Above(${f(r.above)})`
        : `Limit::Min(${f(r.min)})`;
  const modeName = (m) => `Mode::${m[0].toUpperCase()}${m.slice(1)}`;
  for (const r of rules)
    for (const name of [r.fg, r.bg])
      if (!tokenColorNames.includes(name))
        throw new Error(`contrast-rules.json: ${name} is not a color token`);
  push(
    '/// The pairs every scheme must pass (packages/tokens/contrast-rules.json, docs/color-scheme.md',
  );
  push('/// 2.1), in file order. core::rules measures them.');
  push('pub const RULES: &[Rule] = &[');
  for (const r of rules)
    push(
      `    Rule { fg: ${JSON.stringify(r.fg)}, bg: ${JSON.stringify(r.bg)}, limit: ${limit(r)}, rule: ${JSON.stringify(r.rule)}, modes: &[${(r.modes ?? MODES).map(modeName).join(', ')}] },`,
    );
  push('];');
  push();
  push(
    '/// The samples of packages/tokens/fixtures/contrast/ and what checking them must give, for the',
  );
  push('/// test that holds core::rules to the same answers as @lievre/tokens/scheme.');
  push('#[cfg(test)]');
  push('pub mod contrast_samples {');
  push('    use super::*;');
  push();
  push('    /// The pairs measured in one scheme, both themes.');
  push(`    pub const PAIRS: usize = ${expected.pairs};`);
  for (const sample of samples) {
    push();
    schemeConst(fill(sample), '    ');
  }
  push();
  push('    /// The built-in schemes, then the samples.');
  push(
    `    pub const SCHEMES: &[Scheme] = &[${[...schemes.map((s) => `super::${upper(s.name)}`), ...samples.map((s) => upper(s.name))].join(', ')}];`,
  );
  push();
  push('    /// Failed pairs per scheme name, as `paper on-accent / accent 4.04 < 4.5`.');
  push('    pub const EXPECTED: &[(&str, &[&str])] = &[');
  for (const [name, failed] of Object.entries(expected.schemes))
    push(
      `        (${JSON.stringify(name)}, &[${failed.map((l) => JSON.stringify(l)).join(', ')}]),`,
    );
  push('    ];');
  push();
  const strs = (list) => `&[${list.map((l) => JSON.stringify(l)).join(', ')}]`;
  push("    /// The built-in schemes' files as written (schemes/*.json): (file, text).");
  push('    pub const SCHEME_FILES: &[(&str, &str)] = &[');
  for (const { file, text } of schemeFiles)
    push(`        (${JSON.stringify(file)}, ${JSON.stringify(text)}),`);
  push('    ];');
  push();
  push(
    '    /// The files of packages/tokens/fixtures/shape/ as written, and what reading them must give:',
  );
  push('    /// (file, text, errors, warnings).');
  push('    pub const SHAPES: &[(&str, &str, &[&str], &[&str])] = &[');
  for (const { file, text } of shapes.files) {
    const want = shapes.expected.files[file];
    if (!want) throw new Error(`fixtures/shape/expected.json has no ${file}`);
    push(
      `        (${JSON.stringify(file)}, ${JSON.stringify(text)}, ${strs(want.errors)}, ${strs(want.warnings)}),`,
    );
  }
  push('    ];');
  push('}');

  return { source: lines.join('\n') + '\n', warnings };
}
