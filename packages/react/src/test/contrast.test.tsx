import { describe, it, expect } from 'vitest';
import tokens from '@lievre/tokens/tokens.json';
import { failureLine, LIEVRE, measure, readScheme, RULES } from '@lievre/tokens/scheme';
import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { KASURE_FLOOR, SURFACE_MAX, WEAR_CONFIG } from '../wear/params.mjs';
import {
  heldOutline,
  mix,
  ratio,
  resolve,
  TEXT_COLOURS,
  themeTokens as tokensFor,
  wornBackgrounds,
} from '../wear/contrast.mjs';
const themes = ['paper', 'ink'] as const;
const themeTokens = (theme: (typeof themes)[number]) => tokensFor(tokens, theme);

// tokens.json is kept in step with tokens.css by the test in @lievre/tokens. The pairs and their
// limits are contrast-rules.json (docs/color-scheme.md 2.1), the same list lievre-gpui and the
// scheme check read; add a pair there, not here. Wear stays on the default scheme only.
// Every scheme: the default (tokens.json) and the ones shipped in @lievre/tokens' schemes/.
const SCHEMES_DIR = join(import.meta.dirname, '../../../tokens/schemes');
const schemes = [
  LIEVRE,
  ...readdirSync(SCHEMES_DIR)
    .filter((file) => file.endsWith('.json'))
    .sort()
    .map((file) => {
      const read = readScheme(JSON.parse(readFileSync(join(SCHEMES_DIR, file), 'utf8')));
      if (!read.scheme) throw new Error(`${file}: ${read.errors.join(' / ')}`);
      return read.scheme;
    }),
];
describe('Semantic color contrast', () => {
  for (const scheme of schemes)
    for (const m of measure(scheme)) {
      const limit =
        m.max !== undefined ? `≤${m.max}` : m.above !== undefined ? `>${m.above}` : m.min;
      it(`${scheme.name} ${m.mode}: ${m.fg} / ${m.bg} keeps ${limit}:1（${m.rule}）`, () => {
        expect(m.ok, failureLine(m)).toBe(true);
      });
    }
  it('measures every pair of contrast-rules.json in both themes, for slate too', () => {
    expect(schemes.map((s) => s.name)).toContain('slate');
    expect(measure(LIEVRE).length).toBe(
      RULES.reduce((n, r) => n + (r.modes?.length ?? themes.length), 0),
    );
  });

  // Wear stains the working surface and panels (bg, surface) toward the text colour, at most
  // SURFACE_MAX at the densest speckle; yake browns them toward the theme's tone at the darkest
  // corner, and a scuff lays the rubbed colour on top. Take all three at their strongest, stacked.
  // Every text colour (body, muted, status and link) must still reach 4.5:1 there, text-coloured
  // glyphs must reach it at the faintest point of the dry-brush mask (KASURE_FLOOR) on top, and the
  // focus ring and control outlines must reach 3:1. Wear darkens the outline with the paper
  // (heldOutline) where the token alone would fall short.
  for (const theme of themes) {
    const set = themeTokens(theme);
    for (const background of ['bg', 'surface']) {
      const [stained, browned, rubbed] = wornBackgrounds(WEAR_CONFIG, set, theme, background);
      it(`${theme} wear: the stain is SURFACE_MAX of the text colour`, () => {
        expect(stained).toBe(mix(resolve(set, background), resolve(set, 'text'), SURFACE_MAX));
      });
      for (const [layer, worn] of [
        ['stained', stained],
        ['browned', browned],
        ['scuffed', rubbed],
      ]) {
        for (const foreground of TEXT_COLOURS)
          it(`${theme} wear: ${foreground} / ${layer} ${background} reaches 4.5:1`, () => {
            expect(ratio(resolve(set, foreground), worn)).toBeGreaterThanOrEqual(4.5);
          });
        it(`${theme} wear: focus ring / ${layer} ${background} reaches 3:1`, () => {
          expect(ratio(resolve(set, 'focus'), worn)).toBeGreaterThanOrEqual(3);
        });
        it(`${theme} wear: control outline (held) / ${layer} ${background} reaches 3:1`, () => {
          expect(ratio(heldOutline(WEAR_CONFIG, set, theme), worn)).toBeGreaterThanOrEqual(3);
        });
        it(`${theme} wear: dry-brushed text / ${layer} ${background} reaches 4.5:1`, () => {
          const faint = mix(worn, resolve(set, 'text'), KASURE_FLOOR);
          expect(ratio(faint, worn)).toBeGreaterThanOrEqual(4.5);
        });
      }
    }
  }

  // The meter's ticks are border-strong straight on the card's surface: wear draws no band under
  // the scale, so the dial ages with the surface like every other part (off, baked and live).
  it('draws the meter ticks in border-strong, with nothing under them', () => {
    const css = readFileSync('src/styles/lievre.css', 'utf8');
    expect(css).toMatch(/\.lv-meter-ticks \{[^}]*var\(--lv-border-strong\)/);
    expect(readFileSync('src/styles/lievre-wear.css', 'utf8')).not.toContain('lv-meter-face');
  });
  // Under wear (baked and live) the ticks take the held outline, like control outlines, so they
  // keep 3:1 on the stained, browned and scuffed surface too.
  for (const theme of themes) {
    const set = themeTokens(theme);
    it(`${theme}: meter ticks reach 3:1 on the surface, plain and worn`, () => {
      expect(ratio(resolve(set, 'border-strong'), resolve(set, 'surface'))).toBeGreaterThanOrEqual(
        3,
      );
      for (const worn of wornBackgrounds(WEAR_CONFIG, set, theme, 'surface'))
        expect(ratio(heldOutline(WEAR_CONFIG, set, theme), worn)).toBeGreaterThanOrEqual(3);
    });
  }
});

// Under forced colours the browser paints a backplate behind text as tall as the glyphs. On the
// small badge's 16px line it covers the forced border at the top and bottom, so the small badge
// paints itself in system colours with no backplate.
describe('Forced colours', () => {
  it('keeps the small badge border clear of the text backplate', () => {
    const css = readFileSync('src/styles/lievre.css', 'utf8');
    const forced = css.slice(css.indexOf('@media (forced-colors: active)'));
    expect(forced).toMatch(
      /\.lv-badge--sm \{[^}]*forced-color-adjust: none;[^}]*background: Canvas;/,
    );
  });
  // A chosen card or option is outlined in Highlight; a later focus rule must still draw the ring,
  // or a focused chosen one looks like any other chosen one.
  it('keeps the focus ring over every chosen outline', () => {
    const css = readFileSync('src/styles/lievre.css', 'utf8');
    const forced = css.slice(css.indexOf('@media (forced-colors: active)'));
    const rules = [...forced.replace(/\/\*[\s\S]*?\*\//g, '').matchAll(/([^{}]+)\{([^}]*)\}/g)].map(
      (m) => ({
        selector: m[1].trim(),
        body: m[2],
        at: m.index!,
      }),
    );
    for (const chosen of rules.filter((r) => /outline: 1px solid Highlight/.test(r.body))) {
      const block = chosen.selector.match(/^\.[\w-]+/)![0];
      const ring = rules.find(
        (r) =>
          r.at > chosen.at &&
          r.selector.includes(':focus-visible') &&
          /outline: 2px solid Highlight/.test(r.body) &&
          r.selector.startsWith(block),
      );
      expect(
        ring,
        `${chosen.selector} の線のあとに、フォーカスの輪郭（:focus-visible で outline: 2px solid Highlight）を置きます`,
      ).toBeTruthy();
    }
  });
  // A highlighted menu row opts out of forced colours to paint Highlight; its muted parts would
  // keep their grey on it unless they take HighlightText too.
  it('letters every muted part of a highlighted menu row in HighlightText', () => {
    const css = readFileSync('src/styles/lievre.css', 'utf8');
    const forced = css.slice(css.indexOf('@media (forced-colors: active)'));
    const rule = forced.match(
      /\.lv-menu-item:is\(\[data-highlighted\], \[data-state='open'\]\)\s*:is\(([^)]*)\) \{\s*color: HighlightText;/,
    );
    expect(rule, 'ハイライトした行の中の muted の部品にも HighlightText を当てます').toBeTruthy();
    for (const part of [
      '.lv-menu-description',
      '.lv-menu-lead',
      '.lv-menu-sub-icon',
      '.lv-menu-shortcut',
    ])
      expect(rule![1]).toContain(part);
  });
});
