// The interface is English: no Cyrillic letter anywhere in the page's sources, except in comments.
import { expect, test } from 'bun:test';

const WEB = new URL('../../', import.meta.url);
const CYRILLIC = /[\u0400-\u052f]/;
/** A `//` inside an address is not a comment. */
const withoutComments = (code) => code
  .replace(/\/\*[\s\S]*?\*\/|<!--[\s\S]*?-->/g, (c) => c.replace(/[^\n]/g, ''))
  .replace(/(^|\s)\/\/.*$/gm, '$1');
const cyrillicLines = (code) => withoutComments(code).split('\n').flatMap((line, i) => (CYRILLIC.test(line) ? [`${i + 1}: ${line.trim()}`] : []));

test('no Cyrillic in what a visitor sees or hears', async () => {
  const files = ['index.html', ...new Bun.Glob('src/**/*.{ts,js,css,wgsl,html,json}').scanSync({ cwd: Bun.fileURLToPath(WEB) })];
  expect(files.length).toBeGreaterThan(50);
  const found = [];
  for (const file of files) {
    const code = await Bun.file(new URL(file.replaceAll('\\', '/'), WEB)).text();
    found.push(...cyrillicLines(code).map((line) => `${file}:${line}`));
  }
  expect(found).toEqual([]);
});

test('the search sees strings and skips comments', () => {
  const word = '\u0413\u0430\u0437';
  expect(cyrillicLines(`// ${word}\n/* ${word}\n${word} */\nlet a = 1; // ${word}`)).toEqual([]);
  expect(cyrillicLines(`\nh('a', { href: 'https://x/${word}' })`)).toHaveLength(1);
  expect(cyrillicLines(`/* a */ '${word}' // b`)).toHaveLength(1);
});

test('the page says it is English', async () => {
  expect(await Bun.file(new URL('index.html', WEB)).text()).toContain('<html lang="en">');
});
