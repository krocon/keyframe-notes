// Architecture rules that can be read off the source (CLAUDE.md §4):
//   - only the facades (`src/app/core/**/*-api.ts`) talk to Tauri – no `invoke()` elsewhere
//   - nothing from a program, a file or the network is written as markup (`innerHTML` …)
//   - test doubles (`src/testing/`) are never imported by production code
//   - every catalog (`*-texts.ts`) is checked by `catalogs.spec.ts`
import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import { dirname, join, relative, sep } from 'node:path';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..');
const SRC = join(ROOT, 'src');

function files(dir) {
  return readdirSync(dir, { withFileTypes: true }).flatMap((e) => {
    const p = join(dir, e.name);
    return e.isDirectory() ? files(p) : [p];
  });
}

const rel = (p) => relative(ROOT, p).split(sep).join('/');
const sources = files(SRC).filter((p) => /\.(ts|html)$/.test(p) && !p.includes(`${sep}assets${sep}`));
const production = sources.filter((p) => !p.endsWith('.spec.ts') && !p.includes(`${sep}testing${sep}`));
const read = (p) => readFileSync(p, 'utf8');

test('only the facades talk to Tauri', () => {
  const facade = (p) => /^src\/app\/core\/.+-api\.ts$/.test(rel(p));
  const offenders = production
    .filter((p) => !facade(p))
    .filter((p) => /@tauri-apps\/api|\binvoke\s*[<(]|__TAURI/.test(read(p)))
    .map(rel);
  assert.deepEqual(offenders, []);
});

test('nothing is written as markup', () => {
  const offenders = production
    .filter((p) => /innerHTML|outerHTML|insertAdjacentHTML|bypassSecurityTrust|document\.write/.test(read(p)))
    .map(rel);
  assert.deepEqual(offenders, []);
});

test('production code never imports the test doubles', () => {
  const offenders = production.filter((p) => /from '[^']*\/testing\//.test(read(p))).map(rel);
  assert.deepEqual(offenders, []);
});

test('every catalog is imported by catalogs.spec.ts', () => {
  const spec = read(join(SRC, 'app', 'core', 'i18n', 'catalogs.spec.ts'));
  const catalogs = production.filter((p) => /-texts\.ts$/.test(p)).map((p) => p.split(sep).at(-1).replace(/\.ts$/, ''));
  assert.ok(catalogs.length > 0);
  const missing = catalogs.filter((name) => !new RegExp(`/${name}';`).test(spec));
  assert.deepEqual(missing, []);
  const count = /const CATALOG_COUNT = (\d+);/.exec(spec);
  assert.equal(Number(count?.[1]), catalogs.length, 'CATALOG_COUNT in catalogs.spec.ts');
});
