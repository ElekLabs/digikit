// CAPACITY v2: every pool of the device, paged by start index, found by `<owner>.<name>`; a pool the host does not know keeps its hashes.
import assert from 'node:assert/strict';
import { test } from 'vitest';
import { DkSession, decode8in7, encode8in7, poolHash, poolOf } from '../src/index.ts';
import { LIMIT_KIND, POOL_ENTRY_BYTES } from '../src/gen_proto.ts';

const concat = (...p: Uint8Array[]) => Uint8Array.from(Buffer.concat(p.map((x) => Buffer.from(x))));

type Row = [string | [number, number], number, number, number, number];

/** One CAPACITY reply body: `total`, `start`, the count, then entries of POOL_ENTRY_BYTES (big-endian, the limit kind at byte 20). */
function body(total: number, start: number, rows: Row[]): Uint8Array {
  const b = new Uint8Array(6 + POOL_ENTRY_BYTES * rows.length);
  const v = new DataView(b.buffer);
  v.setUint16(0, total);
  v.setUint16(2, start);
  v.setUint16(4, rows.length);
  rows.forEach(([id, limit, used, largest, kind], i) => {
    const at = 6 + POOL_ENTRY_BYTES * i;
    const [owner, name] =
      typeof id === 'string' ? [poolHash(id.split('.')[0]!), poolHash(id.split('.').slice(1).join('.'))] : id;
    v.setUint32(at, owner);
    v.setUint32(at + 4, name);
    v.setUint32(at + 8, limit);
    v.setUint32(at + 12, used);
    v.setUint32(at + 16, largest);
    b[at + 20] = kind;
  });
  return b;
}

/** A device that answers each CAPACITY request with the page that starts at the u16 of its body. */
class Device {
  private queue: Uint8Array[] = [];
  readonly starts: number[] = [];
  private readonly pages: Map<number, Uint8Array>;
  constructor(pages: Map<number, Uint8Array>) {
    this.pages = pages;
  }
  send(msg: Uint8Array) {
    const req = decode8in7(msg.subarray(7, msg.length - 1));
    const start = req.length >= 2 ? (req[0]! << 8) | req[1]! : 0;
    this.starts.push(start);
    this.queue.push(
      concat(
        Uint8Array.of(0xf0, 0x7d, 0x64, 0x6b, 1, msg[5]! | 0x40, msg[6]!),
        encode8in7(concat(Uint8Array.of(0), this.pages.get(start) ?? body(0, start, []))),
        Uint8Array.of(0xf7),
      ),
    );
  }
  async recv(): Promise<Uint8Array | null> {
    return this.queue.shift() ?? null;
  }
}

const session = (d: Device) => new DkSession(d, { timeoutMs: 200, retries: 0 });

test('a pool is found by owner and name with its limit, used, largest and limit kind', async () => {
  const d = new Device(
    new Map([
      [
        0,
        body(2, 0, [
          ['core.arena', 4096, 100, 4000, LIMIT_KIND.BUDGET],
          ['core.heap', 0x2000000, 0x400000, 0x1800000, LIMIT_KIND.BUDGET],
        ]),
      ],
    ]),
  );
  const pools = await session(d).capacity();
  assert.deepEqual(poolOf(pools, 'core.heap'), {
    owner: poolHash('core'),
    name: poolHash('heap'),
    limit: 0x2000000,
    used: 0x400000,
    largest: 0x1800000,
    limitKind: LIMIT_KIND.BUDGET,
  });
  assert.equal(poolOf(pools, 'core.arena')?.limit, 4096);
  assert.equal(poolOf(pools, 'arena'), undefined, 'an id without a dot names no pool');
  assert.equal(poolOf(pools, 'machines.types'), undefined, 'a pool the device does not report');
});

test('a reply that holds part of the pools is followed by the next page until the total is reached', async () => {
  const d = new Device(
    new Map([
      [
        0,
        body(3, 0, [
          ['core.arena', 1, 0, 1, 2],
          ['core.stage', 2, 0, 2, 2],
        ]),
      ],
      [2, body(3, 2, [['fx.slots', 4, 1, 0, LIMIT_KIND.FORMAT]])],
    ]),
  );
  const pools = await session(d).capacity();
  assert.equal(pools.length, 3);
  assert.deepEqual(d.starts, [0, 2]);
  assert.deepEqual(poolOf(pools, 'fx.slots'), {
    owner: poolHash('fx'),
    name: poolHash('slots'),
    limit: 4,
    used: 1,
    largest: 0,
    limitKind: LIMIT_KIND.FORMAT,
  });
});

test('a pool of a service the host does not know keeps its hashes', async () => {
  const d = new Device(new Map([[0, body(1, 0, [[[0xdeadbeef, 0x12345678], 7, 1, 0, 0]])]]));
  const [p] = await session(d).capacity();
  assert.deepEqual([p!.owner, p!.name], [0xdeadbeef, 0x12345678]);
});

test('the name hash is the one of the runtime', () => {
  // dkheader::name_hash("core") is 0xdd5e607e (gen_resources.ts: the owner hash of every core pool)
  assert.equal(poolHash('core'), 0xdd5e607e);
});
