// The pairs a colour scheme must pass, in both modes. Gathered by hand from
// packages/react/src/test/contrast.test.tsx (the parts without wear) and PAIRS in
// packages/tui/src/core/palette.ts, plus the pairs only packages/gpui/src/core/rules.rs has (the
// tab line and the diff rows; its diff-*-emphasis pairs come with those tokens). In the real package this list becomes one data file that the
// React test, the TUI, the CLI and the GPUI crate all read.
const SURFACES = ['bg', 'surface', 'surface-raised', 'surface-sunken'];
const TONES = ['success', 'warning', 'danger', 'info'];

/**
 * min: the ratio must reach it (above: must exceed it). max: the ratio must not exceed it, for pairs
 * that must stay close. modes: only in those modes.
 * @type {{ fg: string, bg: string, min?: number, max?: number, rule: string, above?: boolean, modes?: string[] }[]} */
export const RULES = [];
const add = (fg, bg, min, rule, above = false) => RULES.push({ fg, bg, min, rule, above });
const near = (fg, bg, max, rule, modes) => RULES.push({ fg, bg, max, rule, modes });

for (const f of ['text', 'muted', 'subtle']) for (const b of SURFACES) add(f, b, 4.5, '文字');
for (const t of TONES) add(t, `${t}-soft`, 4.5, '状態の文字');
for (const f of TONES) for (const b of SURFACES) add(f, b, 4.5, '状態の文字');
for (const b of ['surface', 'surface-raised', 'surface-sunken', 'accent-soft', 'selected', 'bg'])
  add('focus', b, 3, 'フォーカス');
for (const f of ['text', 'muted', 'accent']) add(f, 'selected', 4.5, '選択の行の文字');
add('selected', 'surface', 1.3, '選択の面の差');
add('selected', 'bg', 1.25, '選択の面の差');
add('selected', 'surface-sunken', 1.15, '選択の面の差');
add('selected', 'surface-raised', 1.3, '選択の面の差');
for (const b of ['accent-soft', 'danger-soft']) add('muted', b, 4.5, 'メニューの説明');
for (const t of ['muted', ...TONES]) add('surface', t, 4.5, '強いバッジ');
for (const b of ['accent', 'success', 'danger']) add(b, 'surface-sunken', 3, 'プログレスバー');
for (const t of TONES)
  for (const f of ['muted', 'border-strong', 'focus']) add(f, `${t}-soft`, 3, '知らせの中の操作');
for (const b of SURFACES.slice(1)) add('border-strong', b, 3, '操作の輪郭');
add('accent', 'bg', 3, '選んだタブの線');
for (const f of ['text', 'subtle']) for (const b of ['success-soft', 'danger-soft']) add(f, b, 4.5, '差分の行の文字');
add('on-accent', 'accent', 4.5, '主な操作の文字');
add('on-accent', 'accent-hover', 4.5, '主な操作の文字');
add('on-danger', 'danger', 4.5, '危ない操作の文字');
for (const b of ['frame', 'frame-hover', 'frame-inset'])
  for (const f of ['on-frame', 'frame-muted']) add(f, b, 4.5, '枠の文字');
add('on-frame-selected', 'frame-selected', 4.5, '枠の文字');
for (const b of ['frame', 'frame-hover']) {
  add('frame-selected', b, 3, '枠の選択');
  add('on-frame', b, 3, '枠のフォーカス');
}
add('frame-line', 'frame', 1.2, '枠の線', true);
// TUI only: the accent is lettered straight on the card, and status words sit on the selected row.
add('accent', 'surface', 4.5, '端末の強調の文字');
for (const t of ['success', 'warning', 'danger']) add(t, 'selected', 4.5, '端末の選択の行');
// The frame never outshines the content in the dark theme: it stays near the ground's lightness,
// as close to it as a raised panel. Paper may print it solid (accent or ground family alike).
near('frame', 'bg', 1.5, '暗いテーマの枠', ['ink']);
near('frame', 'surface', 1.25, '暗いテーマの枠', ['ink']);
