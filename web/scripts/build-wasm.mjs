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
// Level 2 builds the same car to the last byte, as fast as level 3, in 0.14 MB less (compressed); level "s" saves 0.36 MB, but the body then
// takes 18 s instead of 5 (2026-12-28). The sound has to keep up with the loudspeakers and stays at 3. Without the names of functions: 25 KB.
const env = { ...process.env, CARGO_PROFILE_RELEASE_CODEGEN_UNITS: '1', CARGO_PROFILE_RELEASE_OPT_LEVEL: '2', CARGO_PROFILE_RELEASE_STRIP: 'symbols' };
const cargo = (args, stdio) => execFileSync('cargo', args, { cwd: root, stdio, env, maxBuffer: 1 << 28 });

// Panic messages carry the paths of the source files. The page is public: no home folder of whoever builds it may stand in it.
const home = process.env.CARGO_HOME ?? join(homedir(), '.cargo');
const remap = `target.${target}.rustflags=${JSON.stringify([`--remap-path-prefix=${home}=/cargo`, `--remap-path-prefix=${root}=/svj`])}`;

cargo(['build', '--config', remap, '--config', 'profile.release.package.svj-audio.opt-level=3', '--release', '--target', target, '-p', 'svj-wasm', '-p', 'svj-audio'], 'inherit');
const meta = JSON.parse(cargo(['metadata', '--format-version', '1', '--no-deps'], ['ignore', 'pipe', 'inherit']));
const out = join(web, 'public', 'wasm');
mkdirSync(out, { recursive: true });
for (const name of ['svj_wasm.wasm', 'svj_audio.wasm']) {
  copyFileSync(join(meta.target_directory, target, 'release', name), join(out, name));
}
