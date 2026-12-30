// The port folders `ports/<device>-<version>/` as text: the logic of the one TypeScript reader (the file sources are ports-node.ts and ports-vite.ts;
// the Python and Rust owners are tools/patchkit/port_files.py and packages/patchkit-firmware/src/port.rs). `port.toml` holds `[port]`, `[limits]` and the
// regions; every other `.toml` of the folder (`dsp/` included) holds the anchors and hooks of one concern. Nothing else reads `ports/`
// (tools/nx/check-port-readers.mjs).
import { parse } from 'smol-toml';

export const PORT_FILE = 'port.toml';

/** The folder of a device's port at a firmware version (`<id>-<version>`); `version` may be a glob (`*`: every port of the device). The one place that pairs a device id with its folder name. */
export const portFolder = (id: string, version: string): string => `${id}-${version}`;

/** The files of one port folder by path relative to the folder (`port.toml`, `usb.toml`, `dsp/fx.toml`). */
export type PortFiles = Readonly<Record<string, string>>;

/** A port file that is required and absent, or a port that cannot be read. The message names the port and the file. */
export class PortFileError extends Error {}

/** The file stem (relative to the port folder, no `.toml`) of an anchor or hook name: `cf.usb.fn.x` is `usb`, `dsp.fx.value.y` is `dsp/fx`, `cf.main` is `main`. */
export function concernOf(name: string): string {
  const [cpu, concern] = name.split('.');
  if (!concern || (cpu !== 'cf' && cpu !== 'dsp')) throw new PortFileError(`${name}: not a <cpu>.<concern>... name`);
  return cpu === 'dsp' ? `dsp/${concern}` : concern;
}

/** The file names of a port, `port.toml` first and the rest in path order. */
export function fileNamesOf(files: PortFiles): string[] {
  return [
    PORT_FILE,
    ...Object.keys(files)
      .filter((f) => f !== PORT_FILE)
      .toSorted(),
  ];
}

/** One concern file of port `id`. A required file that is absent is an error naming the port and the file; `optional: true` gives undefined instead. */
export function concernText(id: string, files: PortFiles, concern: string, optional?: false): string;
export function concernText(id: string, files: PortFiles, concern: string, optional: boolean): string | undefined;
export function concernText(id: string, files: PortFiles, concern: string, optional = false): string | undefined {
  const text = files[`${concern}.toml`];
  if (text === undefined && !optional) throw new PortFileError(`port ${id}: ${concern}.toml is missing`);
  return text;
}

/** An anchor or hook name that two files of one port both declare is an error: which one a reader found would depend on the file order. */
export function checkNoDuplicates(id: string, files: PortFiles): void {
  const seen = new Map<string, string>();
  for (const file of fileNamesOf(files)) {
    const doc = parse(files[file]!) as { anchor?: { name: string }[]; hook?: { name: string }[] };
    for (const kind of ['anchor', 'hook'] as const)
      for (const { name } of doc[kind] ?? []) {
        const key = `${kind} ${name}`;
        const first = seen.get(key);
        if (first !== undefined)
          throw new PortFileError(`port ${id}: ${kind} \`${name}\` is declared in ${first} and in ${file}`);
        seen.set(key, file);
      }
  }
}

/** The files of the port joined, `port.toml` first: a TOML document that parses as the whole port. Duplicates are an error. */
export function portText(id: string, files: PortFiles): string {
  if (!(PORT_FILE in files)) throw new PortFileError(`port ${id}: ${PORT_FILE} is missing`);
  checkNoDuplicates(id, files);
  return fileNamesOf(files)
    .map((f) => files[f]!)
    .join('\n');
}
