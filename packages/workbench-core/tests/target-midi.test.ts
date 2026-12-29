// A target's MIDI (src/transfer/target-midi.ts): one contract, run over the emulator's transport (on a fake daemon) and over the MIDI port
// transport (on a fake port), with the real target owner, sessions, jobs and connection. The fake device is a stock one:
// it answers Ping and SoftwareVersion, or nothing.
import { createRoot } from 'solid-js';
import { describe, expect, test, vi } from 'vitest';
import {
  DkSession,
  EmuUsbTransport,
  parseRpcReply,
  RPC_PING,
  RPC_SOFTWARE_VERSION,
  rpcRequest,
} from '@digi/dk-session';
import { MidiPortTransport } from '../src/host/midi-transport.ts';
import type { MidiHost } from '../src/host/host.ts';
import {
  createFakeSessions,
  createFakeTransferApp,
  emptyDeviceSession,
  type FakeSessions,
} from '../src/transfer/fake-app.ts';
import { createSessionHub, type SessionHubOptions } from '../src/transfer/session-core.ts';
import { createTargetMidi, midiOffReason } from '../src/transfer/target-midi.ts';
import type { Target } from '../src/transfer/target.ts';
import { settle } from './fake-clock.ts';

const note = (key: number) => Uint8Array.of(0x90, key, 100);
const off = (key: number) => Uint8Array.of(0x80, key, 0);
const cc = (number: number, value: number) => Uint8Array.of(0xb0, number, value);

/** What one write put on the wire of one target, in the order of all targets. */
interface Write {
  to: string;
  bytes: number[];
}

/** The fake under one kind of transport: `open` is the app's `targets.open`, `gone` makes every write fail. */
function links(kind: 'emulator' | 'port') {
  const wire: Write[] = [];
  const events: string[] = [];
  let gone = false;
  let mute = false;
  /** A write never ends: the page or the port is going. */
  let stuck = false;
  /** The port handle no longer works (the device restarted) until the port is opened again. */
  let stale = false;
  /** The replies on their way. */
  const replies: number[][] = [];
  const answer = (type: number, text: string) => replies.push([...rpcRequest(type, 0, new TextEncoder().encode(text))]);
  const write = (to: string, bytes: number[]) => {
    if (gone) throw new Error('unplugged');
    wire.push({ to, bytes });
    events.push(`write ${to}`);
    const type = parseRpcReply(Uint8Array.from(bytes))?.[0];
    if (mute) return;
    if (type === RPC_PING) answer(type, '\0Digitakt II\0');
    if (type === RPC_SOFTWARE_VERSION) answer(type, '1.17\0');
  };
  const portHost = (name: string): MidiHost => ({
    ports: async () => [name],
    open: async () => {
      stale = false;
      events.push(`open ${name}`);
    },
    close: async () => void events.push(`close ${name}`),
    send: async (message) => {
      if (stale) throw new Error('the port is stale');
      write(name, [...message]);
      if (stuck) await new Promise(() => {});
    },
    recv: () => new Promise((resolve) => setTimeout(() => resolve(Uint8Array.from(replies.shift() ?? []).buffer), 1)),
    cancel: async () => {},
  });
  const emulator = () =>
    new EmuUsbTransport(async <T>(method: string, params?: Record<string, unknown>) => {
      const hex = (params?.bytes as string | undefined) ?? '';
      if (method === 'midi.usb.in' && hex)
        write(
          'emulator',
          hex.match(/../g)!.map((b) => parseInt(b, 16)),
        );
      if (method === 'midi.usb.out')
        return { hex: (replies.shift() ?? []).map((b) => b.toString(16).padStart(2, '0')).join('') } as T;
      return { queued: hex ? 1 : 0 } as T;
    });
  const open = async (target: Target) => {
    if (target.kind === 'emulator') return emulator();
    if (target.kind === 'none') throw new Error('No MIDI port.');
    return MidiPortTransport.open(portHost(target.port), target.port);
  };
  const first: Target = kind === 'emulator' ? { kind: 'emulator' } : { kind: 'midi', port: 'Port A' };
  const second: Target = { kind: 'midi', port: 'Port B' };
  return {
    wire,
    events,
    open,
    first,
    second,
    unplug: (on: boolean) => (gone = on),
    silence: (on: boolean) => (mute = on),
    restart: () => (stale = true),
    stall: () => (stuck = true),
  };
}

async function rig(kind: 'emulator' | 'port') {
  const fake = links(kind);
  const sessions = createSessionHub((t, opts) => new DkSession(t, { timeoutMs: 20, retries: 0, ...opts }));
  const app = createFakeTransferApp({
    env: { targets: { emulator: true, ports: async () => [], open: fake.open } },
    sessions: sessions as unknown as FakeSessions,
  });
  await app.target.selectTarget(fake.first);
  const leaving: (() => void)[] = [];
  const made = createRoot((dispose) => ({
    dispose,
    midi: createTargetMidi({
      target: app.target,
      jobs: app.jobs,
      connection: app.connection,
      hold: () => undefined,
      onPageLeave: ({ left }) => (leaving.push(left!), () => {}),
    }),
  }));
  /** The workbench's own read of the target: an INFO answer. */
  const answers = () =>
    app.connection.noteConnection({ type: 'answered', device: { id: 'fake', name: 'Fake', runtime: '1' } });
  /** The bytes of each write to the first target, SysEx and channel messages. */
  const written = () => fake.wire.filter((w) => w.to !== 'Port B').map((w) => w.bytes);
  /** The writes of the MIDI alone (the app asks the target on its own, over SysEx). */
  const midiWrites = () => written().filter((bytes) => bytes[0] !== 0xf0);
  const flat = () => midiWrites().flat();
  return { ...fake, app, ...made, written, midiWrites, flat, answers, leave: () => leaving.forEach((left) => left()) };
}

/** A rig whose target has answered. */
async function playing(kind: 'emulator' | 'port') {
  const r = await rig(kind);
  r.answers();
  return r;
}

describe.each(['emulator', 'port'] as const)('the MIDI of a target over the %s transport', (kind) => {
  test('nothing goes out before the target answered, and it is not asked on its own', async () => {
    const r = await rig(kind);
    expect(r.midi.off()).toMatch(/^Waiting for .* to answer\.$/);
    expect(await r.midi.send([note(60)])).toBe(false);
    await settle();
    expect(r.written()).toEqual([]);
    r.dispose();
  });

  test('messages arrive in order on the link of the session, and no other one is opened', async () => {
    const r = await playing(kind);
    const sends = [r.midi.send([note(60), cc(74, 1)]), r.midi.send([off(60)])];
    expect(await Promise.all(sends)).toEqual([true, true]);
    expect(r.flat()).toEqual([...note(60), ...cc(74, 1), ...off(60)]);
    expect(r.events.filter((e) => e.startsWith('open'))).toEqual(kind === 'port' ? ['open Port A'] : []);
    r.dispose();
  });

  test('work that has the target ends the notes first, takes nothing, and sends nothing of it afterwards', async () => {
    const r = await playing(kind);
    await r.midi.send([note(60), note(61), off(61), cc(64, 127)]);
    const before = r.flat().length;
    const writes = r.written().length;
    let end = () => {};
    const job = r.app.jobs.runJob('Transfer', { group: 'target' }, async () => {
      // the job's own first request
      void (await r.app.target.session()).info().catch(() => {});
      await new Promise<void>((resolve) => (end = resolve));
    });
    expect(r.midi.off()).toBe('Transfer is running. MIDI starts again when it ends.');
    expect(await r.midi.send([note(62)])).toBe(false);
    await settle();
    await r.midi.release();
    // the first note off leaves before the job's own request
    expect(r.written()[writes]!.slice(0, 3)).toEqual([...off(60)]);
    expect(r.written().some((bytes) => bytes[0] === 0xf0)).toBe(true);
    expect(r.flat().slice(before)).toEqual([0x80, 60, 0, 0xb0, 64, 0]);
    end();
    await job;
    // work that ended well owes nothing
    expect(r.midi.off()).toBe('');
    const then = r.midiWrites().length;
    await r.midi.send([cc(74, 2)]);
    expect(r.midiWrites().slice(then)).toEqual([[...cc(74, 2)]]);
    r.dispose();
  });

  test('a target switch ends the notes on the old link before it goes; the new one gets only what is new', async () => {
    const r = await playing(kind);
    await r.midi.send([note(60)]);
    await r.app.target.selectTarget(r.second);
    r.answers();
    expect(r.flat()).toEqual([...note(60), ...off(60)]);
    // the emulator's link stays open; a port is closed, after the last write to it
    const closed = r.events.indexOf('close Port A');
    expect(closed === -1 ? kind === 'emulator' : closed > r.events.lastIndexOf('write Port A')).toBe(true);
    await r.midi.send([cc(74, 3)]);
    const toB = r.wire.filter((w) => w.to === 'Port B' && w.bytes[0] !== 0xf0).map((w) => w.bytes);
    expect(toB).toEqual([[...cc(74, 3)]]);
    r.dispose();
  });

  test('a lost connection turns it off and is no error when the link is gone; nothing old goes to the next one', async () => {
    const r = await playing(kind);
    await r.midi.send([note(60)]);
    r.unplug(true);
    r.app.connection.noteConnection({ type: 'lost', reason: 'No reply.' });
    expect(r.midi.off()).toMatch(/is not connected\.$/);
    await r.midi.release();
    expect(await r.midi.send([note(61)])).toBe(false);
    r.unplug(false);
    // the workbench's read after it
    r.answers();
    const before = r.midiWrites().length;
    await r.midi.send([note(62)]);
    expect(r.midiWrites().slice(before)).toEqual([[...note(62)]]);
    r.dispose();
  });

  test('no channel message lands inside a SysEx message of the session', async () => {
    const r = await playing(kind);
    const session = await r.app.target.session();
    const request = session.info().catch(() => {});
    await Promise.all([r.midi.send([note(60), cc(74, 1)]), r.midi.send([off(60)])]);
    await request;
    expect(r.written().filter((bytes) => bytes[0] === 0xf0).length).toBeGreaterThan(0);
    // a write is one whole SysEx message, or whole channel messages only
    const sysexWhole = (bytes: number[]) => bytes.indexOf(0xf7) === bytes.length - 1 && bytes.lastIndexOf(0xf0) === 0;
    const channelOnly = (bytes: number[]) => !bytes.includes(0xf0) && !bytes.includes(0xf7);
    expect(r.written().filter((bytes) => !(bytes[0] === 0xf0 ? sysexWhole(bytes) : channelOnly(bytes)))).toEqual([]);
    r.dispose();
  });

  test.each(['success', 'failure', 'stop'] as const)(
    'after a flash (%s) nothing goes out before the device answered',
    async (end) => {
      const r = await playing(kind);
      let stop = () => {};
      const flash = r.app.jobs.runJob(
        'Flashing firmware',
        { group: 'target', writesFlash: true, cancel: () => stop() },
        async () => {
          const release = await (await r.app.target.session()).reserveTransport();
          r.silence(true);
          try {
            if (end === 'failure') throw new Error('crc');
            if (end === 'stop') await new Promise<void>((_, reject) => (stop = () => reject(new Error('stopped'))));
          } finally {
            release();
          }
        },
      );
      if (end === 'stop') {
        await settle();
        r.app.jobs.currentJob()!.cancel!();
      }
      await flash.catch(() => {});
      expect(r.midi.off()).toBe('The device has not answered since the update.');
      expect(await r.midi.send([note(60)])).toBe(false);
      const wrote = r.written().length;
      await settle();
      expect(r.written().length).toBe(wrote);
      // a reply to a stock request is no proof
      r.silence(false);
      await (await r.app.target.session()).rpc(RPC_PING);
      expect(r.midi.owes()).toBe(true);
      expect(r.midiWrites().filter((bytes) => bytes[0] !== 0xf0)).toEqual([]);
      r.app.connection.identified({ id: 'dt2', name: 'Fake', runtime: null });
      expect(r.midi.off()).toBe('');
      await r.midi.send([note(61)]);
      expect(r.midiWrites()).toEqual([[...note(61)]]);
      r.dispose();
    },
  );

  test('work that did not finish, an audition included, leaves the target owing an answer', async () => {
    const r = await playing(kind);
    r.silence(true);
    await r.app.jobs
      .runJob('Transfer', { group: 'target' }, async () => Promise.reject(new Error('no')))
      .catch(() => {});
    expect(r.midi.off()).toMatch(/since the last task failed\.$/);
    r.silence(false);
    r.answers();

    await r.midi.send([note(60)]);
    const done = r.midi.claim('The audition');
    expect(r.midi.off()).toBe('The audition is running. MIDI starts again when it ends.');
    await r.midi.release();
    expect(r.flat()).toEqual([...note(60), ...off(60)]);
    r.silence(true);
    done(true);
    expect(r.midi.off()).toMatch(/since the last task failed\.$/);
    r.dispose();
  });

  test('a note off that was not sent is kept and goes with the next release', async () => {
    const r = await playing(kind);
    await r.midi.send([note(60)]);
    r.unplug(true);
    await expect(r.midi.send([off(60)])).rejects.toThrow('unplugged');
    r.unplug(false);
    await r.midi.release();
    expect(r.flat()).toEqual([...note(60), ...off(60)]);
    r.dispose();
  });

  test('a send whose link was left while it opened says nothing', async () => {
    const r = await playing(kind);
    const sent = r.midi.send([note(60)]);
    const switched = r.app.target.selectTarget(r.second);
    await expect(sent).resolves.toBe(false);
    await switched;
    expect(r.flat()).toEqual([]);
    r.dispose();
  });
});

test('Check device opens a stale port again, and fails where the device does not answer', async () => {
  const r = await playing('port');
  await r.app.target.session();
  await r.midi.send([note(60)]);
  r.app.connection.doubt('update');
  r.restart();
  r.silence(true);
  await expect(r.midi.check()).rejects.toThrow();
  expect(r.midi.owes()).toBe(true);
  r.restart();
  r.silence(false);
  await r.midi.check();
  expect(r.midi.off()).toBe('');
  r.dispose();
});

test('after work on a target that shows as connected, the next reply on its session asks INFO, which clears it', async () => {
  let link: SessionHubOptions['onLink'];
  const sessions = createFakeSessions((_key, _transport, opts) => {
    link = opts.onLink;
    return emptyDeviceSession();
  });
  const app = createFakeTransferApp({ sessions });
  await app.target.session();
  app.connection.noteConnection({ type: 'answered', device: { id: 'fake', name: 'Fake' } });
  app.connection.doubt('update');
  link!(true);
  await vi.waitFor(() => expect(app.connection.owed()).toBeUndefined());
});

test('a page that goes away asks for every note off at once, and the way out does not wait for a port that hangs', async () => {
  const r = await playing('port');
  await r.midi.send([note(60), note(61), cc(64, 127)]);
  r.stall();
  r.leave();
  await settle();
  expect(r.flat().slice(9)).toEqual([...off(60), ...off(61), ...cc(64, 0)]);
  await r.midi.leave();
  r.dispose();
});

test('a job of the emulator holds only its own MIDI, and a port the Log opened again is known as open', async () => {
  const r = await playing('port');
  let end = () => {};
  const job = r.app.jobs.runJob('Reload', { group: 'emulator' }, () => new Promise<void>((resolve) => (end = resolve)));
  expect(r.midi.off()).toBe('');
  end();
  await job;
  await r.app.target.selectTarget({ kind: 'emulator' });
  expect(r.midi.openPort()).toBeUndefined();
  await r.app.target.lastMidiSession();
  expect(r.midi.openPort()).toBe('Port A');
  r.dispose();
});

test('why a target takes no MIDI, the first of its reasons', () => {
  const idle = { name: 'Emulator', switching: false, hold: undefined, job: undefined, owed: undefined };
  expect(midiOffReason(idle)).toBe('');
  const reasons = [
    { switching: true },
    { name: undefined },
    { hold: { kind: 'starting' as const }, job: 'Load' },
    { job: 'Flash' },
    { hold: { kind: 'stopped' as const } },
    { owed: 'lost' as const },
    { owed: 'update' as const },
    { hold: { kind: 'paused' as const }, owed: 'first' as const },
  ].map((patch) => midiOffReason({ ...idle, ...patch }));
  expect(reasons).toEqual([
    'The target is switching.',
    'No target is selected.',
    'Emulator is starting.',
    'Flash is running. MIDI starts again when it ends.',
    'Emulator is not connected.',
    'Emulator is not connected.',
    'The device has not answered since the update.',
    'Emulator is paused.',
  ]);
});
