import { execFileSync, spawnSync } from 'node:child_process';
import { chmodSync, copyFileSync, existsSync, mkdirSync, readdirSync, rmSync, statSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const target = process.env.TOTH_DESKTOP_TARGET || execFileSync('rustc', ['--print', 'host-tuple'], { encoding: 'utf8' }).trim();
const stage = join(root, 'target', 'desktop', 'stage');
const runtime = join(stage, 'runtime');
const isWindows = target.includes('windows');
const executableExtension = isWindows ? '.exe' : '';

function run(command, args, options = {}) {
  const result = spawnSync(command, args, { cwd: root, stdio: 'inherit', ...options });
  if (result.error) throw result.error;
  if (result.status !== 0) throw new Error(`${command} ${args.join(' ')} exited with status ${result.status}`);
}

function copyExecutable(source, destination) {
  if (!existsSync(source)) throw new Error(`required desktop executable is missing: ${source}`);
  mkdirSync(dirname(destination), { recursive: true });
  copyFileSync(source, destination);
  if (!isWindows) chmodSync(destination, 0o755);
}

function findExecutable(name) {
  const pathValue = process.env.PATH || '';
  const candidates = pathValue.split(isWindows ? ';' : ':').flatMap((entry) => {
    const base = join(entry, name);
    return isWindows ? [base, `${base}.exe`] : [base];
  });
  return candidates.find((candidate) => existsSync(candidate) && statSync(candidate).isFile());
}

function copyDirectory(source, destination) {
  if (!existsSync(source)) throw new Error(`required antiword resources are missing: ${source}`);
  mkdirSync(destination, { recursive: true });
  for (const entry of readdirSync(source, { withFileTypes: true })) {
    const sourcePath = join(source, entry.name);
    const destinationPath = join(destination, entry.name);
    if (entry.isDirectory()) copyDirectory(sourcePath, destinationPath);
    else copyFileSync(sourcePath, destinationPath);
  }
}

rmSync(stage, { recursive: true, force: true });
mkdirSync(runtime, { recursive: true });

// Always force recompiling httpapi to re-embed fresh frontend/dist
run('cargo', ['clean', '-p', 'toth-httpapi', '--target', target], { env: process.env });

const cargoArgs = ['build', '--release', '--locked', '-p', 'toth-cli', '--bin', 'toth', '--target', target];
run('cargo', cargoArgs, { env: { ...process.env, CARGO_BUILD_JOBS: process.env.CARGO_BUILD_JOBS || '3' } });
copyExecutable(join(root, 'target', target, 'release', `toth${executableExtension}`), join(runtime, `toth${executableExtension}`));

const antiword = process.env.TOTH_ANTIWORD_BIN || findExecutable(isWindows ? 'antiword.exe' : 'antiword') || [
  '/usr/lib/Toth/runtime/antiword',
  '/usr/local/bin/antiword',
].find((candidate) => existsSync(candidate) && statSync(candidate).isFile());
if (antiword) {
  copyExecutable(antiword, join(runtime, `antiword${executableExtension}`));
  const antiwordHome = process.env.TOTH_ANTIWORD_HOME || [
    join(dirname(antiword), 'Resources'),
    join(dirname(antiword), 'resources'),
    join(dirname(antiword), 'antiword-resources'),
    '/usr/share/antiword',
    '/usr/local/share/antiword',
    '/usr/lib/Toth/runtime/antiword-resources',
  ].find((candidate) => existsSync(candidate) && statSync(candidate).isDirectory());
  if (antiwordHome) {
    copyDirectory(antiwordHome, join(runtime, 'antiword-resources'));
  }
} else {
  mkdirSync(join(runtime, 'antiword-resources'), { recursive: true });
}

console.log(`Staged Toth desktop runtime for ${target} in ${stage}`);
