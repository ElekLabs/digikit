// The fake device whose MODULES reply says what its last boot loaded, as the runtime does: each module with the version of its file, each service
// that a loaded boot took from the card with the content hash of its file. A restart takes the card as it is then.
import { be32, concat, fileHashHex } from '@digi/dk-session';
import { CMD, SERVICE_RECORD_BASE } from '@digi/dk-session/gen_proto';
import { FakeDevice } from '@digi/test-support/fakedevice';
import { headers } from './dkm.ts';

interface Ran {
  name: string;
  version: number;
  hash?: string;
}

const nameBytes = (name: string): Uint8Array => {
  const out = new Uint8Array(32);
  out.set(new TextEncoder().encode(name));
  return out;
};

export class BootedDevice extends FakeDevice {
  /** The services of the last boot; null: no boot was taken yet, and MODULES lists none. */
  private services: Ran[] = [];
  private versions = new Map<string, number>();

  /** Take the card as the boot finds it: the versions of the loaded modules and the service files. */
  protected takeCard(): void {
    const versions = new Map<string, number>();
    this.services = [];
    for (const [path, bytes] of this.files) {
      const header = headers.header(bytes);
      if (!header || header.size !== bytes.length) continue;
      if (path.startsWith('services/'))
        this.services.push({ name: path.slice(9, -4), version: header.version, hash: fileHashHex(bytes) });
      else if (this.selection.includes(path)) versions.set(header.name, header.version);
    }
    this.versions = versions;
  }

  override handle(cmd: number, seq: number, body: Uint8Array): Uint8Array | undefined {
    const reply = super.handle(cmd, seq, body);
    if (cmd !== CMD.MODULES || !reply) return reply;
    // the request: the first record asked for, and the flags (bit 0: the services too, bit 1: the kinds form)
    const [from, flags] = body;
    const kinds = (flags & 2) !== 0;
    const modules: Ran[] = this.loaded.map((name) => ({ name, version: this.versions.get(name) ?? 0 }));
    const services = flags & 1 ? this.services : [];
    const all = [
      ...modules.map((m, i) => ({ ...m, index: i, kind: 0 })),
      ...services.map((s, i) => ({ ...s, index: kinds ? modules.length + i : SERVICE_RECORD_BASE + i, kind: 1 })),
    ];
    const page = all.filter((r) => r.index >= from);
    const records = page.map((r) =>
      concat(
        kinds ? [r.index, r.kind] : [r.index],
        nameBytes(r.name),
        be32(r.version),
        be32(0),
        be32(r.hash ? Number.parseInt(r.hash.slice(0, 8), 16) : 0),
        be32(0),
        be32(256),
        be32(0),
        be32(0),
        [0],
      ),
    );
    return this.reply(
      cmd,
      seq,
      0,
      concat(be32(100), be32(90), be32(80), be32(70), [all.length, page.length], ...records),
    );
  }
}
