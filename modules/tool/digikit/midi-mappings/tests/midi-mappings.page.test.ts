// @vitest-environment happy-dom
// The Workbench page over the memory channel, answered by the preview's sample instrument.
import { createComponent } from 'solid-js';
import { render } from 'solid-js/web';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { createMemoryModuleChannel, createModuleClient, memoryQueryService } from '@digi/module-ui';
import { Mappings, Refusal, Stage } from '../workbench/gen/midi_mappings_pb.js';
import page from '../workbench/index';
import { schema } from '../workbench/preview';
import { sampleMappings } from '../workbench/preview-data';
import { SampleDevice } from '../workbench/preview-device';

const disposers: (() => void)[] = [];
afterEach(() => {
  for (const dispose of disposers.splice(0)) dispose();
  document.body.innerHTML = '';
});

function open(device: SampleDevice) {
  const { channel } = createMemoryModuleChannel(schema, { service: memoryQueryService(Mappings, device.handlers) });
  const host = document.createElement('div');
  document.body.append(host);
  disposers.push(render(() => createComponent(page.Page, { client: createModuleClient(channel) }), host));
  return host;
}

const sample = () => new SampleDevice(sampleMappings);

const rows = (host: HTMLElement) => [...host.querySelectorAll<HTMLElement>('.mm-mapping')];
const row = (host: HTMLElement, name: string) => rows(host).find((li) => li.textContent.includes(name));
const button = (root: HTMLElement | undefined, name: string) =>
  [...(root?.querySelectorAll('button') ?? [])].find((b) => b.textContent === name);
const type = (root: HTMLElement | undefined, field: string, value: number) => {
  const input = root!.querySelector<HTMLInputElement>(`input[name=${field}]`)!;
  input.value = String(value);
  input.dispatchEvent(new InputEvent('input', { bubbles: true }));
};

describe('the MIDI mappings page', () => {
  it('lists the mappings by track, FX and unusable records last, across the pages of the list', async () => {
    const host = open(sample());
    await vi.waitFor(() => expect(rows(host)).toHaveLength(8));
    expect([...host.querySelectorAll('h2')].map((h) => h.textContent)).toEqual(['Learn', 'Track 1', 'Track 2', 'FX', 'Unknown']);
    expect(row(host, 'Filter Frequency')?.textContent).toContain('CC 74, channel 1, 0 to 127');
    expect(row(host, 'Unknown knob')?.textContent).toContain('Module not loaded');
    expect(button(rows(host).at(-1), 'Edit')).toBeUndefined();
  });

  it('saves a new range and CC number and deletes a mapping', async () => {
    const device = sample();
    const host = open(device);
    await vi.waitFor(() => expect(rows(host)).toHaveLength(8));
    button(row(host, 'Frequency'), 'Edit')!.click();
    type(row(host, 'Frequency'), 'to', 90);
    type(row(host, 'Frequency'), 'number', 20);
    row(host, 'Frequency')!.querySelector<HTMLButtonElement>('button[type=submit]')!.click();
    await vi.waitFor(() => expect(row(host, 'Frequency')?.textContent).toContain('CC 20, channel 1, 0 to 90'));
    expect(device.mapping(0)).toMatchObject({ number: 20, to: 90 });
    button(row(host, 'Resonance'), 'Delete')!.click();
    await vi.waitFor(() => expect(rows(host)).toHaveLength(7));
    expect(device.mapping(1)).toBeUndefined();
  });

  it('says that a mapping changed on the instrument and saves nothing', async () => {
    const device = sample();
    const host = open(device);
    await vi.waitFor(() => expect(rows(host)).toHaveLength(8));
    button(row(host, 'Frequency'), 'Edit')!.click();
    type(row(host, 'Frequency'), 'to', 90);
    device.refuse = Refusal.CHANGED;
    row(host, 'Frequency')!.querySelector<HTMLButtonElement>('button[type=submit]')!.click();
    await vi.waitFor(() => expect(host.textContent).toContain('Nothing was saved.'));
    expect(device.mapping(0)).toMatchObject({ to: 127 });
  });

  it('starts and stops LEARN and shows its steps', async () => {
    const device = sample();
    const host = open(device);
    await vi.waitFor(() => expect(button(host, 'Learn')?.disabled).toBe(false));
    button(host, 'Learn')!.click();
    await vi.waitFor(() => expect(host.textContent).toContain('Step 1 of 2'));
    device.learn = { ...device.learn, stage: Stage.CONTROL, owner: 'Filter', name: 'Frequency' };
    await vi.waitFor(() => expect(host.textContent).toContain('Step 2 of 2'), { timeout: 5000 });
    expect(host.textContent).toContain('Filter Frequency, Track 1');
    button(host, 'Stop')!.click();
    await vi.waitFor(() => expect(device.learn.stage).toBe(Stage.OFF));
  });
});
