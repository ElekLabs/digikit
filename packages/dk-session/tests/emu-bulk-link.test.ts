// The emulator's bulk link: a candidate only while the guest's USB MIDI port entry is taken over by the adapter, the bus reset once per boot of the guest, the
// zero-length packet as its own transfer, and whole frames out of the capture.
import { describe, expect, test } from 'vitest';
import { INSNS_PER_MS } from '../src/emulated-ms.ts';
import { emulatorClock } from '../src/emu-bulk-link.ts';
import { EmuBulkLink, EmuOutOnlyLink, bulkReply, bulkRequest, usbPortAddresses } from '../src/index.ts';
import { BULK_CMD } from '../src/gen_bulk.ts';

const TABLE = 0x4029ef80;
/** Addresses unlike any shipped firmware's: the link reads what it is given. */
const PORTS = { portTablePointer: 0x40001230, stockConnect: 0x40004560 };
const hexOf = (b: Uint8Array) => Array.from(b, (x) => x.toString(16).padStart(2, '0')).join('');

/** A control daemon that knows the port table, the capture and a boot counter; its emulated clock moves 1 ms per `status`. */
function fakeDaemon(connect: number, epoch = { n: 1 }) {
  const calls: { method: string; params: Record<string, unknown> }[] = [];
  const out: string[] = [];
  let elapsed = 0;
  const call = async <T>(method: string, params: Record<string, unknown> = {}): Promise<T> => {
    calls.push({ method, params });
    if (method === 'mem.cf.peek') {
      const addr = params.addr as number;
      return { value: addr === PORTS.portTablePointer ? TABLE : addr === TABLE + 2 * 0x28 ? connect : null } as T;
    }
    if (method === 'status') return { epoch: epoch.n, elapsed: (elapsed += INSNS_PER_MS) } as T;
    if (method === 'usb.bulk.out') return { hex: out.shift() ?? '' } as T;
    return {} as T;
  };
  return { call, calls, out, epoch };
}

describe('EmuBulkLink', () => {
  test('connectCallback reads the given pointer: a patched entry is accepted, the stock stub and a pointer elsewhere are not', async () => {
    expect(await EmuBulkLink.connectCallback(fakeDaemon(0x4000a000).call, PORTS)).toBe(0x4000a000);
    expect(await EmuBulkLink.connectCallback(fakeDaemon(PORTS.stockConnect).call, PORTS)).toBeUndefined();
    expect(
      await EmuBulkLink.connectCallback(fakeDaemon(0x4000a000).call, { ...PORTS, portTablePointer: 0x40006c38 }),
      'a pointer the firmware does not use',
    ).toBeUndefined();
    expect(
      await EmuOutOnlyLink.connectCallback(fakeDaemon(0x4000a000).call, PORTS),
      'no attached interface 5',
    ).toBeUndefined();
  });

  test('the addresses come from the anchors of a port file', () => {
    const anchors = [
      { name: 'cf.usb.data.port_table', addr: 0x40287af0, src: 0x40006c38 },
      { name: 'cf.usb.fn.midi_connect', addr: 0x400044b8 },
    ];
    expect(usbPortAddresses(anchors)).toEqual({ portTablePointer: 0x40006c38, stockConnect: 0x400044b8 });
    expect(() => usbPortAddresses(anchors.slice(0, 1))).toThrow(/midi_connect/);
  });

  test('there is a candidate only when the adapter has taken port entry 2 over', async () => {
    expect(
      await EmuBulkLink.opener(fakeDaemon(PORTS.stockConnect).call, PORTS).candidates(),
      'the stock connect callback',
    ).toEqual([]);
    expect(await EmuBulkLink.opener(fakeDaemon(0x4000a000).call, PORTS).candidates()).toEqual([
      { id: 'emulator', name: 'emulator' },
    ]);
  });

  test('the bus reset goes with the first frame of a boot only; a frame of a multiple of 512 bytes is followed by its zero-length packet', async () => {
    const d = fakeDaemon(0x4000a000);
    const first = new EmuBulkLink(d.call, PORTS);
    await first.send(bulkRequest(BULK_CMD.INFO, 1));
    await first.send(bulkRequest(BULK_CMD.DATA, 2, new Uint8Array(512 - 12)));
    const ins = d.calls.filter((c) => c.method === 'usb.bulk.in');
    expect(ins.map((c) => c.params.connect)).toEqual([0x4000a000, undefined, undefined]);
    expect(ins.map((c) => (typeof c.params.bytes === 'string' ? c.params.bytes.length / 2 : 0))).toEqual([12, 512, 0]);
    expect(ins[2]!.params.zlp, 'the empty transfer is the packet').toBe(true);
    // another link of the same boot does not reset the bus again; a new boot of the guest does
    await new EmuBulkLink(d.call, PORTS).send(bulkRequest(BULK_CMD.INFO, 3));
    expect(d.calls.filter((c) => c.method === 'usb.bulk.in').pop()!.params.connect).toBeUndefined();
    d.epoch.n = 2;
    await new EmuBulkLink(d.call, PORTS).send(bulkRequest(BULK_CMD.INFO, 4));
    expect(d.calls.filter((c) => c.method === 'usb.bulk.in').pop()!.params.connect).toBe(0x4000a000);
  });

  test('replies arrive as whole frames, even when the capture cuts them', async () => {
    const d = fakeDaemon(0x4000a000);
    const a = bulkReply(BULK_CMD.INFO, 1, 0, new Uint8Array(20));
    const b = bulkReply(BULK_CMD.END, 2, 0, new Uint8Array(4));
    const all = new Uint8Array([...a, ...b]);
    d.out.push(hexOf(all.subarray(0, 7)), hexOf(all.subarray(7, 40)), hexOf(all.subarray(40)));
    const link = new EmuBulkLink(d.call, PORTS);
    expect(await link.recv(1000)).toEqual(a);
    expect(await link.recv(1000)).toEqual(b);
    expect(await link.recv(1), 'nothing more').toBeNull();
  });
});

/** A daemon whose `elapsed` advances by `perStatus` ms a `status` and by the stepped instructions a `step`; counts what was stepped and which methods ran. */
function steppingDaemon(perStatus: number) {
  let elapsed = 0;
  const stepped: number[] = [];
  const call = async <T>(method: string, params: Record<string, unknown> = {}): Promise<T> => {
    if (method === 'status') return { epoch: 1, elapsed: (elapsed += perStatus * INSNS_PER_MS) } as T;
    if (method === 'step') {
      stepped.push(params.instructions as number);
      elapsed += params.instructions as number;
    }
    if (method === 'usb.bulk.out') return { hex: '' } as T;
    return {} as T;
  };
  return { call, stepped, emulatedMs: () => elapsed / INSNS_PER_MS };
}

describe('EmuBulkLink recv timeout', () => {
  test('a paused daemon is stepped in ms of emulated time, and the reply wait ends at the timeout and not before', async () => {
    const d = steppingDaemon(0);
    const link = new EmuBulkLink(d.call, PORTS, { stepInstructions: 10 * INSNS_PER_MS });
    expect(await link.recv(50)).toBeNull();
    // each empty poll steps 10 ms: the instructions go to `step` whole, the wait counts them as ms
    expect(d.stepped.every((n) => n === 10 * INSNS_PER_MS)).toBe(true);
    expect(d.stepped.length, 'five steps of 10 ms, no more').toBe(5);
    expect(d.emulatedMs()).toBe(50);
  });

  test('a free-running daemon is read, never stepped, and waits the poll interval by the clock', async () => {
    const d = steppingDaemon(1);
    const link = new EmuBulkLink(d.call, PORTS, { pollMs: 0 });
    const t0 = d.emulatedMs();
    expect(await link.recv(20)).toBeNull();
    expect(d.stepped).toEqual([]);
    expect(d.emulatedMs() - t0, 'ended once 20 emulated ms had been read').toBeGreaterThanOrEqual(20);
    expect(d.emulatedMs() - t0).toBeLessThan(25);
  });

  test('the two options pick their own clock', () => {
    const d = steppingDaemon(0);
    expect(emulatorClock(d.call, { stepInstructions: 5 }).pollMs).toBe(emulatorClock(d.call, {}).pollMs);
    return emulatorClock(d.call, { stepInstructions: 7 })
      .pause(1)
      .then(() => {
        expect(d.stepped, 'stepping').toEqual([Math.ceil(INSNS_PER_MS)]);
      })
      .then(async () => {
        await emulatorClock(d.call, {}).pause(0);
        expect(d.stepped.length, 'free-running pause steps nothing').toBe(1);
      });
  });
});
