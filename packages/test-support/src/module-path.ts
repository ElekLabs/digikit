import { HEADER_BYTES, H_ROLE, RECORD_KIND, RECORD_SERVICE, TABLE_MAGIC, TABLE_VERSION } from '@digi/dk-session';
import { modulePath, type Group } from '@digi/workbench-core/modules/module-path.ts';

const KEYS_TAG = 3; // the KEYS entry of the header table (packages/dkheader/src/table.rs)
const GROUP_HEAD = 12; // a KEYS group: service name hash, local kind, count

/**
 * The group of a packed .dkm, which names the folder under `modules/` of its store path. This is the one reader of the header table left outside Rust: a device test
 * needs the store path of a prepared module synchronously, and the decoder of the workbench (patchkit.wasm, `HeaderReader`) is an input a test's cache key must not follow.
 * It reads only the KEYS groups and the role word; the format itself is `packages/dkheader`.
 */
function groupOfPacked(f: Uint8Array): Group {
  const v = new DataView(f.buffer, f.byteOffset, f.length);
  if (f.length < HEADER_BYTES) return 'Tools';
  const off = v.getUint32(0x90);
  const size = v.getUint32(0x94);
  if (size < 8 || off + size > f.length || v.getUint32(off) !== TABLE_MAGIC || v.getUint16(off + 4) !== TABLE_VERSION)
    return 'Tools';
  if (v.getUint32(H_ROLE) === 1) return 'Services';
  const found = new Set<string>();
  const kinds = ['MACHINE', 'EFFECT', 'LFO_SHAPE'] as const;
  let at = off + 8;
  for (let i = v.getUint16(off + 6); i > 0 && at + 8 <= off + size; i--) {
    const count = v.getUint16(at + 2);
    const len = v.getUint32(at + 4);
    if (v.getUint16(at) === KEYS_TAG) {
      let g = at + 8;
      for (let j = 0; j < count && g + GROUP_HEAD <= off + size; j++) {
        const n = v.getUint32(g + 8);
        if (n)
          for (const k of kinds)
            if (v.getUint32(g) === RECORD_SERVICE[k] && v.getUint32(g + 4) === RECORD_KIND[k]) found.add(k);
        g += GROUP_HEAD + 4 * n;
      }
    }
    at += 8 + len;
  }
  if (found.has('MACHINE')) return 'Machines';
  if (found.has('EFFECT')) return 'Effects';
  if (found.has('LFO_SHAPE')) return 'LFO shapes';
  return 'Tools';
}

/**
 * The store path of a packed module: `modules/<kind>/<author>-<name>.dkm`, the rule of Transfer (`modulePath`), the kind from the records of the file's bytes.
 * `fileName` is the name a test chooses (`modules/<kind>/<fileName>.dkm`).
 */
export const moduleStorePathOf = (id: string, bytes: Uint8Array, fileName?: string): string =>
  modulePath(id, groupOfPacked(bytes), fileName);
