// The site's shipped library satisfies every module it lists: for each device and each firmware it has a port file for, every listed module resolves through the shared planner
// (`resolveServices`) against the services the library ships, with no refusal. A refusal of kind `unknown-hash` means a service a shipped module needs never reached the library.
// Real files (public/modules, built by modules-bundle) and the real header reader (patchkit.wasm); skips when the wasm is not built.
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { existsSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { test } from 'vitest';
import { DkNeeds } from '@digi/workbench-core/modules/dkneeds.ts';
import {
  nameHash,
  portFileOf,
  readNeeds,
  resolveServices,
  serviceFileOf,
  tableProblem,
  type PortFile,
  type ServiceFile,
} from '@digi/workbench-core/modules/services.ts';
import { parse } from 'smol-toml';
import { readBytes, root, siteModulesDir, wasmPath } from './support/patchkit-env.ts';

interface FileRef {
  file: string;
  size: number;
  sha256: string;
}
interface Index {
  modules: { id: string; devices: Record<string, FileRef> }[];
  services: Record<string, FileRef[]>;
  ports: Record<string, FileRef[]>;
}

/** The runtime release as packed major<<16 | minor<<8 | patch (sdk/decl/version.toml). */
function runtimeVersion(): number {
  const v = (parse(readFileSync(join(root, 'sdk/decl/version.toml'), 'utf8')) as { runtime: { version: string } })
    .runtime.version;
  const [a = 0, b = 0, c = 0] = v.split('.').map(Number);
  return (a << 16) | (b << 8) | c;
}

test.skipIf(!existsSync(wasmPath) || !existsSync(join(siteModulesDir, 'index.json')))(
  'every module the site library lists resolves its services on every device and firmware it ships ports for',
  async () => {
    const reader = await DkNeeds.create(readBytes(wasmPath));
    const index = JSON.parse(readFileSync(join(siteModulesDir, 'index.json'), 'utf8')) as Index;
    const bytesOf = (r: FileRef) => new Uint8Array(readFileSync(join(siteModulesDir, r.file)));
    const hashOf = (b: Uint8Array) => createHash('sha256').update(b).digest('hex');
    const stem = (r: FileRef) =>
      r.file
        .split('/')
        .pop()!
        .replace(/\.[^.]+$/, '');
    assert.ok(Object.keys(index.ports).length > 0, 'the library ships port files');
    for (const [dev, ports] of Object.entries(index.ports)) {
      const services: ServiceFile[] = (index.services[dev] ?? []).map((r) => {
        const b = bytesOf(r);
        const s = serviceFileOf(reader, stem(r), b, hashOf(b));
        assert.ok(s, `${r.file} is a service file`);
        return s;
      });
      const portFiles: PortFile[] = ports.map((r) => {
        const b = bytesOf(r);
        const p = portFileOf(reader, stem(r), b, hashOf(b));
        assert.ok(p, `${r.file} is a port file`);
        return p;
      });
      const mods = index.modules
        .filter((m) => m.devices[dev])
        .map((m) => {
          const b = bytesOf(m.devices[dev]!);
          return { id: m.id, needs: readNeeds(reader, b), tableProblem: tableProblem(reader, b) };
        });
      for (const port of portFiles) {
        const r = resolveServices(
          mods,
          services,
          { version: runtimeVersion(), fingerprint: null, fw: port.fw },
          new Set([nameHash('runtime')]),
          portFiles,
        );
        assert.deepEqual(
          r.refused.filter((x) => x.kind === 'unknown-hash'),
          [],
          `${dev} ${port.stem}: a listed module needs a service the library does not hold`,
        );
      }
    }
  },
);
