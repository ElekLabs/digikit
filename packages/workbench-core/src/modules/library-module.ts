// A library module from the bytes of a built .dkm (or from the manifest of a source module that is not compiled yet).
import { DkError, fileHashHex, fmtVersion } from '@digi/dk-session';
import type { ManifestNeed } from '../library/manifest.ts';
import { KIND_FOLDER, modulePath, type Group } from './module-path.ts';
import { ROLE_PORT, type HeaderReader } from './header-reader.ts';
import { type Needs } from './fit.ts';
import type { BuiltModule, HeaderInfo, InstallableModule, LibraryModule } from './transfer-types.ts';

/** Whether the module has a file that can be written to a card. */
export const isBuilt = <M extends LibraryModule>(m: M): m is M & BuiltModule => m.bytes !== undefined;

/** The header fields of a .dkm (its first 0xa0 bytes, or the whole file for the group); null when the bytes are not one. A port file (role 2) is not a module or a service: null. */
export function headerInfo(reader: HeaderReader, h: Uint8Array): HeaderInfo | null {
  const d = reader.header(h);
  if (!d || d.role === ROLE_PORT) return null;
  return { name: d.name, version: fmtVersion(d.version), group: d.group, size: d.size };
}

/** The path a module had before the kind folders: `modules/<last part of the id>.dkm`. */
export const flatModulePath = (id: string): string => `modules/${id.split('/').pop()}.dkm`;

/** A `LibraryModule` from the bytes of a built .dkm; null when they are not one. `needsOf` infers the needs from the whole file (`DkNeeds.of`, dkneeds.ts:
 * patchkit.wasm); without it the module has none and no fit verdict. */
export async function libraryModule(
  reader: HeaderReader,
  bytes: Uint8Array,
  needsOf?: (file: Uint8Array) => Needs | null,
): Promise<BuiltModule | null> {
  const h = headerInfo(reader, bytes);
  if (!h) return null;
  const { group, ...head } = h;
  const fields = {
    ...head,
    needs: needsOf?.(bytes) ?? null,
    id: h.name,
    label: h.name.split('/').pop() ?? h.name,
    test: h.name.startsWith('test/'),
    hash: fileHashHex(bytes),
    file_size: bytes.length,
    bytes,
  };
  // unknown type: no card path to expect
  if (group === null) return { ...fields, group };
  let path: string;
  let path_error: string | undefined;
  try {
    path = modulePath(h.name, group);
  } catch (e) {
    if (!(e instanceof DkError)) throw e;
    path = `modules/${KIND_FOLDER[group === 'Services' ? 'Tools' : group]}/${h.name.replace(/\//g, '-')}.dkm`;
    path_error = e.message;
  }
  return { ...fields, group, path, ...(path_error ? { path_error } : {}) };
}

/** The row of a source module that is not compiled yet: the fields its manifest gives, no bytes. The install compiles it for the device. */
export function uncompiledModule(u: {
  id: string;
  version: string;
  group: Group;
  needs: ManifestNeed[];
  /** The platform modules the manifest requires (`ModuleManifest.requires`). */
  requires: string[];
  /** The size of the cached build, 0 when there is none. */
  size?: number;
}): InstallableModule {
  let path: string;
  let path_error: string | undefined;
  try {
    path = modulePath(u.id, u.group);
  } catch (e) {
    if (!(e instanceof DkError)) throw e;
    path = `modules/${KIND_FOLDER[u.group === 'Services' ? 'Tools' : u.group]}/${u.id.replace(/\//g, '-')}.dkm`;
    path_error = e.message;
  }
  return {
    name: u.id,
    version: u.version,
    group: u.group,
    size: 0,
    needs: null,
    id: u.id,
    label: u.id.split('/').pop() ?? u.id,
    test: u.id.startsWith('test/'),
    path,
    ...(path_error ? { path_error } : {}),
    hash: '',
    file_size: u.size ?? 0,
    uncompiled: { needs: u.needs, requires: u.requires },
  };
}
