// Node reader of the port folders (`ports/<device>-<version>/`): the one TypeScript reader that touches the file system; see ports.ts.
import { existsSync, readdirSync, readFileSync } from 'node:fs';
import { join, relative } from 'node:path';
import { fileURLToPath } from 'node:url';
import { stockFirmware, type Registry } from './parse.ts';
import {
  PORT_FILE,
  PortFileError,
  concernText,
  fileNamesOf,
  portFolder,
  portText as joined,
  type PortFiles,
} from './ports.ts';

export * from './ports.ts';

const repoRoot = fileURLToPath(new URL('../../..', import.meta.url));
const repoPorts = join(repoRoot, 'ports');

/** The ports of `dir` (default: `ports/`): the folders that hold a `port.toml`, sorted. The declarations (`ports/fw`) and bindings are no port. */
export function portIds(dir: string = repoPorts): string[] {
  return readdirSync(dir, { withFileTypes: true })
    .filter((e) => e.isDirectory() && existsSync(join(dir, e.name, PORT_FILE)))
    .map((e) => e.name)
    .toSorted();
}

const tomlPathsOf = (dir: string, prefix = ''): string[] =>
  readdirSync(dir, { withFileTypes: true }).flatMap((e) =>
    e.isDirectory()
      ? tomlPathsOf(join(dir, e.name), `${prefix}${e.name}/`)
      : e.name.endsWith('.toml')
        ? [`${prefix}${e.name}`]
        : [],
  );

/** The absolute paths of the files of port `id`, `port.toml` first. A port that is not there is an error. */
export function portFilePaths(id: string, dir: string = repoPorts): string[] {
  const folder = join(dir, id);
  if (!existsSync(join(folder, PORT_FILE)))
    throw new PortFileError(`port ${id}: ${join(folder, PORT_FILE)} is missing`);
  const names = tomlPathsOf(folder);
  return fileNamesOf(Object.fromEntries(names.map((n) => [n, '']))).map((n) => join(folder, n));
}

/** The files of port `id` by path relative to its folder. */
export function readPort(id: string, dir: string = repoPorts): PortFiles {
  const folder = join(dir, id);
  return Object.fromEntries(
    portFilePaths(id, dir).map((p) => [relative(folder, p).split('\\').join('/'), readFileSync(p, 'utf8')]),
  );
}

/** The whole port as one TOML text (`port.toml` first); two files that declare the same anchor or hook are an error. */
export const portText = (id: string, dir?: string): string => joined(id, readPort(id, dir));

/** One concern file of port `id` (`usb`, `dsp/fx`). Required by default: a missing file is an error naming the port and the file; `optional: true` gives undefined. */
export function portConcern(id: string, concern: string, optional?: false, dir?: string): string;
export function portConcern(id: string, concern: string, optional: boolean, dir?: string): string | undefined;
export function portConcern(id: string, concern: string, optional = false, dir?: string): string | undefined {
  return concernText(id, readPort(id, dir), concern, optional);
}

/**
 * The files of the ports the acceptance tests read, as repository-relative paths: for each device with `[acceptance]`, the port of its acceptance
 * firmware (`<device>-<version>`); with `device`, only that device's. The card cache hashes exactly these, and so can an Nx key; no other list of them exists.
 */
export function acceptancePortFiles(registry: Registry, root: string = repoRoot, device?: string): string[] {
  return registry.devices
    .filter((d) => d.acceptance && (device === undefined || d.id === device))
    .flatMap((d) => {
      const version = stockFirmware(d)?.version;
      return version
        ? portFilePaths(portFolder(d.id, version), join(root, 'ports')).map((p) =>
            relative(root, p).split('\\').join('/'),
          )
        : [];
    });
}
