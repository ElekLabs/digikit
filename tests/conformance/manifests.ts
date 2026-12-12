import fs from 'node:fs';
import path from 'node:path';
import { parse } from 'smol-toml';

export interface RuntimeModule {
  id: string;
  /** SDK contract slot the module fills: 1 machine, 2 effect, 3 tool or LFO shape pack. */
  contract: 1 | 2 | 3;
  /** Whether the module carries a DSP image (a dynamic machine or effect). */
  dsp: boolean;
  type: 'machine' | 'fx' | 'tool' | 'lfo-shape';
  /** Follow the owning module's pack devices; absent or empty means both. */
  ports?: string[];
  /** `[conformance] patch_set` of module.toml: the patch set of the device image the cell boots; absent means the default (`emulator`). */
  patchSet?: string;
  /** `[conformance] upload = true` of module.toml: the cell sends this module over USB; every other cell starts on a card that holds it (tests/conformance/load-card.ts). One module of the repository sets it. */
  upload?: boolean;
}

/** The `[module]` table of a module.toml as flat key -> raw value text (only the keys read below). */
function moduleTable(text: string): Map<string, string> {
  const out = new Map<string, string>();
  let inModule = false;
  for (const line of text.split('\n')) {
    const header = /^\s*\[+([^\]]+)\]+/.exec(line);
    if (header) {
      inModule = header[1] === 'module';
      continue;
    }
    const pair = inModule ? /^(\w+)\s*=\s*(.*?)\s*(?:#.*)?$/.exec(line) : null;
    if (pair) out.set(pair[1]!, pair[2]!);
  }
  return out;
}

/**
 * `[conformance] patch_set` of a parsed module.toml: the one reader, for this loader and for the cell key (tools/nx/modules.mjs, which
 * checks the name against devices/*.toml). It stays a field because `requires` does not imply it: the `emulator` set carries core/usb-bulk
 * too, and what sets the `device` set apart (core/plusdrive-write) is no `requires` of usb-fast.
 */
export function conformancePatchSet(doc: Record<string, unknown>, manifest: string): string | undefined {
  const value = (doc.conformance as { patch_set?: unknown } | undefined)?.patch_set;
  if (value !== undefined && typeof value !== 'string') throw new Error(`${manifest}: [conformance] patch_set must be a string`);
  return value;
}

function readModule(manifest: string, scoped = false): RuntimeModule | undefined {
  const text = fs.readFileSync(manifest, 'utf8');
  // Keep the legacy full scan's eligibility rules; scoped manifests get strict TOML validation up front.
  const legacy = scoped ? undefined : moduleTable(text);
  const table = legacy
    ? {
        id: legacy.get('id')?.replaceAll('"', ''),
        type: legacy.get('type')?.replaceAll('"', ''),
        dynamic: legacy.get('dynamic') === 'true',
        host: legacy.get('host') === 'true',
        ports: undefined,
      }
    : parse(text).module;
  if (!table || typeof table !== 'object' || Array.isArray(table) || table instanceof Date) {
    throw new Error(`${manifest}: missing [module] table`);
  }
  const { id, type, dynamic, host } = table;
  const shipsCode = type === 'tool' || type === 'lfo-shape';
  if (!(dynamic === true || host === true || shipsCode)) return;
  if (type !== 'machine' && type !== 'fx' && !shipsCode) return;
  if (typeof id !== 'string' || !/^[^/\s]+\/[^/\s]+$/.test(id)) {
    throw new Error(`${manifest}: invalid module id`);
  }
  const ports = scoped ? table.ports : (parse(text).module as { ports?: unknown } | undefined)?.ports;
  if (ports !== undefined && (!Array.isArray(ports) || !ports.every((port) => typeof port === 'string'))) {
    throw new Error(`${manifest}: ports must be an array of strings`);
  }
  const doc = parse(text);
  const patchSet = conformancePatchSet(doc, manifest);
  const upload = (doc.conformance as { upload?: unknown } | undefined)?.upload;
  if (upload !== undefined && typeof upload !== 'boolean') throw new Error(`${manifest}: [conformance] upload must be a boolean`);
  return {
    id,
    type,
    contract: type === 'machine' ? 1 : type === 'fx' ? 2 : 3,
    dsp: dynamic === true && !shipsCode,
    ports: (ports as string[] | undefined) ?? [],
    patchSet,
    ...(upload === true ? { upload } : {}),
  };
}

/** Production upload candidates, matching isUploadable in tools/nx/module-manifests.mjs. */
export function scanRuntimeModules(root: string): RuntimeModule[] {
  const found: RuntimeModule[] = [];
  for (const kind of fs.readdirSync(root).sort()) {
    const kindDir = path.join(root, kind);
    if (!fs.statSync(kindDir).isDirectory()) continue;
    const manifests = fs.globSync('*/*/module.toml', { cwd: kindDir }).sort((a, b) => {
      const leafA = path.basename(path.dirname(a));
      const leafB = path.basename(path.dirname(b));
      return leafA === leafB ? a.localeCompare(b) : leafA < leafB ? -1 : 1;
    });
    for (const manifest of manifests) {
      const module = readModule(path.join(kindDir, manifest));
      if (module) found.push(module);
    }
  }
  return found;
}

export function supportsDevice(module: RuntimeModule, device: string): boolean {
  return !module.ports?.length || module.ports.some((port) => port.startsWith(`${device}-`));
}

/** DIGI_CONFORMANCE_MANIFEST selects one shipped manifest without enumerating other modules.
 * DIGI_CONFORMANCE_MODULES retains the legacy comma-separated ID filter in full-scan mode. */
export function loadRuntimeModules(
  root: string,
  selection: { manifest?: string; ids?: string } = {},
): RuntimeModule[] {
  const ids = (selection.ids ?? '').split(',').map((id) => id.trim()).filter(Boolean);
  let modules: RuntimeModule[];
  if (selection.manifest !== undefined) {
    const manifest = path.resolve(root, selection.manifest);
    const relative = path.relative(fs.realpathSync(root), fs.realpathSync(manifest));
    if (!/^modules[/\\][^/\\]+[/\\][^/\\]+[/\\][^/\\]+[/\\]module\.toml$/.test(relative)) {
      throw new Error('DIGI_CONFORMANCE_MANIFEST: expected a repository-contained modules/<kind>/<author>/<name>/module.toml');
    }
    const module = readModule(manifest, true);
    if (!module) throw new Error(`DIGI_CONFORMANCE_MANIFEST: not a run-time module: ${selection.manifest}`);
    if (ids.length && (ids.length !== 1 || ids[0] !== module.id)) {
      throw new Error(`DIGI_CONFORMANCE_MODULES: selected manifest declares ${module.id}, expected ${ids.join(', ')}`);
    }
    modules = [module];
  } else {
    modules = scanRuntimeModules(path.join(root, 'modules'));
  }
  const unknown = ids.filter((id) => !modules.some((module) => module.id === id));
  if (unknown.length) throw new Error(`DIGI_CONFORMANCE_MODULES: unknown run-time module ${unknown.join(', ')}`);
  return ids.length ? modules.filter((module) => ids.includes(module.id)) : modules;
}
