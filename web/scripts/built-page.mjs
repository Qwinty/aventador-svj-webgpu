// What the build adds to the page once its files exist: the share data's full address, the true sizes for the About card, and a look
// at every file: nothing but code, the fonts and one share picture may be there, and all of it stays under the limit.
import { readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { extname, join } from 'node:path';
import { gzipSync } from 'node:zlib';
import { SHARE_PICTURE, SITE } from '../src/links.ts';

/** Of all files the running page can load, gzipped. */
export const LIMIT = 2_000_000;
const COMPUTED = ['.html', '.js', '.css', '.wasm', '.json', '.svg'];
const FONTS = '.woff2';
/** For the host, which does not serve it. */
const HEADERS = '/_headers';

/** Models, pictures and sounds that have no business in the build. */
export const strangers = (names) =>
  [...names].filter((name) => name !== SHARE_PICTURE && name !== HEADERS && extname(name) !== FONTS && !COMPUTED.includes(extname(name)));

const kindOf = (name) =>
  name.endsWith('/svj_wasm.wasm') ? 'geometry' : name.endsWith('/svj_audio.wasm') ? 'sound' : name.endsWith('.js') ? 'code' : name.endsWith(FONTS) ? 'fonts' : 'rest';

/** `files`: contents by name, `/index.html`. The share picture does not count: only social networks and browsers without WebGPU load it.
 *  What it gives is `Sizes` in src/ui/sizes.ts. */
export function sizesOf(files) {
  const sizes = { geometry: 0, sound: 0, code: 0, fonts: 0, rest: 0, total: 0 };
  for (const [name, data] of files) {
    if (name === SHARE_PICTURE || name === HEADERS) continue;
    const bytes = gzipSync(data, { level: 9 }).length;
    sizes[kindOf(name)] += bytes;
    sizes.total += bytes;
  }
  return sizes;
}

const PLACE = /(<script type="application\/json" id="sizes">)[^<]*(<\/script>)/;
export function withSizes(html, sizes) {
  if (!PLACE.test(html)) throw new Error('index.html has no place for the sizes.');
  return html.replace(PLACE, (_, before, after) => before + JSON.stringify(sizes) + after);
}

/** The sizes stand in one of the files they count, so they are written until they are right. */
export function weighed(files) {
  const page = new TextDecoder().decode(files.get('/index.html'));
  // The page names its own size. With some packers no number fits itself and two take turns: a space more, and one does.
  for (let spaces = 0; spaces < 32; spaces++) {
    let html = page + ' '.repeat(spaces);
    let sizes = sizesOf(files);
    for (let turn = 0; turn < 20; turn++) {
      html = withSizes(html, sizes);
      const now = sizesOf(new Map(files).set('/index.html', new TextEncoder().encode(html)));
      if (now.total === sizes.total) return { html, sizes };
      sizes = now;
    }
  }
  throw new Error('The page finds no size that is its own.');
}

const read = (folder) => new Map(readdirSync(folder, { recursive: true, withFileTypes: true })
  .filter((entry) => entry.isFile())
  .map((entry) => join(entry.parentPath, entry.name))
  .map((path) => [path.slice(folder.length).replaceAll('\\', '/'), readFileSync(path)]));

/** The vite plugin. */
export const builtPage = () => ({
  name: 'svj-built-page',
  transformIndexHtml: { order: 'pre', handler: (html) => html.replaceAll('%SITE%', SITE) },
  writeBundle: {
    order: 'post',
    sequential: true,
    handler({ dir }) {
      const files = read(dir);
      const found = strangers(files.keys());
      if (found.length > 0) this.error(`Everything seen or heard is computed; these files may not be in the build: ${found.join(', ')}`);
      if (!files.has(SHARE_PICTURE)) this.error(`${SHARE_PICTURE} is missing: python tools/share_picture.py`);
      if (!files.has(HEADERS)) this.error(`${HEADERS} is missing: without it Cloudflare does not isolate the page, and nothing runs.`);
      const { html, sizes } = weighed(files);
      writeFileSync(join(dir, 'index.html'), html);
      if (sizes.total >= LIMIT) this.error(`The page takes ${sizes.total} bytes gzipped, the limit is ${LIMIT}.`);
      this.info(`${sizes.total} bytes gzipped, all files of the page`);
      if (!SITE) this.warn('SITE in src/links.ts is empty: social networks will not find the share picture. Set the public address before publishing.');
    },
  },
});
