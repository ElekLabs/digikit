// @vitest-environment happy-dom
// The Workbench page over the memory channel, answered by the preview's sample instrument.
import { createComponent } from 'solid-js';
import { render } from 'solid-js/web';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { createMemoryModuleChannel, createModuleClient, memoryQueryService } from '@digi/module-ui';
import { Mappings, Stage } from '../workbench/gen/midi_mappings_pb.js';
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
const form = (host: HTMLElement) => host.querySelector('form');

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
    expect(row(host, 'FILTER FREQUENCY')?.textContent).toContain('CC 74, channel 1, 0 to 127');
    expect(row(host, 'UNKNOWN KNOB')?.textContent).toContain('Module not loaded');
    expect(button(rows(host).at(-1), 'Edit')).toBeUndefined();
  });

  it('names the FX track for a module that is older than the reply field', async () => {
    const device = sample();
    device.fxTrack = 0;
    const host = open(device);
    await vi.waitFor(() => expect(rows(host)).toHaveLength(8));
    expect([...host.querySelectorAll('h2')].map((h) => h.textContent)).toContain('FX');
  });

  it('saves a new range and CC number and deletes a mapping', async () => {
    const device = sample();
    const host = open(device);
    await vi.waitFor(() => expect(rows(host)).toHaveLength(8));
    button(row(host, 'FREQUENCY'), 'Edit')!.click();
    type(row(host, 'FREQUENCY'), 'to', 90);
    type(row(host, 'FREQUENCY'), 'number', 20);
    row(host, 'FREQUENCY')!.querySelector<HTMLButtonElement>('button[type=submit]')!.click();
    await vi.waitFor(() => expect(row(host, 'FREQUENCY')?.textContent).toContain('CC 20, channel 1, 0 to 90'));
    expect(device.mapping(0)).toMatchObject({ number: 20, to: 90 });
    button(row(host, 'RESONANCE'), 'Delete')!.click();
    await vi.waitFor(() => expect(rows(host)).toHaveLength(7));
    expect(device.mapping(1)).toBeUndefined();
  });

  it('writes nothing when the range changed while its form was open, and says that a delete was refused', async () => {
    const device = sample();
    const host = open(device);
    await vi.waitFor(() => expect(rows(host)).toHaveLength(8));
    button(row(host, 'FREQUENCY'), 'Edit')!.click();
    type(row(host, 'FREQUENCY'), 'to', 90);
    device.narrow(0, 60);
    await vi.waitFor(() => expect(row(host, 'FREQUENCY')?.textContent).toContain('0 to 60'), { timeout: 5000 });
    row(host, 'FREQUENCY')!.querySelector<HTMLButtonElement>('button[type=submit]')!.click();
    await vi.waitFor(() => expect(form(host)?.textContent).toContain('Cancel, then edit again.'));
    expect(device.mapping(0)).toMatchObject({ to: 60 });
    // the instrument changes it again, and the page has not read that yet
    device.narrow(0, 50);
    button(row(host, 'FREQUENCY'), 'Delete')!.click();
    await vi.waitFor(() => expect(row(host, 'FREQUENCY')?.textContent).toContain('Not deleted. The mapping changed.'));
    expect(device.mapping(0)).toBeDefined();
  });

  it('says that the mapping exists already', async () => {
    const device = new SampleDevice([...sampleMappings, { ...sampleMappings[0]!, slot: 8, number: 20 }]);
    const host = open(device);
    await vi.waitFor(() => expect(rows(host)).toHaveLength(9));
    const edited = () => rows(host).find((li) => li.textContent.includes('CC 20,'));
    button(edited(), 'Edit')!.click();
    type(edited(), 'number', 74);
    edited()!.querySelector<HTMLButtonElement>('button[type=submit]')!.click();
    await vi.waitFor(() => expect(form(host)?.textContent).toContain('This mapping exists already.'));
    expect(device.mapping(8)).toMatchObject({ number: 20 });
  });

  it('drops the form when the slot is used again', async () => {
    const device = sample();
    const host = open(device);
    await vi.waitFor(() => expect(rows(host)).toHaveLength(8));
    button(row(host, 'FREQUENCY'), 'Edit')!.click();
    device.replace(0, 'AMP PAN', 9);
    await vi.waitFor(() => expect(row(host, 'AMP PAN')).toBeDefined(), { timeout: 5000 });
    expect(form(host)).toBeNull();
  });

  it('drops the form of a mapping that the instrument deleted', async () => {
    const device = sample();
    const host = open(device);
    await vi.waitFor(() => expect(rows(host)).toHaveLength(8));
    button(row(host, 'FREQUENCY'), 'Edit')!.click();
    device.remove(0);
    await vi.waitFor(() => expect(rows(host)).toHaveLength(7), { timeout: 5000 });
    expect(form(host)).toBeNull();
  });

  it('starts and stops LEARN and shows its steps', async () => {
    const device = sample();
    const host = open(device);
    await vi.waitFor(() => expect(button(host, 'Learn')?.disabled).toBe(false));
    button(host, 'Learn')!.click();
    await vi.waitFor(() => expect(host.textContent).toContain('Step 1 of 2'));
    device.learn = { ...device.learn, stage: Stage.CONTROL, name: 'FILTER FREQUENCY' };
    await vi.waitFor(() => expect(host.textContent).toContain('Step 2 of 2'), { timeout: 5000 });
    expect(host.textContent).toContain('FILTER FREQUENCY, Track 1');
    // an action has no knob and no track, and a key or a pad starts it
    device.learn = { ...device.learn, name: 'MANTRA PAGE', target: 0x60, track: 0 };
    await vi.waitFor(() => expect(host.textContent).toContain('Step 2 of 2: send a note or CC. Action: MANTRA PAGE.'), { timeout: 5000 });
    expect(host.querySelector('[role=status]')!.textContent).not.toContain('Track 1');
    button(host, 'Stop')!.click();
    await vi.waitFor(() => expect(device.learn.stage).toBe(Stage.OFF));
  });
});
