// contrast-rules.json is the one list of pairs (docs/color-scheme.md 2.1). This checks the
// TypeScript side against fixtures/contrast/expected.json; lievre-gpui's core::rules runs the same
// samples against the same file (gives_the_same_answers_as_the_typescript_check).
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { readContrastInputs, readGpuiInputs } from '../scripts/build-rust.mjs';
import { checkScheme, LIEVRE, over, ratio, readScheme, refusal, RULES } from '../scheme.mjs';

const tokens = JSON.parse(readFileSync(new URL('../tokens.json', import.meta.url), 'utf8'));
const { samples, expected } = readContrastInputs();
const schemes = [LIEVRE, ...readGpuiInputs().schemes, ...samples];
// lievre-gpui's proposed colors, which it reads from a scheme like the others.
const proposed = Object.keys(readGpuiInputs().proposed.paper);

test('every sample gives what expected.json lists', () => {
  for (const scheme of schemes) {
    const { total, failures } = checkScheme(scheme);
    assert.equal(total, expected.pairs, scheme.name);
    assert.ok(scheme.name in expected.schemes, `expected.json に ${scheme.name} がない`);
    assert.deepEqual(
      failures.map((f) => f.line),
      expected.schemes[scheme.name],
      scheme.name,
    );
  }
  for (const name of Object.keys(expected.schemes))
    assert.ok(
      schemes.some((s) => s.name === name),
      `expected.json の ${name} の見本がない`,
    );
});

test('every rule names color tokens and has one limit', () => {
  for (const rule of RULES) {
    const where = `${rule.fg} / ${rule.bg}（${rule.rule}）`;
    for (const name of [rule.fg, rule.bg])
      assert.equal(tokens.paper[name]?.$type, 'color', `${where}：${name} は色のトークンでない`);
    const limits = ['min', 'above', 'max'].filter((k) => typeof rule[k] === 'number');
    assert.equal(limits.length, 1, `${where}：min・above・max のどれか1つを書く`);
    assert.equal(typeof rule.rule, 'string', where);
    for (const mode of rule.modes ?? []) assert.ok(['paper', 'ink'].includes(mode), where);
  }
});

test('a scheme that leaves a color out is measured with the default one', () => {
  const { skeleton, accent, ...paper } = LIEVRE.paper;
  assert.deepEqual(checkScheme({ name: 'sparse', paper, ink: {} }), checkScheme(LIEVRE));
});

test('a value that is not a hex color is an error, not NaN', () => {
  assert.throws(
    () => checkScheme({ name: 'short', paper: { text: '#111' }, ink: {} }),
    /text の値 #111/,
  );
});

test('a translucent foreground is painted over the ground first, as in lievre-gpui', () => {
  assert.equal(over('#00000080', '#ffffff'), '#7f7f7f');
  assert.equal(ratio('#00000080', '#ffffff'), ratio('#7f7f7f', '#ffffff'));
});

test('every shape sample reads as fixtures/shape/expected.json lists', () => {
  // lievre-gpui's core::schemes reads the same files (reads_the_samples_like_the_typescript_check).
  const { files, expected: want } = readContrastInputs().shapes;
  assert.deepEqual(files.map((f) => f.file).sort(), Object.keys(want.files).sort());
  for (const { file, text } of files) {
    const { scheme, errors, warnings } = readScheme(JSON.parse(text), { proposed });
    assert.deepEqual(errors, want.files[file].errors, file);
    if (!errors.length) {
      assert.deepEqual(warnings, want.files[file].warnings, file);
      assert.ok(scheme, file);
    }
  }
});

test('the built-in schemes read without a warning, and pass', () => {
  for (const { file, text } of readGpuiInputs().files) {
    const { scheme, errors, warnings } = readScheme(JSON.parse(text), { proposed });
    assert.deepEqual([errors, warnings], [[], []], file);
    assert.deepEqual(checkScheme(scheme).failures, [], file);
  }
});

test('a refused scheme is one line', () => {
  // The same line as core::schemes::refusal (a_failing_scheme_is_refused_in_one_line).
  const too = samples.find((s) => s.name === 'slate-too-light');
  const reasons = checkScheme(too).failures.map((f) => f.line);
  assert.equal(
    refusal('slate', reasons),
    '配色 slate を使わない：paper focus / selected 2.92 < 3 ほか 3 件',
  );
});
