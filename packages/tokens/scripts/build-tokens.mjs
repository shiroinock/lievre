// Generates tokens.json from the token layer in tokens.css, and from it the Rust types of
// lievre-gpui (packages/gpui/src/tokens.rs, by build-rust.mjs).
// tokens.css is the source of truth; run `pnpm run tokens` after editing it.
import { readFileSync, writeFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { buildRust, readContrastInputs, readGpuiInputs, RUST_OUT } from './build-rust.mjs';

const scopes = {
  paper: /\.lievre \{([^}]*)\}/,
  ink: /\.lievre\[data-theme='ink'\] \{([^}]*)\}/,
  compact: /\.lievre\[data-density='compact'\] \{([^}]*)\}/,
  interface: /\.lievre\[data-typography='interface'\] \{([^}]*)\}/,
};

function typeOf(tokens, name, value) {
  const alias = value.match(/^var\(--lv-([\w-]+)\)$/);
  if (alias) return tokens.paper[alias[1]]?.$type ?? typeOf(tokens, alias[1], '');
  if (value.startsWith('#')) return 'color';
  if (name.startsWith('font-')) return 'fontFamily';
  if (name.startsWith('weight-')) return 'fontWeight';
  if (name === 'motion') return 'duration';
  if (name === 'ease') return 'cubicBezier';
  if (/^(leading|tracking)-/.test(name)) return 'number';
  return 'dimension';
}

/** Builds the exchange tokens from the tokens.css source text. */
export function buildTokens(css) {
  const start = css.indexOf('@layer lievre.tokens {');
  const end = css.indexOf('@layer lievre.base {', start);
  const layer = css.slice(start, end < 0 ? undefined : end);
  const tokens = {
    $description:
      'lievre design tokens, generated from tokens.css by scripts/build-tokens.mjs in @lievre/tokens. Values are CSS strings; var() values alias other lievre tokens.',
  };
  for (const [scope, pattern] of Object.entries(scopes)) {
    const body = layer.match(pattern)?.[1] ?? '';
    tokens[scope] = {};
    for (const [, name, raw] of body.matchAll(/--lv-([\w-]+):\s*([^;]+);/g)) {
      const value = raw.replace(/\s+/g, ' ').trim();
      tokens[scope][name] = { $type: typeOf(tokens, name, value), $value: value };
    }
  }
  return tokens;
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const css = readFileSync(new URL('../tokens.css', import.meta.url), 'utf8');
  const tokens = buildTokens(css);
  writeFileSync(new URL('../tokens.json', import.meta.url), JSON.stringify(tokens, null, 2) + '\n');
  console.log(
    Object.entries(tokens)
      .filter(([k]) => k !== '$description')
      .map(([k, v]) => `${k}: ${Object.keys(v).length}`)
      .join(', '),
  );
  const rust = buildRust(tokens, readGpuiInputs(), readContrastInputs());
  for (const warning of rust.warnings) console.warn(warning);
  writeFileSync(RUST_OUT, rust.source);
  console.log('packages/gpui/src/tokens.rs');
}
