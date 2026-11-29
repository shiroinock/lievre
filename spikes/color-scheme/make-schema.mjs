// Writes color-scheme.schema.json from the colour tokens in tokens.json, so the two cannot drift.
import { writeFileSync } from 'node:fs';
import { NAMES } from './scheme.mjs';
// Only overlay may be translucent (contrast is measured on the opaque digits).
const TRANSLUCENT = ['overlay'];
const value = {
  type: 'string',
  pattern: '^(#[0-9a-fA-F]{6}|var\\(--lv-[a-z0-9-]+\\))$',
  description: '#rrggbb、または同じモードの別のトークンを指す var(--lv-名前)',
};
const translucent = {
  type: 'string',
  pattern: '^(#[0-9a-fA-F]{6}([0-9a-fA-F]{2})?|var\\(--lv-[a-z0-9-]+\\))$',
  description: '#rrggbb、透明度つきの #rrggbbaa、または var(--lv-名前)。透明度つきは overlay だけ',
};
const mode = (title) => ({
  type: 'object',
  title,
  additionalProperties: false,
  required: NAMES,
  properties: Object.fromEntries(
    NAMES.map((n) => [n, { $ref: TRANSLUCENT.includes(n) ? '#/$defs/translucent' : '#/$defs/value' }]),
  ),
});
const schema = {
  $schema: 'https://json-schema.org/draft/2020-12/schema',
  $id: 'https://raw.githubusercontent.com/shiroinock/lievre/main/packages/tokens/color-scheme.schema.json',
  title: 'lievre の配色',
  description: 'トークンの名前は変えず、色の値だけを差し替える。paper（明るい）と ink（暗い）の両方を持つ。',
  type: 'object',
  additionalProperties: false,
  required: ['name', 'lievre', 'paper', 'ink'],
  properties: {
    $schema: { type: 'string' },
    name: { type: 'string', pattern: '^[a-z][a-z0-9-]*$', description: '設定やファイル名で選ぶ名前' },
    title: { type: 'string', description: '画面に出す名前' },
    description: { type: 'string' },
    lievre: { const: 1, description: '配色の形の版' },
    seed: { type: 'object', description: '生成したときのシード（記録。読み込む側は使わない）' },
    paper: mode('Paper（明るい）'),
    ink: mode('Ink（暗い）'),
  },
  $defs: { value, translucent },
};
writeFileSync(new URL('./color-scheme.schema.json', import.meta.url), JSON.stringify(schema, null, 2) + '\n');
