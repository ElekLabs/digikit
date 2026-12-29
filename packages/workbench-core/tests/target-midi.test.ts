// A target's MIDI (src/transfer/target-midi.ts): one contract, run over the emulator's transport (on a fake daemon) and over the MIDI port
// transport (on a fake port), with the real target owner, sessions, jobs and connection.
import { createRoot } from 'solid-js';
import { describe, expect, test } from 'vitest';
import { DkSession, EmuUsbTransport } from '@digi/dk-session';
import { MidiPortTransport } from '../src/host/midi-transport.ts';
import type { MidiHost } from '../src/host/host.ts';
import { createFakeTransferApp, type FakeSessions } from '../src/transfer/fake-app.ts';
import { createSessionHub } from '../src/transfer/session-core.ts';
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
  const write = (to: string, bytes: number[]) => {
    if (gone) throw new Error('unplugged');
    wire.push({ to, bytes });
    events.push(`write ${to}`);
  };
  const portHost = (name: string): MidiHost => ({
    ports: async () => [name],
    open: async () => void events.push(`open ${name}`),
    close: async () => void events.push(`close ${name}`),
    send: async (message) => write(name, [...message]),
    recv: () => new Promise((resolve) => setTimeout(() => resolve(new ArrayBuffer(0)), 1)),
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
      return { queued: hex ? 1 : 0 } as T;
    });
  const open = async (target: Target) => {
    if (target.kind === 'emulator') return emulator();
    if (target.kind === 'none') throw new Error('No MIDI port.');
    return MidiPortTransport.open(portHost(target.port), target.port);
  };
  const first: Target = kind === 'emulator' ? { kind: 'emulator' } : { kind: 'midi', port: 'Port A' };
  const second: Target = { kind: 'midi', port: 'Port B' };
  return { wire, events, open, first, second, unplug: (on: boolean) => (gone = on) };
}

async function rig(kind: 'emulator' | 'port') {
  const fake = links(kind);
  const sessions = createSessionHub((t, opts) => new DkSession(t, { timeoutMs: 20, retries: 0, ...opts }));
  const app = createFakeTransferApp({
    env: { targets: { emulator: true, ports: async () => [], open: fake.open } },
    sessions: sessions as unknown as FakeSessions,
  });
  await app.target.selectTarget(fake.first);
  const made = createRoot((dispose) => ({
    dispose,
    midi: createTargetMidi({ target: app.target, jobs: app.jobs, connection: app.connection, hold: () => undefined }),
  }));
  /** The bytes of each write to the first target, SysEx and channel messages. */
  const written = () => fake.wire.filter((w) => w.to !== 'Port B').map((w) => w.bytes);
  /** The writes of the MIDI alone (the app asks the target on its own, over SysEx). */
  const midiWrites = () => written().filter((bytes) => bytes[0] !== 0xf0);
  const flat = () => midiWrites().flat();
  return { ...fake, app, ...made, written, midiWrites, flat };
}

describe.each(['emulator', 'port'] as const)('the MIDI of a target over the %s transport', (kind) => {
  test('messages arrive in order on the link of the session, and no other one is opened', async () => {
    const r = await rig(kind);
    await r.app.target.session();
    const sends = [r.midi.send([note(60), cc(74, 1)]), r.midi.send([off(60)])];
    expect(await Promise.all(sends)).toEqual([true, true]);
    expect(r.flat()).toEqual([...note(60), ...cc(74, 1), ...off(60)]);
    expect(r.events.filter((e) => e.startsWith('open'))).toEqual(kind === 'port' ? ['open Port A'] : []);
    r.dispose();
  });

  test('work that has the target ends the notes first, takes nothing, and sends nothing of it afterwards', async () => {
    const r = await rig(kind);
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
    r.app.connection.noteConnection({ type: 'answered', device: { id: 'fake', name: 'Fake' } });
    expect(r.midi.off()).toBe('');
    const then = r.midiWrites().length;
    await r.midi.send([cc(74, 2)]);
    expect(r.midiWrites().slice(then)).toEqual([[...cc(74, 2)]]);
    r.dispose();
  });

  test('a target switch ends the notes on the old link before it goes; the new one gets only what is new', async () => {
    const r = await rig(kind);
    await r.midi.send([note(60)]);
    await r.app.target.selectTarget(r.second);
    expect(r.flat()).toEqual([...note(60), ...off(60)]);
    // the emulator's link stays open; a port is closed, after the last write to it
    const closed = r.events.indexOf('close Port A');
    expect(closed === -1 ? kind === 'emulator' : closed > r.events.lastIndexOf('write Port A')).toBe(true);
    await r.midi.send([cc(74, 3)]);
    expect(r.wire.filter((w) => w.to === 'Port B').map((w) => w.bytes)).toEqual([[...cc(74, 3)]]);
    r.dispose();
  });

  test('a lost connection turns it off and is no error when the link is gone; nothing old goes to the next one', async () => {
    const r = await rig(kind);
    await r.midi.send([note(60)]);
    r.unplug(true);
    r.app.connection.noteConnection({ type: 'lost', reason: 'No reply.' });
    expect(r.midi.off()).toMatch(/is not connected\.$/);
    await r.midi.release();
    expect(await r.midi.send([note(61)])).toBe(false);
    r.unplug(false);
    r.app.connection.noteConnection({ type: 'answered', device: { id: 'fake', name: 'Fake' } });
    const before = r.midiWrites().length;
    await r.midi.send([note(62)]);
    expect(r.midiWrites().slice(before)).toEqual([[...note(62)]]);
    r.dispose();
  });

  test('no channel message lands inside a SysEx message of the session', async () => {
    const r = await rig(kind);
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
});

test('why a target takes no MIDI, the first of its reasons', () => {
  const idle = { name: 'Emulator', switching: false, hold: undefined, job: undefined, connected: true };
  expect(midiOffReason(idle)).toBe('');
  const reasons = [
    { switching: true },
    { name: undefined },
    { hold: { kind: 'starting' as const }, job: 'Load' },
    { job: 'Flash' },
    { hold: { kind: 'busy' as const, label: 'Reload' } },
    { hold: { kind: 'stopped' as const } },
    { connected: false },
    { hold: { kind: 'paused' as const } },
  ].map((patch) => midiOffReason({ ...idle, ...patch }));
  expect(reasons).toEqual([
    'The target is switching.',
    'No target is selected.',
    'Emulator is starting.',
    'Flash is running. MIDI starts again when it ends.',
    'Reload is running. MIDI starts again when it ends.',
    'Emulator is not connected.',
    'Emulator is not connected.',
    'Emulator is paused.',
  ]);
});
