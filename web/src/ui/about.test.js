// What the page says about itself is true: sizes from the files of the build, nothing ready-made among them, the frame rate.
import { expect, test } from 'bun:test';
import { existsSync, readdirSync, readFileSync, statSync } from 'node:fs';
import { gzipSync } from 'node:zlib';
import { strangers, weighed } from '../../scripts/built-page.mjs';
import { SHARE_PICTURE, SITE } from '../links';
import { rendererWords, triangles } from './about';
import { fpsWords } from './fps';
import { inWords } from './sizes';

const WEB = Bun.fileURLToPath(new URL('../../', import.meta.url));
const bytes = (text) => new TextEncoder().encode(text);
const HTML = '<p>page</p><script type="application/json" id="sizes"></script>';
const FILES = new Map([
  ['/index.html', bytes(HTML)], ['/wasm/svj_wasm.wasm', bytes('car'.repeat(999))], ['/wasm/svj_audio.wasm', bytes('sound')], ['/assets/index-1.js', bytes('code')],
  ['/assets/small-1.js', bytes('more')], ['/assets/saira-1.woff2', bytes('font')], ['/assets/index-1.css', bytes('style')], [SHARE_PICTURE, bytes('picture')],
]);
const packed = (data) => gzipSync(data, { level: 9 }).length;

test('the sizes are those of the files, the page that names them included', () => {
  const { html, sizes } = weighed(FILES);
  expect(JSON.parse(html.match(/id="sizes">(.*)<\/script>/)[1])).toEqual(sizes);
  const { geometry, sound, code, fonts, rest, total } = sizes;
  expect(geometry).toBe(packed(FILES.get('/wasm/svj_wasm.wasm')));
  expect(code).toBe(packed(bytes('code')) + packed(bytes('more')));
  expect(rest).toBe(packed(bytes(html)) + packed(bytes('style')));
  expect(geometry + sound + code + fonts + rest).toBe(total);
  // The share picture is not one of them.
  const without = new Map(FILES);
  without.delete(SHARE_PICTURE);
  expect(weighed(without).sizes).toEqual(sizes);
});

test('models, pictures and sounds are found in a build', () => {
  expect(strangers(FILES.keys())).toEqual([]);
  const bad = ['/car.glb', '/assets/paint.png', '/sky.hdr', '/v12.mp3', '/other.jpg', '/assets/og-preview.jpg'];
  expect(strangers([...FILES.keys(), ...bad])).toEqual(bad);
});

test('none lies among what the build takes over, and only the page without WebGPU shows the share picture', () => {
  const list = (folder) => readdirSync(`${WEB}${folder}`, { recursive: true }).map((name) => `/${name.replaceAll('\\', '/')}`).filter((name) => statSync(`${WEB}${folder}${name}`).isFile());
  expect(strangers(list('public'))).toEqual([]);
  expect(statSync(`${WEB}public${SHARE_PICTURE}`).size).toBeLessThanOrEqual(250_000);
  const users = list('src').filter((name) => /\.(ts|css)$/.test(name) && /SHARE_PICTURE|og-preview/.test(readFileSync(`${WEB}src${name}`, 'utf8')));
  expect(users.sort()).toEqual(['/links.ts', '/ui/fallback.ts']);
  // The build refuses to end otherwise, and above the limit; here only if there is one. (Bun packs worse than Node, so no sizes here.)
  if (existsSync(`${WEB}dist/index.html`)) expect(strangers(list('dist'))).toEqual([]);
});

test('the host isolates every path and is told once for each how long to keep it', () => {
  const rules = new Map();
  let path = '';
  for (const line of readFileSync(`${WEB}public/_headers`, 'utf8').split('\n').filter((l) => l.trim() && !l.startsWith('#'))) {
    if (line.startsWith('/')) rules.set(path = line.trim(), []);
    else rules.get(path).push(line.trim());
  }
  const given = (address) => [...rules].filter(([rule]) => (rule.endsWith('*') ? address.startsWith(rule.slice(0, -1)) : address === rule)).flatMap(([, headers]) => headers);
  const again = 'Cache-Control: public, max-age=0, must-revalidate';
  const cached = { '/': again, '/index.html': again, '/wasm/svj_wasm.wasm': again, [SHARE_PICTURE]: again, '/assets/index-1.js': 'Cache-Control: public, max-age=31536000, immutable' };
  for (const [address, keeps] of Object.entries(cached)) {
    expect(given(address).sort()).toEqual([keeps, 'Cross-Origin-Embedder-Policy: require-corp', 'Cross-Origin-Opener-Policy: same-origin']);
  }
});

test('the share data have whole addresses', () => {
  expect(SITE).toMatch(/^https:\/\/[a-z.]+[a-z]$/);
  const page = readFileSync(`${WEB}index.html`, 'utf8');
  for (const name of ['og:url', 'og:image', 'twitter:image']) expect(page).toMatch(new RegExp(`"${name}" content="%SITE%/`));
});

test('numbers in words', () => {
  expect([1_941_048, 512_345, 34_983, 99_960].map(inWords)).toEqual(['1.94 MB', '512 KB', '35.0 KB', '100.0 KB']);
  expect(triangles(6_640_123)).toBe('6.64 million');
  expect([rendererWords(true, true), rendererWords(true, false), rendererWords(false, false)]).toEqual(['Desktop WebGPU + progressive path tracer', 'Desktop WebGPU, real time', 'Small / mobile WebGPU']);
});

test('the frame rate, and rest', () => {
  // The time from one picture to the next, not what the graphics card works on it.
  expect(fpsWords({ fps: 44.4, ms: 0.9 })).toBe('44 FPS · 22.5 ms');
  expect(fpsWords({ fps: 0, ms: 0 })).toBe('At rest');
});
