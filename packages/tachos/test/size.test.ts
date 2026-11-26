import { build } from 'esbuild';
import { gzipSync } from 'node:zlib';
import { fileURLToPath } from 'node:url';
import { createRequire } from 'node:module';
import type { Plugin } from 'esbuild';
import { expect, it } from 'vitest';

const BUDGET_BYTES = 2048;

// A stray ~/.pnp.cjs makes esbuild use Yarn PnP resolution; resolve bare imports the Node way instead.
const nodeResolve: Plugin = {
  name: 'node-resolve',
  setup(b) {
    b.onResolve({ filter: /^[^./]/ }, (a) => ({ path: createRequire(`${a.resolveDir}/x`).resolve(a.path) }));
  },
};

it(`keeps Tachos' own code under ${BUDGET_BYTES} bytes gzipped (peers external)`, async () => {
  const result = await build({
    entryPoints: [fileURLToPath(new URL('../src/index.ts', import.meta.url))],
    bundle: true,
    minify: true,
    format: 'esm',
    write: false,
    external: ['web-vitals', '@flagsmith/flagsmith'],
  });
  const gzipped = gzipSync(result.outputFiles[0]!.contents, { level: 9 }).length;
  console.log(`tachos bundle: ${result.outputFiles[0]!.contents.length} B min, ${gzipped} B gzip`);
  expect(gzipped).toBeLessThanOrEqual(BUDGET_BYTES);
});

it('reports what a site actually ships with the peers bundled (information, no budget)', async () => {
  const result = await build({
    stdin: { contents: "export * from './src/index.ts'; export { default as flagsmith } from '@flagsmith/flagsmith';", resolveDir: fileURLToPath(new URL('..', import.meta.url)), loader: 'ts' },
    bundle: true,
    minify: true,
    format: 'esm',
    write: false,
    plugins: [nodeResolve],
  });
  const gzipped = gzipSync(result.outputFiles[0]!.contents, { level: 9 }).length;
  console.log(`with web-vitals + flagsmith SDK: ${gzipped} B gzip`);
  expect(gzipped).toBeGreaterThan(0);
});
