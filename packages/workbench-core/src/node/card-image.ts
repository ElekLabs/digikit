import { createHash } from 'node:crypto';
import { execFile } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { promisify } from 'node:util';
import { SYSTEM_PACKAGE_PATH } from '../runtime/system-package.ts';

const exec = promisify(execFile);

type SeedFile = { name: string } & ({ file: string } | { bytes: Uint8Array });

interface CardImage {
  root: string;
  device: string;
  output: string;
  syx?: string;
  folder?: string;
  store?: readonly SeedFile[];
  drive?: readonly SeedFile[];
  systemPackage?: string;
  selection?: readonly string[];
  /** A caller-owned directory to keep for inspection. Otherwise a private seed is cleaned up. */
  seed?: string;
  timeoutMs?: number;
}

export function plusdrivePath(root: string): string {
  return (
    process.env.DIGI_PLUSDRIVE ||
    path.join(root, 'dist/plusdrive', process.platform === 'win32' ? 'plusdrive.exe' : 'plusdrive')
  );
}

export function systemPackagePath(root: string): string {
  return path.join(root, 'dist/syspkg/runtime/system.dksp');
}

function writeSeedFile(root: string, entry: SeedFile): void {
  const target = path.join(root, entry.name);
  fs.mkdirSync(path.dirname(target), { recursive: true });
  // a temp file in the same folder, renamed into place: a reader never sees a partial file
  const tmp = `${target}.${process.pid}.tmp`;
  try {
    if ('file' in entry) fs.copyFileSync(entry.file, tmp);
    else fs.writeFileSync(tmp, entry.bytes);
    fs.renameSync(tmp, target);
  } catch (error) {
    fs.rmSync(tmp, { force: true });
    throw error;
  }
}

export function installSystemPackage(seed: string, file: string): void {
  if (!fs.existsSync(file)) throw new Error(`missing ${file}: run nx run core/runtime:package`);
  writeSeedFile(path.join(seed, 'digikit'), { name: SYSTEM_PACKAGE_PATH, file });
}

/** The package inside the built image must be the file it was built from (size and sha256); a mismatch fails and the caller stores nothing. */
async function verifyPackageInImage(options: CardImage, output: string): Promise<void> {
  const want = fs.readFileSync(options.systemPackage!);
  const { stdout } = await exec(
    plusdrivePath(options.root),
    ['store', 'ls', output, '--device', options.device, '--cat', SYSTEM_PACKAGE_PATH],
    { cwd: options.root, encoding: 'buffer', maxBuffer: want.length + (1 << 20) },
  );
  const sha = (b: Uint8Array) => createHash('sha256').update(b).digest('hex');
  if (stdout.length !== want.length || sha(stdout) !== sha(want))
    throw new Error(
      `${output}: the system package in the built card (${stdout.length} bytes, sha256 ${sha(stdout)}) is not ${options.systemPackage} (${want.length} bytes, sha256 ${sha(want)})`,
    );
}

/** Assemble a fresh base image. PlusDrive owns the verified superblock; callers own overlays and boot behavior. */
export async function buildCardImage(options: CardImage): Promise<{ stdout: string; stderr: string }> {
  const { root, device, output, syx, folder, systemPackage, selection } = options;
  const seed = options.seed ?? fs.mkdtempSync(path.join(os.tmpdir(), 'digi-card-seed-'));
  try {
    if (options.seed) {
      fs.mkdirSync(path.dirname(seed), { recursive: true });
      fs.mkdirSync(seed);
    }
    if (folder) fs.cpSync(folder, seed, { recursive: true });
    else fs.mkdirSync(path.join(seed, 'digikit'));
    if (systemPackage) installSystemPackage(seed, systemPackage);
    for (const entry of options.store ?? []) writeSeedFile(path.join(seed, 'digikit'), entry);
    for (const entry of options.drive ?? []) writeSeedFile(seed, entry);
    if (selection !== undefined)
      writeSeedFile(path.join(seed, 'digikit'), {
        name: 'selection.txt',
        bytes: Buffer.from(selection.join('\n') + '\n'),
      });
    fs.mkdirSync(path.dirname(output), { recursive: true });
    const { stdout, stderr } = await exec(
      plusdrivePath(root),
      ['build', seed, '-o', output, '--device', device, ...(syx ? ['--syx', syx] : ['--no-project'])],
      { cwd: root, timeout: options.timeoutMs ?? 60_000 },
    );
    if (systemPackage) await verifyPackageInImage(options, output);
    return { stdout, stderr };
  } finally {
    if (!options.seed) fs.rmSync(seed, { recursive: true, force: true });
  }
}
