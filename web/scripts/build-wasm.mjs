// Compiles the two wasm modules and copies them to web/public/wasm. Honours CARGO_TARGET_DIR.
import { execFileSync } from 'node:child_process';
import { copyFileSync, mkdirSync } from 'node:fs';
import { homedir } from 'node:os';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const web = dirname(dirname(fileURLToPath(import.meta.url)));
const root = dirname(web);
const target = 'wasm32-unknown-unknown';
// One codegen unit: the module is a fifth smaller, and which small functions are inlined no longer depends on how the crate
// happens to be cut. Only here, because native release builds (lint, preview) would compile longer for nothing.
const env = { ...process.env, CARGO_PROFILE_RELEASE_CODEGEN_UNITS: '1' };
const cargo = (args, stdio) => execFileSync('cargo', args, { cwd: root, stdio, env, maxBuffer: 1 << 28 });

// Panic messages carry the paths of the source files. The page is public: no home folder of whoever builds it may stand in it.
const home = process.env.CARGO_HOME ?? join(homedir(), '.cargo');
const remap = `target.${target}.rustflags=${JSON.stringify([`--remap-path-prefix=${home}=/cargo`, `--remap-path-prefix=${root}=/svj`])}`;

cargo(['build', '--config', remap, '--release', '--target', target, '-p', 'svj-wasm', '-p', 'svj-audio'], 'inherit');
const meta = JSON.parse(cargo(['metadata', '--format-version', '1', '--no-deps'], ['ignore', 'pipe', 'inherit']));
const out = join(web, 'public', 'wasm');
mkdirSync(out, { recursive: true });
for (const name of ['svj_wasm.wasm', 'svj_audio.wasm']) {
  copyFileSync(join(meta.target_directory, target, 'release', name), join(out, name));
}
