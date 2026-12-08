// Compiles rust/leeslamp-core to wasm32-unknown-unknown release and copies it to wasm/leeslamp_core.wasm.
import { spawnSync } from 'node:child_process';
import { copyFileSync, mkdirSync, statSync } from 'node:fs';
import { join, resolve } from 'node:path';

const root = resolve(import.meta.dirname, '..');
const rustDir = join(root, 'rust');
const outDir = join(root, 'wasm');
mkdirSync(outDir, { recursive: true });

const build = spawnSync('cargo', ['build', '--release', '--target', 'wasm32-unknown-unknown'], {
    cwd: rustDir,
    stdio: 'inherit',
});
if (build.status !== 0) process.exit(build.status ?? 1);

const src = join(rustDir, 'target', 'wasm32-unknown-unknown', 'release', 'leeslamp_core.wasm');
const dst = join(outDir, 'leeslamp_core.wasm');
copyFileSync(src, dst);
const bytes = statSync(dst).size;
console.log(`Built ${dst} (${(bytes / 1024).toFixed(1)} KiB)`);
