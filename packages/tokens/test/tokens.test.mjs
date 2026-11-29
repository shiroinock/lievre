// tokens.json is written from tokens.css; run `pnpm run tokens` after editing tokens.css.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { buildTokens } from '../scripts/build-tokens.mjs';
import { buildRust, readContrastInputs, readGpuiInputs, RUST_OUT } from '../scripts/build-rust.mjs';

const read = (name) => readFileSync(new URL(`../${name}`, import.meta.url), 'utf8');

test('tokens.json is identical to what tokens.css generates', () => {
  // Every scope, both directions.
  assert.deepEqual(JSON.parse(read('tokens.json')), buildTokens(read('tokens.css')));
});

test('every scope has tokens', () => {
  const tokens = buildTokens(read('tokens.css'));
  for (const scope of ['paper', 'ink', 'compact', 'interface'])
    assert.ok(Object.keys(tokens[scope]).length > 0, scope);
});

test('lievre-gpui tokens.rs is identical to what tokens.json generates', () => {
  // The Rust types of packages/gpui; CI has no cargo, so the drift is caught here.
  const { source } = buildRust(
    JSON.parse(read('tokens.json')),
    readGpuiInputs(),
    readContrastInputs(),
  );
  assert.equal(
    readFileSync(RUST_OUT, 'utf8'),
    source,
    'packages/gpui/src/tokens.rs が古い。リポジトリの直下で pnpm run tokens を流して書き出す',
  );
});

test('the Rust side has the default scheme first, then the extra schemes', () => {
  const { source, warnings } = buildRust(JSON.parse(read('tokens.json')), readGpuiInputs());
  assert.match(source, /pub const SCHEMES: &\[Scheme\] = &\[LIEVRE, SLATE\];/);
  // A scheme that leaves a color out gets it from the default, and the build says so.
  const sparse = { name: 'sparse', title: 'Sparse', paper: {}, ink: {} };
  const filled = buildRust(JSON.parse(read('tokens.json')), { schemes: [sparse] });
  assert.match(filled.source, /pub const SPARSE: Scheme/);
  assert.ok(filled.warnings.some((w) => w.includes('配色 sparse')));
  assert.deepEqual(warnings, []);
});
