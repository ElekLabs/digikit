// @vitest-environment happy-dom
import { afterEach, describe, expect, it } from 'vitest';
import { LiveQueries } from '@digi/module-ui';
import { PASSES_SHOWN, POLL_MS, SILENT_MS, MantraStore } from '../workbench/mantra-store';
import { FakeClock, FakeDevice, fakeInterpreter, generators, maskOf, settle, track } from './page-support/fake-device';

const eight = () => Array.from({ length: 10 }, (_, n) => track(n));

async function opened(device = new FakeDevice(eight())) {
  const clock = new FakeClock();
  const window = new FakeWindow();
  const interpreter = fakeInterpreter();
  const store = storeOn(device, clock, window, interpreter);
  await store.open();
  await settle();
  return { device, clock, store, window, interpreter };
}

/** A device whose first track is on. */
const playing = () => new FakeDevice([track(0, { on: true }), ...eight().slice(1)]);

/** The coming passes once the script and the interpreter are in. */
async function coming(store: MantraStore) {
  store.passes();
  await settle();
  return store.passes();
}

/** A window the test shows and hides. */
class FakeWindow {
  shown = true;
  #changed = new Set<() => void>();
  visible = () => this.shown;
  subscribe = (changed: () => void) => {
    this.#changed.add(changed);
    return () => void this.#changed.delete(changed);
  };
  show(shown: boolean) {
    this.shown = shown;
    for (const changed of this.#changed) changed();
  }
}

function storeOn(device: FakeDevice, clock: FakeClock, window = new FakeWindow(), interpreter = fakeInterpreter()) {
  const live = new LiveQueries({ clock, visibility: window });
  const store = new MantraStore({ service: device.service, clock, live, interpreter: interpreter.load });
  open.push(store);
  return store;
}
const open: MantraStore[] = [];
afterEach(() => {
  for (const store of open.splice(0)) store.close();
});

describe('reading', () => {
  it('reads every generator and each of its parameters, then every page of tracks', async () => {
    const { device, store } = await opened();
    expect(store.status()).toBe('ready');
    expect(store.generators().map((g) => g.name)).toEqual(['alpha', 'beta', 'gamma']);
    expect(store.generators().map((g) => g.params.map((p) => p.name))).toEqual([['amount', 'shape'], ['skew'], ['hits']]);
    expect(store.generators()[0]?.params[1]?.choices).toEqual(['Flat', 'Round', 'Sharp']);
    expect(store.tracks()).toHaveLength(10);
    expect(device.calls.slice(0, 10)).toEqual([
      'getState',
      'getGenerator',
      'getParam',
      'getParam',
      'getGenerator',
      'getParam',
      'getGenerator',
      'getParam',
      'getTracks',
      'getTracks',
    ]);
    expect(device.requests.filter((r) => r.method === 'getParam').map((r) => [r.request.generator, r.request.param])).toEqual([
      [0, 0],
      [0, 1],
      [1, 0],
      [2, 0],
    ]);
    expect(device.requests.filter((r) => r.method === 'getTracks').slice(0, 2).map((r) => r.request.firstTrack)).toEqual([0, 8]);
  });

  it('says so when the device cannot be read, and reads again on request', async () => {
    const device = new FakeDevice(eight());
    device.fail.set('getGenerator', { kind: 'timeout' });
    const store = storeOn(device, new FakeClock());
    await store.open();
    expect(store.status()).toBe('failed');
    expect(store.failure()).toContain('did not answer');
    await store.open();
    expect(store.status()).toBe('ready');
  });

  it('asks for the state about four times a second and shows what mantra controls', async () => {
    const device = new FakeDevice([track(0, { on: true }), ...eight().slice(1)]);
    const { clock, store } = await opened(device);
    const before = device.count('getState');
    await clock.advance(1000);
    expect(device.count('getState') - before).toBeGreaterThanOrEqual(3);
    expect(device.count('getState') - before).toBeLessThanOrEqual(5);
    expect(POLL_MS).toBe(250);
    expect(store.tracks()[0]?.mask).toBeInstanceOf(Uint8Array);
    expect(store.tracks()[1]?.mask).toBeUndefined();
  });

  it('keeps asking for the trigs and shows the new ones', async () => {
    const device = new FakeDevice([track(0, { on: true }), ...eight().slice(1)]);
    const { clock, store } = await opened(device);
    device.trigs.set(0, maskOf(3));
    await clock.advance(1000);
    expect(store.tracks()[0]?.trigs).toEqual(maskOf(3));
  });

  it('marks a track another module owns', async () => {
    const device = new FakeDevice([track(0, { on: true }), ...eight().slice(1)]);
    device.taken = 1;
    const { clock, store } = await opened(device);
    await clock.advance(300);
    expect(store.tracks()[0]?.taken).toBe(true);
  });

  it('never has two requests in flight', async () => {
    const { device, clock, store } = await opened();
    store.setOn(0, true);
    store.setValue(0, 0, 9);
    store.select(0);
    await clock.advance(2000);
    expect(device.maxActive).toBe(1);
  });

  it('stops asking when the page closes and while it is hidden', async () => {
    const { device, clock, store, window } = await opened();
    await clock.advance(500);
    window.show(false);
    await settle();
    const hidden = device.count('getState');
    await clock.advance(2000);
    expect(device.count('getState')).toBe(hidden);
    window.show(true);
    await clock.advance(500);
    expect(device.count('getState')).toBeGreaterThan(hidden);
    store.close();
    await settle();
    const closed = device.calls.length;
    await clock.advance(3000);
    expect(device.calls).toHaveLength(closed);
    expect(clock.waiting).toBe(0);
  });
});

describe('refetching', () => {
  it('shows the device values of a track another writer changed', async () => {
    const { device, clock, store } = await opened();
    const reads = device.count('getTracks');
    device.changeOnDevice(2, { on: true, generator: 'beta', values: [7] });
    await clock.advance(600);
    expect(device.count('getTracks')).toBeGreaterThan(reads);
    expect(store.tracks()[2]).toMatchObject({ on: true, generator: 'beta', values: [7] });
  });

  it('reads the tracks again only when the state names another revision: the playhead and one shared read', async () => {
    const { device, clock } = await opened();
    const tracks = device.count('getTracks');
    const before = device.calls.length;
    await clock.advance(10_000);
    expect(device.count('getTracks')).toBe(tracks);
    // 4 a second each for the state and the trigs, at most 4 for the rest
    expect(device.calls.length - before).toBeLessThanOrEqual(122);
  });

  it('reads the length of each track, also of one that is off, so the ranges can follow it', async () => {
    const device = new FakeDevice(eight());
    device.length = 24;
    const { clock, store } = await opened(device);
    expect(store.length(1)).toBe(24);
    expect(store.tracks()[1]?.length).toBe(24);
    device.length = 0;
    await clock.advance(600);
    expect(store.length(1)).toBe(128); // unknown: the longest a track can be
  });
});

describe('the coming passes', () => {
  it('makes them with the script of the track from the pass that plays, its values, length and trigs', async () => {
    const device = playing();
    device.length = 4;
    device.trigs.set(0, maskOf(1, 3));
    device.stateScript = 101;
    const { store, interpreter } = await opened(device);
    const passes = await coming(store);
    expect(passes?.masks).toHaveLength(PASSES_SHOWN);
    expect(passes?.masks[0]).toEqual(device.stateMask);
    expect(interpreter.runs).toHaveLength(PASSES_SHOWN - 1);
    const common = { script: 101, length: 4, track: 0, params: [4, 0], trigs: 'x.x.' };
    expect(interpreter.runs.slice(0, 2)).toEqual([
      { ...common, pass: 4, previous: 'x.x.' },
      { ...common, pass: 5, previous: '.x.x' },
    ]);
    expect(device.requests.filter((r) => r.method === 'getScript').map((r) => r.request.offset)).toEqual([0, 768]);
  });

  it('starts from an empty ctx.previous when another script made the steps that play', async () => {
    const device = playing();
    device.stateScript = 102;
    const { store, interpreter } = await opened(device);
    await coming(store);
    expect(interpreter.runs[0]?.previous).toBe('');
  });

  it('counts from pass 0 and shows all steps before the first pass', async () => {
    const device = playing();
    device.stepsKnown = false;
    device.stateMask = new Uint8Array(16).fill(0xff);
    device.pass = 0;
    const { store, interpreter } = await opened(device);
    expect((await coming(store))?.masks[0]).toEqual(new Uint8Array(16).fill(0xff));
    expect(interpreter.runs[0]).toMatchObject({ pass: 1, previous: '' });
  });

  it('makes them again only when an input changes', async () => {
    const device = playing();
    const { clock, store, interpreter } = await opened(device);
    await coming(store);
    const runs = interpreter.runs.length;
    await clock.advance(1000);
    await coming(store);
    expect(interpreter.runs).toHaveLength(runs);
    device.pass++;
    await clock.advance(600);
    await coming(store);
    expect(interpreter.runs.length).toBeGreaterThan(runs);
    expect(device.count('getScript')).toBe(2);
    expect(interpreter.loads).toBe(1);
  });

  it('loads no interpreter while no track that is on is shown', async () => {
    const { store, interpreter } = await opened();
    expect(await coming(store)).toBeUndefined();
    expect(interpreter.loads).toBe(0);
  });

  it('shows the passes up to one that fails, and says which and why', async () => {
    const device = playing();
    const { store, interpreter } = await opened(device);
    interpreter.failFrom = device.pass + 2;
    const passes = await coming(store);
    expect(passes?.masks).toHaveLength(2);
    expect(passes?.failure).toBe('+2 stopped: the script divided by 0.');
  });

  it('keeps asking for a script after a request that was lost', async () => {
    const device = playing();
    device.fail.set('getScript', { kind: 'timeout' });
    const { clock, store } = await opened(device);
    await clock.advance(1100);
    expect((await coming(store))?.masks).toHaveLength(PASSES_SHOWN);
  });

  it('asks for an update of a mantra that has no GetScript', async () => {
    const device = playing();
    device.fail.set('getScript', { kind: 'unknown-method' });
    const { store } = await opened(device);
    expect(store.trigsNote()).toBe('Update Mantra on the device to see the steps.');
  });
});

describe('a changed script', () => {
  /** alpha with its two params the other way round, as a new text of the script. */
  function swapParams(device: FakeDevice) {
    const [alpha, ...others] = generators;
    device.generators = [{ ...alpha!, scriptHash: 201, params: [alpha!.params[1]!, alpha!.params[0]!] }, ...others];
    device.tracks = device.tracks.map((t) => (t.generator === 'alpha' ? { ...t, values: [t.values[1]!, t.values[0]!] } : t));
  }

  it('is read again when the state says so', async () => {
    const device = playing();
    const { clock, store, interpreter } = await opened(device);
    await coming(store);
    swapParams(device);
    device.scriptsRevision++;
    await clock.advance(1000);
    expect(store.generator('alpha')?.params.map((p) => p.name)).toEqual(['shape', 'amount']);
    expect(store.tracks()[0]?.values).toEqual([0, 4]);
    await coming(store);
    expect(interpreter.runs.at(-1)).toMatchObject({ script: 201, params: [0, 4] });
  });

  it('writes a value by the name of its param, so it reaches the new place of the param', async () => {
    const device = playing();
    const { clock, store } = await opened(device);
    swapParams(device); // the page does not know yet
    store.setValue(0, 0, 9); // amount
    await settle();
    expect(device.tracks[0]?.values).toEqual([0, 9]);
    device.scriptsRevision++;
    await clock.advance(1000);
    expect(store.tracks()[0]?.values).toEqual([0, 9]);
    expect(store.notice(0)).toBeUndefined();
  });
});

describe('editing', () => {
  it('shows an edit at once and writes it with the revision the page saw', async () => {
    const { device, store } = await opened();
    const revision = device.revision;
    store.setOn(1, true);
    expect(store.tracks()[1]?.on).toBe(true);
    await settle();
    const write = device.requests.find((r) => r.method === 'setTrack');
    expect(write?.request).toMatchObject({ track: 1, on: true, generator: 'alpha', revision });
    expect(store.tracks()[1]?.on).toBe(true);
  });

  it('chooses a generator without sending values, so the device keeps what it stored', async () => {
    const { device, store } = await opened();
    store.setGenerator(0, 'beta');
    expect(store.tracks()[0]).toMatchObject({ generator: 'beta' });
    await settle();
    expect(device.requests.find((r) => r.method === 'setTrack')?.request.values).toEqual([]);
  });

  it('does not show or take values for a chosen generator until the device has said what it stored', async () => {
    const { device, store } = await opened();
    device.stored.set('0:beta', [33]);
    const release = device.hold('setTrack');
    store.setGenerator(0, 'beta');
    await settle();
    expect(store.tracks()[0]?.valuesKnown).toBe(false);
    // a touch now does nothing: the user did not see these values
    store.setValue(0, 0, 5);
    release();
    await settle();
    const writes = device.requests.filter((r) => r.method === 'setTrack');
    expect(writes).toHaveLength(1);
    expect(writes[0]?.request.values).toEqual([]);
    expect(store.tracks()[0]).toMatchObject({ generator: 'beta', values: [33], valuesKnown: true });
    expect(device.tracks[0]?.values).toEqual([33]);
    store.setValue(0, 0, 5);
    await settle();
    expect(device.tracks[0]?.values).toEqual([5]);
  });

  it('knows the values again when a switch is turned while the generator choice is written', async () => {
    const { device, store } = await opened();
    device.stored.set('0:beta', [33]);
    const release = device.hold('setTrack');
    store.setGenerator(0, 'beta');
    await settle();
    store.setOn(0, true);
    release();
    await settle();
    expect(store.tracks()[0]).toMatchObject({ on: true, generator: 'beta', values: [33], valuesKnown: true });
  });

  it('writes a track with its own revision, so a change of another track does not turn the edit away', async () => {
    const { device, store } = await opened();
    // track 5 changes first: the revision of all settings moves, that of track 3 does not
    device.changeOnDevice(5, { on: true });
    store.setValue(3, 0, 9);
    await settle();
    const write = device.requests.find((r) => r.method === 'setTrack')?.request;
    expect(write).toMatchObject({ track: 3, revision: 1 });
    expect(device.tracks[3]?.values[0]).toBe(9);
    expect(store.notice(3)).toBeUndefined();
  });

  it('turns a track whose generator is gone on and off with no generator, and keeps what it stores', async () => {
    const device = new FakeDevice([track(0, { on: true, generator: '', gone: true, values: [] }), ...eight().slice(1)]);
    const { store } = await opened(device);
    store.setOn(0, false);
    expect(store.tracks()[0]).toMatchObject({ on: false, gone: true, generator: '' });
    await settle();
    const sent = device.requests.find((r) => r.method === 'setTrack')?.request;
    expect(sent).toMatchObject({ track: 0, on: false, generator: '', values: [] });
    expect(device.tracks[0]).toMatchObject({ on: false, gone: true });
  });

  it('keeps only the newest edit of a track while one is being written', async () => {
    const { device, store } = await opened();
    const release = device.hold('setTrack');
    store.setValue(0, 0, 1);
    await settle();
    for (let value = 2; value <= 50; value++) store.setValue(0, 0, value);
    release();
    await settle();
    const writes = device.requests.filter((r) => r.method === 'setTrack');
    expect(writes).toHaveLength(2);
    expect(writes[1]?.request.values).toEqual([
      { name: 'amount', value: 50 },
      { name: 'shape', value: 0 },
    ]);
    expect(store.tracks()[0]?.values[0]).toBe(50);
  });

  it('asks again when the device says it is busy, with nothing else asked between', async () => {
    const { device, clock, store } = await opened();
    device.busy.set('setTrack', 2);
    store.setOn(0, true);
    await settle();
    expect(device.count('setTrack')).toBe(1);
    await clock.advance(250);
    expect(device.count('setTrack')).toBe(2);
    await clock.advance(250);
    expect(device.count('setTrack')).toBe(3);
    const sent = device.calls.slice(device.calls.indexOf('setTrack'), device.calls.lastIndexOf('setTrack') + 1);
    expect(sent).toEqual(['setTrack', 'setTrack', 'setTrack']);
    expect(device.tracks[0]?.on).toBe(true);
    expect(device.maxActive).toBe(1);
  });

  it('shows the device values with a note when the device changed the track meanwhile', async () => {
    const { device, store } = await opened();
    device.changeOnDevice(0, { values: [30, 2] });
    store.setValue(0, 0, 9);
    await settle();
    expect(store.tracks()[0]?.values).toEqual([30, 2]);
    expect(store.notice(0)).toMatchObject({ kind: 'changed', field: 0 });
    expect(device.tracks[0]?.values).toEqual([30, 2]);
  });

  it('puts the control back and names it when a write fails', async () => {
    const { device, store } = await opened();
    device.fail.set('setTrack', { kind: 'refused', code: 3 });
    store.setValue(0, 1, 2);
    expect(store.tracks()[0]?.values[1]).toBe(2);
    await settle();
    expect(store.tracks()[0]?.values[1]).toBe(0);
    expect(store.notice(0)).toMatchObject({ kind: 'error', field: 1 });
    store.setValue(0, 1, 1);
    expect(store.notice(0)).toBeUndefined();
  });

  it('does not replace a control being dragged with the device values, and does after it is let go', async () => {
    const { device, clock, store } = await opened();
    store.hold(0);
    store.setValue(0, 0, 40);
    await settle();
    device.changeOnDevice(0, { values: [12, 0] });
    await clock.advance(600);
    expect(store.tracks()[0]?.values[0]).toBe(40);
    store.release(0);
    await clock.advance(600);
    expect(store.tracks()[0]?.values[0]).toBe(device.tracks[0]?.values[0]);
  });

  it('shows a change made on the device by itself', async () => {
    const { device, clock, store } = await opened();
    device.changeOnDevice(3, { on: true });
    await clock.advance(600);
    expect(store.tracks()[3]?.on).toBe(true);
  });
});

describe('the card reading', () => {
  /** What `readingEnd` answers, once it does. */
  function waited(store: MantraStore) {
    const end: { value?: string } = {};
    void store.readingEnd().then((value) => (end.value = value));
    return end;
  }

  it('ends with the first state after the call that does not say that it runs', async () => {
    const { device, store, clock } = await opened();
    device.readingStates = 2 * (SILENT_MS / POLL_MS);
    device.readingEnds = 3;
    await store.reload();
    const end = waited(store);
    // a reading that takes long is no silent device
    await clock.advance(SILENT_MS + POLL_MS);
    expect(end.value).toBeUndefined();
    await clock.advance(SILENT_MS * 2);
    expect(end.value).toBe('failed');
  });

  it('ends as silent only after the device has not answered for a while', async () => {
    const { device, store, clock } = await opened();
    const answers = device.service.getState;
    device.service.getState = async () => ({ ok: false, error: { kind: 'timeout' } });
    const end = waited(store);
    await clock.advance(SILENT_MS - POLL_MS);
    expect(end.value).toBeUndefined();
    await clock.advance(SILENT_MS);
    expect(end.value).toBe('silent');
    device.service.getState = answers;
    const again = waited(store);
    await clock.advance(POLL_MS * 2);
    expect(again.value).toBe('complete');
  });
});
