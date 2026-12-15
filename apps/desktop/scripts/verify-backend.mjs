import fs from 'node:fs';
import path from 'node:path';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const scriptDirectory = path.dirname(fileURLToPath(import.meta.url));
const backendPath = path.resolve(scriptDirectory, '..', '..', '..', 'target', 'release', 'openrecover.exe');

let stats;
try {
  stats = fs.statSync(backendPath);
} catch {
  console.error(`Required release backend is missing: ${backendPath}`);
  console.error('Build and verify the Rust release executable before packaging.');
  process.exit(1);
}

if (!stats.isFile() || stats.size === 0) {
  console.error(`Required release backend is not a non-empty file: ${backendPath}`);
  process.exit(1);
}

console.log(`Verified package backend input: ${backendPath} (${stats.size} bytes)`);

const probe = spawnSync(backendPath, ['--version'], {
  encoding: 'utf8',
  shell: false,
  timeout: 10_000,
  windowsHide: true,
});

if (probe.error || probe.status !== 0) {
  console.error(`Required release backend cannot execute: ${backendPath}`);
  if (probe.error) console.error(probe.error.message);
  if (probe.stderr) console.error(probe.stderr.trim());
  process.exit(1);
}

console.log(probe.stdout.trim());
