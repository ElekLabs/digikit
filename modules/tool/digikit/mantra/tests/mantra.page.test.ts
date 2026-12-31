// @vitest-environment happy-dom
import { createComponent } from 'solid-js';
import { render } from 'solid-js/web';
import { afterEach, describe, expect, it, onTestFinished, vi } from 'vitest';
import {
  QueryRefusal,
  createMemoryModuleChannel,
  createModuleClient,
  memoryQueryService,
  type ServiceHandlers,
} from '@digi/module-ui';
import page from '../workbench/index';
import { Mantra } from '../workbench/gen/mantra_pb.js';
import { FakeDevice, maskOf, track } from './page-support/fake-device';
import { allByRole, byRole } from './page-support/page-queries';

// the page loads the interpreter's wasm itself
vi.mock('../workbench/script-editor/interpreter', async () => ({ loadInterpreter: (await import('./page-support/fake-device')).fakeInterpreter().load }));

const schema = { module: 'digikit/mantra', name: 'Mantra', version: 1, settings: [] } as const;

const disposers: (() => void)[] = [];
afterEach(() => {
  for (const dispose of disposers.splice(0)) dispose();
  document.body.innerHTML = '';
});

/** The page over the memory channel, answered by the fake device. */
/** `lacks`: a method that the mantra on the device does not have. */
function open(device: FakeDevice, lacks?: string) {
  const handlers = Object.fromEntries(
    (['getGenerator', 'getParam', 'getScript', 'getTracks', 'setTrack', 'getState', 'getTrigs'] as const).filter((method) => method !== lacks).map((method) => [
      method,
      async (request: never) => {
        const out = await (device.service[method] as (r: never) => Promise<{ ok: boolean; value?: unknown }>)(request);
        if (!out.ok) throw new QueryRefusal(1);
        return out.value;
      },
    ]),
  ) as unknown as ServiceHandlers<typeof Mantra>;
  const { channel } = createMemoryModuleChannel(schema, { service: memoryQueryService(Mantra, handlers) });
  const host = document.createElement('div');
  document.body.append(host);
  const dispose = render(() => createComponent(page.Page, { client: createModuleClient(channel) }), host);
  disposers.push(dispose);
  return { host, dispose };
}

const tracks = (over: Record<number, Parameters<typeof track>[1]> = {}) =>
  Array.from({ length: 4 }, (_, n) => track(n, over[n]));

const ready = (host: HTMLElement) => vi.waitFor(() => expect(allByRole(host, 'switch', /^Track \d on$/)).toHaveLength(4));

describe('the tracks', () => {
  it('shows each track with its switch and generator, and says which are taken or missing', async () => {
    const device = new FakeDevice(tracks({ 0: { on: true }, 1: { on: true, generator: 'beta', values: [1] }, 2: { on: true, generator: '', gone: true, values: [] } }));
    device.blocked = 1 << 1;
    const { host } = open(device);
    await ready(host);
    expect((byRole(host, 'switch', 'Track 1 on') as HTMLInputElement).checked).toBe(true);
    expect((byRole(host, 'switch', 'Track 4 on') as HTMLInputElement).checked).toBe(false);
    const rows = host.querySelectorAll('.mt-rows li');
    expect(rows[0]?.textContent).toContain('Alpha');
    expect(rows[1]?.textContent).toContain('Beta');
    await vi.waitFor(() => expect(rows[1]?.textContent).toContain('Taken by another module'));
    expect(rows[2]?.textContent).toContain('Generator missing');
    expect(rows[3]?.textContent).toContain('Off');
  });

  it('says how to begin when nothing is on, and stops saying it once a track is', async () => {
    const device = new FakeDevice(tracks());
    const { host } = open(device);
    await ready(host);
    expect(byRole(host, 'status', /Nothing is on yet/)).toBeDefined();
    (byRole(host, 'switch', 'Track 2 on') as HTMLInputElement).click();
    await vi.waitFor(() => expect(byRole(host, 'status', /Nothing is on yet/)).toBeUndefined());
    await vi.waitFor(() => expect(device.tracks[1]?.on).toBe(true));
    expect((byRole(host, 'switch', 'Track 2 on') as HTMLInputElement).checked).toBe(true);
  });
});

describe('a track', () => {
  it('turns on from the details and keeps the switch on', async () => {
    const device = new FakeDevice(tracks());
    const { host } = open(device);
    await ready(host);
    (byRole(host, 'switch', 'On') as HTMLInputElement).click();
    await vi.waitFor(() => expect(device.tracks[0]?.on).toBe(true));
    expect((byRole(host, 'switch', 'On') as HTMLInputElement).checked).toBe(true);
  });

  it('builds its controls from the generator the device declares, and shows the new ones after another is chosen', async () => {
    const device = new FakeDevice(tracks({ 0: { on: true } }));
    const { host } = open(device);
    await ready(host);
    await vi.waitFor(() => expect(byRole(host, 'slider', 'Amount')).toBeDefined());
    expect(byRole(host, 'combobox', 'Shape')).toBeDefined();
    expect(host.textContent).toContain('The first.');
    const choose = byRole(host, 'combobox', 'Generator') as HTMLSelectElement;
    choose.value = 'beta';
    choose.dispatchEvent(new Event('change', { bubbles: true }));
    await vi.waitFor(() => expect(device.tracks[0]?.generator).toBe('beta'));
    expect(byRole(host, 'slider', 'Skew')).toBeDefined();
    expect(byRole(host, 'slider', 'Amount')).toBeUndefined();
    expect(host.textContent).toContain('The second.');
  });

  it('changes a number and a choice, each within what the generator declares', async () => {
    const device = new FakeDevice(tracks({ 0: { on: true } }));
    const { host } = open(device);
    await ready(host);
    await vi.waitFor(() => expect(byRole(host, 'slider', 'Amount')).toBeDefined());
    const amount = byRole(host, 'slider', 'Amount') as HTMLInputElement;
    expect([amount.min, amount.max]).toEqual(['0', '100']);
    amount.value = '9';
    amount.dispatchEvent(new Event('input', { bubbles: true }));
    await vi.waitFor(() => expect(device.tracks[0]?.values[0]).toBe(9));
    const shape = byRole(host, 'combobox', 'Shape') as HTMLSelectElement;
    expect([...shape.options].map((o) => o.textContent)).toEqual(['Flat', 'Round', 'Sharp']);
    shape.value = '2';
    shape.dispatchEvent(new Event('change', { bubbles: true }));
    await vi.waitFor(() => expect(device.tracks[0]?.values).toEqual([9, 2]));
  });

  it('shows the device\'s value and an error beside the control when a write fails', async () => {
    const device = new FakeDevice(tracks({ 0: { on: true } }));
    const { host } = open(device);
    await ready(host);
    await vi.waitFor(() => expect(byRole(host, 'slider', 'Amount')).toBeDefined());
    device.fail.set('setTrack', { kind: 'refused', code: 1 });
    const amount = byRole(host, 'slider', 'Amount') as HTMLInputElement;
    amount.value = '77';
    amount.dispatchEvent(new Event('input', { bubbles: true }));
    await vi.waitFor(() => expect(byRole(host, 'alert')?.textContent).toContain('did not accept'));
    expect((byRole(host, 'slider', 'Amount') as HTMLInputElement).value).toBe('4');
  });

  it('shows no controls for a chosen generator until the device has said what it stored', async () => {
    const device = new FakeDevice(tracks({ 0: { on: true } }));
    device.stored.set('0:beta', [33]);
    const { host } = open(device);
    await ready(host);
    await vi.waitFor(() => expect(byRole(host, 'slider', 'Amount')).toBeDefined());
    const release = device.hold('setTrack');
    const choose = byRole(host, 'combobox', 'Generator') as HTMLSelectElement;
    choose.value = 'beta';
    choose.dispatchEvent(new Event('change', { bubbles: true }));
    await vi.waitFor(() => expect(byRole(host, 'status', /Reading the values/)).toBeDefined());
    expect(allByRole(host, 'slider')).toHaveLength(0);
    release();
    await vi.waitFor(() => expect((byRole(host, 'slider', 'Skew') as HTMLInputElement).value).toBe('33'));
    expect(byRole(host, 'status', /Reading the values/)).toBeUndefined();
  });

  it('says how to use a track whose generator is gone', async () => {
    const device = new FakeDevice(tracks({ 0: { on: true, generator: '', gone: true, values: [] } }));
    const { host } = open(device);
    await ready(host);
    expect(host.textContent).toContain('This generator is not in this mantra');
    expect(byRole(host, 'combobox', 'Generator')?.textContent).toContain('Missing generator');
    expect(allByRole(host, 'slider')).toHaveLength(0);
  });

  it('lets a track whose generator is gone be turned off and on, without choosing a generator', async () => {
    const device = new FakeDevice(tracks({ 0: { on: true, generator: '', gone: true, values: [] } }));
    const { host } = open(device);
    await ready(host);
    const on = byRole(host, 'switch', 'On') as HTMLInputElement;
    expect(on.disabled).toBe(false);
    on.click();
    await vi.waitFor(() => expect(device.tracks[0]?.on).toBe(false));
    expect(device.requests.find((r) => r.method === 'setTrack')?.request).toMatchObject({ generator: '', on: false });
    expect(device.tracks[0]?.gone).toBe(true);
    expect((byRole(host, 'switch', 'On') as HTMLInputElement).checked).toBe(false);
  });
});

describe('a control the user holds', () => {
  const pointer = (type: string) => new Event(type, { bubbles: true });

  it('lets go of the device\'s values when its control goes away mid-drag', async () => {
    const device = new FakeDevice(tracks({ 0: { on: true } }));
    device.stored.set('0:beta', [33]);
    const { host } = open(device);
    await ready(host);
    await vi.waitFor(() => expect(byRole(host, 'slider', 'Amount')).toBeDefined());
    const amount = byRole(host, 'slider', 'Amount') as HTMLInputElement;
    amount.dispatchEvent(pointer('pointerdown'));
    // another generator is selected during a drag: the slider goes away and releases its hold
    const choose = byRole(host, 'combobox', 'Generator') as HTMLSelectElement;
    choose.value = 'beta';
    choose.dispatchEvent(new Event('change', { bubbles: true }));
    await vi.waitFor(() => expect((byRole(host, 'slider', 'Skew') as HTMLInputElement | undefined)?.value).toBe('33'));
    device.changeOnDevice(0, { values: [12] });
    await vi.waitFor(() => expect((byRole(host, 'slider', 'Skew') as HTMLInputElement).value).toBe('12'));
  });

  it('lets go of the device\'s values when another track is chosen mid-drag', async () => {
    const device = new FakeDevice(tracks({ 0: { on: true } }));
    const { host } = open(device);
    await ready(host);
    await vi.waitFor(() => expect(byRole(host, 'slider', 'Amount')).toBeDefined());
    const amount = byRole(host, 'slider', 'Amount') as HTMLInputElement;
    amount.dispatchEvent(pointer('pointerdown'));
    amount.value = '40';
    amount.dispatchEvent(new Event('input', { bubbles: true }));
    await vi.waitFor(() => expect(device.tracks[0]?.values[0]).toBe(40));
    const select = (n: number) =>
      (allByRole(host, 'button').find((b) => b.classList.contains('mt-select') && b.textContent.startsWith(String(n))) as HTMLButtonElement).click();
    select(2);
    device.changeOnDevice(0, { values: [12, 0] });
    await vi.waitFor(() => expect(device.revision).toBeGreaterThan(1));
    select(1);
    await vi.waitFor(() => expect((byRole(host, 'slider', 'Amount') as HTMLInputElement).value).toBe('12'));
  });

  it('lets go when the pointer is cancelled or the control loses focus', async () => {
    const device = new FakeDevice(tracks({ 0: { on: true } }));
    const { host } = open(device);
    await ready(host);
    await vi.waitFor(() => expect(byRole(host, 'slider', 'Amount')).toBeDefined());
    for (const end of ['pointercancel', 'blur']) {
      const amount = byRole(host, 'slider', 'Amount') as HTMLInputElement;
      amount.dispatchEvent(pointer('pointerdown'));
      amount.value = '40';
      amount.dispatchEvent(new Event('input', { bubbles: true }));
      await vi.waitFor(() => expect(device.tracks[0]?.values[0]).toBe(40));
      amount.dispatchEvent(pointer(end));
      device.changeOnDevice(0, { values: [12, 0] });
      await vi.waitFor(() => expect((byRole(host, 'slider', 'Amount') as HTMLInputElement).value).toBe('12'));
      device.changeOnDevice(0, { values: [4, 0] });
      await vi.waitFor(() => expect((byRole(host, 'slider', 'Amount') as HTMLInputElement).value).toBe('4'));
    }
  });
});

describe('a number that follows the length of the track', () => {
  const follow = { generator: 'gamma', values: [100] };

  it('draws its range to the length of the selected track and keeps the stored value as written', async () => {
    const device = new FakeDevice(tracks({ 0: { on: true, ...follow }, 1: { on: true, ...follow } }));
    const { host } = open(device);
    await ready(host);
    await vi.waitFor(() => expect((byRole(host, 'slider', 'Hits') as HTMLInputElement | undefined)?.max).toBe('16'));
    const hits = byRole(host, 'slider', 'Hits') as HTMLInputElement;
    expect(hits.min).toBe('0');
    expect(hits.value).toBe('16'); // plays 16: the stored 100 is limited to the length
    expect(device.tracks[0]?.values).toEqual([100]);
    // a longer track gets the stored value back
    device.length = 128;
    (allByRole(host, 'button').find((b) => b.classList.contains('mt-select') && b.textContent.startsWith('2')) as HTMLButtonElement).click();
    await vi.waitFor(() => expect((byRole(host, 'slider', 'Hits') as HTMLInputElement).max).toBe('128'));
    expect((byRole(host, 'slider', 'Hits') as HTMLInputElement).value).toBe('100');
  });
});

describe('the steps that play', () => {
  it('fills the trigs that the mask picks, outlines the other trigs and leaves the steps with no trig dark, in the list and in the passes', async () => {
    const device = new FakeDevice(tracks({ 0: { on: true } })); // the fake device's mask 0x55: steps 1, 3, 5, ...
    device.trigs.set(0, maskOf(1, 2, 13, 14));
    const { host } = open(device);
    await ready(host);
    await vi.waitFor(() => expect(allByRole(host, 'img', /^Now/)).toHaveLength(1));
    for (const cells of [allByRole(host, 'img', /^Now/)[0]!, allByRole(host, 'img', /^Playing now/)[0]!]) {
      const states = [...cells.querySelectorAll('.mt-cell')].map((cell) => (cell.classList.contains('on') ? 'plays' : cell.classList.contains('rests') ? 'rests' : ''));
      expect(states).toEqual(['plays', 'rests', '', '', '', '', '', '', '', '', '', '', 'plays', 'rests', '', '']);
    }
    expect(allByRole(host, 'img', /^Now/)[0]!.getAttribute('aria-label')).toBe('Now: 2 of 4 trigs play: 1, 13');
    expect(allByRole(host, 'img', /^Playing now/)[0]!.getAttribute('aria-label')).toBe('Playing now: 2 of 4 trigs play');
  });

  it('says that a track with no trigs has none', async () => {
    const device = new FakeDevice(tracks({ 0: { on: true } }));
    device.trigs.set(0, maskOf());
    const { host } = open(device);
    await ready(host);
    await vi.waitFor(() => expect(host.querySelector('.mt-passes')?.textContent).toContain('This track has no trigs to play.'));
    expect(allByRole(host, 'img', 'This track has no trigs to play.')).toHaveLength(1);
    expect(host.querySelectorAll('.mt-cell.on, .mt-cell.rests')).toHaveLength(0);
  });

  it.each([
    ['the trigs are unknown', 'The trigs are not known yet.', undefined],
    ['the mantra on the device is older', 'Update Mantra on the device to see the steps.', 'getTrigs'],
    ['the mantra on the device has no GetScript', 'Update Mantra on the device to see the steps.', 'getScript'],
  ])('draws no passes and says why when %s', async (_case, text, lacks) => {
    const device = new FakeDevice(tracks({ 0: { on: true } }));
    if (lacks !== 'getScript') device.trigs.set(0, new Uint8Array(0));
    const { host } = open(device, lacks);
    await ready(host);
    await vi.waitFor(() => expect(host.querySelector('.mt-passes')?.textContent).toContain(text));
    expect(allByRole(host, 'img', /^Now/)).toHaveLength(0);
  });
});

describe('the steps of a short track', () => {
  it('draws only the steps the track has in the list, and says how many trigs play', async () => {
    const device = new FakeDevice(tracks({ 0: { on: true } }));
    device.length = 12;
    const { host } = open(device);
    await ready(host);
    await vi.waitFor(() => expect(allByRole(host, 'img', /^Playing now/)).toHaveLength(1));
    const strip = allByRole(host, 'img', /^Playing now/)[0]!;
    expect(strip.querySelectorAll('.mt-cell')).toHaveLength(12);
    expect(strip.querySelectorAll('.mt-cell.on')).toHaveLength(6);
    expect(strip.getAttribute('aria-label')).toBe('Playing now: 6 of 12 trigs play');
  });
});

describe('the next passes', () => {
  it('shows "Now" first and the passes after it, each as a text alternative of the steps that play', async () => {
    const device = new FakeDevice(tracks({ 0: { on: true } }));
    const { host } = open(device);
    await ready(host);
    await vi.waitFor(() => expect(allByRole(host, 'img', /^(Now|\+\d): /)).toHaveLength(8));
    const rows = allByRole(host, 'img', /^(Now|\+\d): /).map((el) => el.getAttribute('aria-label'));
    expect(rows[0]).toBe('Now: 8 of 16 trigs play: 1, 3, 5, 7, 9, 11, 13, 15');
    expect(rows[1]).toMatch(/^\+1: 8 of 16 trigs play: 2, 4/);
    expect(rows[7]).toMatch(/^\+7:/);
  });

  it('draws only the steps of the track\'s length', async () => {
    const device = new FakeDevice(tracks({ 0: { on: true } }));
    device.length = 12;
    const { host } = open(device);
    await ready(host);
    await vi.waitFor(() => expect(allByRole(host, 'img', /^(Now|\+\d): /)).toHaveLength(8));
    const first = allByRole(host, 'img', /^Now/)[0]!;
    expect(first.getAttribute('aria-label')).toContain('of 12 trigs');
    expect(first.querySelectorAll('.mt-cell')).toHaveLength(12);
  });

  it('wraps a long pass at each bar', async () => {
    const device = new FakeDevice(tracks({ 0: { on: true } }));
    device.length = 40;
    const { host } = open(device);
    await ready(host);
    await vi.waitFor(() => expect(allByRole(host, 'img', /^Now/)).toHaveLength(1));
    const now = allByRole(host, 'img', /^Now/)[0]!;
    expect([...now.querySelectorAll('.mt-cells')].map((row) => row.querySelectorAll('.mt-cell').length)).toEqual([16, 16, 8]);
  });

  it('says why there is nothing to show for a track that is off', async () => {
    const device = new FakeDevice(tracks());
    const { host } = open(device);
    await ready(host);
    expect(host.querySelector('.mt-passes')?.textContent).toContain('Turn the track on');
  });
});

describe('closing', () => {
  it('stops asking the device', async () => {
    vi.useFakeTimers();
    onTestFinished(() => void vi.useRealTimers());
    const device = new FakeDevice(tracks({ 0: { on: true } }));
    const { host, dispose } = open(device);
    await ready(host);
    await vi.waitFor(() => expect(device.count('getState')).toBeGreaterThan(1));
    dispose();
    await vi.advanceTimersByTimeAsync(20);
    const asked = device.calls.length;
    await vi.advanceTimersByTimeAsync(2000);
    expect(device.calls.length).toBe(asked);
  });
});
