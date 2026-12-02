// The GPUI gallery's "components" page, drawn with @lievre/react. ?scheme=lievre|slate&theme=paper|ink
import { createRoot } from 'react-dom/client';
import type { CSSProperties, ReactNode } from 'react';
import {
  Badge,
  Button,
  Checkbox,
  Heading,
  Kbd,
  LievreProvider,
  SegmentedControl,
  Tabs,
  Text,
} from '@lievre/react';
import '@lievre/react-styles/fonts.css';
import '@lievre/react-styles/lievre.css';
import slate from '../../../tokens/schemes/slate.json';
import samples from './samples.json';

const params = new URLSearchParams(location.search);
const theme = (params.get('theme') ?? 'paper') as 'paper' | 'ink';
const scheme = params.get('scheme') ?? 'lievre';

// Until #74 adds `scheme` to LievreProvider, a scheme is applied as CSS variables, as #74's spike did.
const schemeStyle = (): CSSProperties =>
  scheme === 'slate'
    ? (Object.fromEntries(
        Object.entries(slate[theme] as Record<string, string>).map(([k, v]) => [`--lv-${k}`, v]),
      ) as CSSProperties)
    : {};

function Panel({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section
      style={{
        display: 'flex',
        flexDirection: 'column',
        gap: 12,
        padding: 'var(--lv-panel-padding)',
        background: 'var(--lv-surface)',
        border: '1px solid var(--lv-border)',
        borderRadius: 'var(--lv-radius-lg)',
      }}
    >
      <Text as="div" size="small" tone="muted" weight="bold">
        {title}
      </Text>
      {children}
    </section>
  );
}

const narrow = (width: number) => ({
  width,
  borderLeft: '1px solid var(--lv-border-strong)',
  borderRight: '1px solid var(--lv-border-strong)',
});

function App() {
  return (
    <div
      style={{
        boxSizing: 'border-box',
        width: 1200,
        minHeight: 1040,
        padding: 24,
        display: 'flex',
        flexDirection: 'column',
        gap: 16,
        background: 'var(--lv-bg)',
      }}
    >
      <div style={{ display: 'flex', alignItems: 'center', gap: 12 }}>
        <Heading level={1} size="section">
          lievre · React
        </Heading>
        <Badge>{`scheme ${scheme}`}</Badge>
        <Badge>{theme}</Badge>
      </div>
      <div style={{ display: 'flex', gap: 16 }}>
        <div style={{ display: 'flex', flexDirection: 'column', gap: 16, width: 560 }}>
          <Panel title="見出し">
            <Heading level={2} size="title" style={{ fontSize: 'var(--lv-text-2xl)' }}>
              差分を全文で読む
            </Heading>
            <Heading level={3} size="section">
              hunk の溝と見た印
            </Heading>
            <Heading level={4} size="subsection">
              1列と左右を切り替える
            </Heading>
            <Heading level={5} size="minor">
              外観は OS に従う
            </Heading>
          </Panel>
          <Panel title="段落">
            <Text>{samples.paragraph}</Text>
            <Text>{samples.mixed}</Text>
            <Text size="small" tone="muted">
              補助の文は 12px で、行の高さは 20px。
            </Text>
          </Panel>
          <Panel title="ボタン">
            <div style={{ display: 'flex', flexWrap: 'wrap', gap: 12 }}>
              <Button variant="primary">送る</Button>
              <Button variant="secondary">コメント</Button>
              <Button variant="ghost">開く</Button>
              <Button variant="danger">取消</Button>
              <Button variant="secondary" disabled>
                下書きへ
              </Button>
            </div>
            <div style={{ display: 'flex', flexWrap: 'wrap', gap: 12, alignItems: 'center' }}>
              <Button variant="primary" size="sm">
                送る
              </Button>
              <Button variant="secondary" size="sm">
                戻る
              </Button>
              <Button variant="secondary" data-focus="">
                フォーカス
              </Button>
              <Badge>下書き 1</Badge>
              <Badge>PR 外</Badge>
              <Badge tone="success">ruby-lsp ✓</Badge>
            </div>
          </Panel>
          {/* React has no GutterCheckbox (L10) yet; only the focus of the button above is shown. */}
          <Panel title="チェックとキー">
            <div style={{ display: 'flex', flexWrap: 'wrap', columnGap: 24, rowGap: 8 }}>
              <Checkbox label="見た hunk を隠す" />
              <Checkbox label="PR 外も開く" checked />
              <Checkbox label="下書きを残す" disabled />
              <Checkbox label="入りのまま固定" checked disabled />
              <Checkbox label="フォーカス" />
            </div>
            <div style={{ display: 'flex', alignItems: 'center', gap: 16, fontSize: 13 }}>
              {(
                [
                  [['j', 'k'], '次・前の hunk'],
                  [['Space'], '見た'],
                  [['⌃-'], '戻る'],
                ] as const
              ).map(([keys, what]) => (
                <span key={what} style={{ display: 'flex', alignItems: 'center', gap: 4 }}>
                  {keys.map((k) => (
                    <Kbd key={k}>{k}</Kbd>
                  ))}
                  <span style={{ marginLeft: 4, color: 'var(--lv-muted)' }}>{what}</span>
                </span>
              ))}
            </div>
          </Panel>
        </div>
        <div style={{ display: 'flex', flexDirection: 'column', gap: 16, flex: 1 }}>
          <Panel title="タブと切り替え">
            <Tabs
              label="見本"
              defaultValue="diff"
              items={[
                { value: 'summary', label: '概要', content: null },
                { value: 'diff', label: '差分', content: null },
                { value: 'comments', label: 'コメント', content: null },
              ]}
            />
            <Text size="small" tone="muted">
              ファイルのタブ（進み・PR 外）は React 版に無い。
            </Text>
            <div style={{ display: 'flex', alignItems: 'center', gap: 24 }}>
              <SegmentedControl
                label="見せ方"
                defaultValue="split"
                items={[
                  { value: 'unified', label: '1列' },
                  { value: 'split', label: '左右' },
                ]}
              />
              <SegmentedControl
                label="絞り込み"
                size="sm"
                defaultValue="all"
                items={[
                  { value: 'all', label: '全部' },
                  { value: 'unread', label: '未読' },
                  { value: 'done', label: '済' },
                ]}
              />
            </div>
          </Panel>
          <Panel title="禁則と字詰め">
            <div style={{ display: 'flex', gap: 16 }}>
              <div style={narrow(13 * 16)}>
                <Text>{samples.kinsoku}</Text>
              </div>
              <div style={narrow(9 * 16)}>
                <Text>{samples.kinsoku}</Text>
              </div>
            </div>
            <div>
              <Heading level={3} size="section">
                {samples.headingPalt}
              </Heading>
              <Heading
                level={3}
                size="section"
                style={{ fontFeatureSettings: 'normal', letterSpacing: 0 }}
              >
                {samples.headingPalt}
              </Heading>
              <Text size="small" tone="muted">
                上は palt と字間あり、下はなし。
              </Text>
            </div>
            <Text>
              本文と等幅：<span className="lv-mono">3f9c2e1 12:04 差分</span>が並ぶ
            </Text>
          </Panel>
        </div>
      </div>
    </div>
  );
}

createRoot(document.getElementById('root')!).render(
  <LievreProvider theme={theme} style={schemeStyle()}>
    <App />
  </LievreProvider>,
);
