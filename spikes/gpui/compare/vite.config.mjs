// The React side of the comparison: the same components and texts as the GPUI gallery, drawn by
// @lievre/react from source. Uses packages/react's own dependencies (nothing is installed here).
import { fileURLToPath } from 'node:url';
import { dirname, join } from 'node:path';
import { defineConfig } from '../../../packages/react/node_modules/vite/dist/node/index.js';
import react from '../../../packages/react/node_modules/@vitejs/plugin-react/dist/index.js';

const here = dirname(fileURLToPath(import.meta.url));
const reactPkg = join(here, '../../../packages/react');
const dep = (name) => join(reactPkg, 'node_modules', name);

export default defineConfig({
  root: here,
  plugins: [react()],
  resolve: {
    alias: [
      { find: /^react$/, replacement: dep('react') },
      { find: /^react\/(.*)$/, replacement: dep('react') + '/$1' },
      { find: /^react-dom$/, replacement: dep('react-dom') },
      { find: /^react-dom\/(.*)$/, replacement: dep('react-dom') + '/$1' },
      { find: '@lievre/react', replacement: join(reactPkg, 'src/index.ts') },
      { find: '@lievre/react-styles', replacement: join(reactPkg, 'src/styles') },
    ],
  },
  server: {
    port: 5191,
    strictPort: true,
    host: '127.0.0.1',
    fs: { allow: [join(here, '../../..')] },
  },
});
