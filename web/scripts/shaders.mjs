// Compiles every shader as the page joins it, with the compiler of Chrome (Dawn) and without a graphics card. On purpose with
// the Dawn of September 2025 (webgpu 0.3.8): a newer one takes what Safari, Firefox and Chrome before 144 refuse. Part of
// `bun run typecheck`. In Node, because Dawn's module crashes Bun 1.3; through Vite, so that the page's own code does the joining.
import { readdirSync, readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { createServer } from 'vite';
import { create } from 'webgpu';

const web = dirname(dirname(fileURLToPath(import.meta.url)));
const vite = await createServer({ root: web, configFile: false, logLevel: 'error', appType: 'custom', server: { middlewareMode: true, hmr: false, ws: false, watch: null }, optimizeDeps: { noDiscovery: true } });
const [{ SOURCES, source }, { bakerCode, PLAIN_CORNERS }, { SHARES, fadeCode }, { smallCode }, { SMALL_CORNERS }, winter] = await Promise.all(
  ['gpu/shaders', 'gpu/baked', 'gpu/shares', 'small/shader', 'small/car', 'winter/shaders'].map((file) => vite.ssrLoadModule(`/src/${file}.ts`)),
);
/** By what the page hands to `Gpu.module`. */
const joined = {
  ...Object.fromEntries(SOURCES.map((name) => [`source('${name}')`, source(name)])),
  smallCode,
  fadeCode,
  ...winter,
  'host.code': [winter.winterCode, winter.winterSmallCode],
  'bakerCode(corners, result)': [bakerCode(PLAIN_CORNERS), bakerCode(PLAIN_CORNERS, SHARES), bakerCode(SMALL_CORNERS)],
};

let wrong = 0;
const complain = (text) => { wrong += 1; console.error(text); };

for (const file of readdirSync(join(web, 'src'), { recursive: true }).filter((name) => name.endsWith('.ts'))) {
  for (const call of readFileSync(join(web, 'src', file), 'utf8').split(/\.module\('[^']+', /).slice(1)) {
    if (!Object.keys(joined).some((code) => call.startsWith(`${code})`))) complain(`${file}: scripts/shaders.mjs does not know ${call.split('\n')[0]}`);
  }
}

// Dawn lives only as long as somebody holds what `create` returns: without a global the check crashed one time in ten.
globalThis.dawn = create(['backend=null']);
const adapter = await globalThis.dawn.requestAdapter();
const device = await adapter.requestDevice({ requiredFeatures: [...adapter.features] });
// The messages below say the same, with the line they mean.
device.addEventListener('uncapturederror', (event) => event.preventDefault());
let count = 0;
for (const [name, codes] of Object.entries(joined)) {
  for (const code of [codes].flat()) {
    count += 1;
    device.pushErrorScope('validation');
    const { messages } = await device.createShaderModule({ label: name, code }).getCompilationInfo();
    await device.popErrorScope();
    for (const { type, lineNum, linePos, message } of messages) {
      if (type === 'error') complain(`${name}:${lineNum}:${linePos} ${message}\n  ${code.split('\n')[lineNum - 1]}`);
    }
  }
}
console.log(`${count} shaders compiled, ${wrong} errors`);
// Dawn keeps Node alive.
process.exit(wrong ? 1 : 0);
