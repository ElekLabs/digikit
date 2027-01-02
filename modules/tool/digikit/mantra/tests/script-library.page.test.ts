// @vitest-environment happy-dom
// Saved scripts on the whole page: the Script tab over the memory channel, its card folder and the fake mantra.
import { createComponent } from 'solid-js';
import { render } from 'solid-js/web';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { EditorView } from '@codemirror/view';
import { QueryRefusal, createMemoryModuleChannel, createModuleClient, memoryQueryService, type ServiceHandlers } from '@digi/module-ui';
import page from '../workbench/index';
import { compiledBytes } from '../workbench/script-editor/script-library';
// loaded with the file, so that the tab's lazy load does not wait on the transform of the editor
import '../workbench/script-editor/ScriptTab';
import { Mantra } from '../workbench/gen/mantra_pb.js';
import { FakeDevice, track } from './page-support/fake-device';
import { allByRole, byRole } from './page-support/page-queries';

// the page loads the interpreter's wasm itself
vi.mock('../workbench/script-editor/interpreter', async () => ({ loadInterpreter: (await import('./page-support/fake-device')).fakeInterpreter().load }));
// happy-dom sends `selectionchange` during the call that moves the selection. CodeMirror fails on this. A browser sends it later.
window.addEventListener('selectionchange', (event) => event.stopImmediatePropagation(), true);

const schema = { module: 'digikit/mantra', name: 'Mantra', version: 1, settings: [] } as const;

const disposers: (() => void)[] = [];
afterEach(() => {
  for (const dispose of disposers.splice(0)) dispose();
  document.body.innerHTML = '';
});

const METHODS = ['getGenerator', 'getParam', 'getScript', 'getTracks', 'setTrack', 'getState', 'getTrigs', 'loadScripts'] as const;

/** The page with its Script tab open. `lacks`: a method that the mantra on the device does not have, or all of them. */
async function opened(device: FakeDevice, reachable = true) {
  const handlers = Object.fromEntries(
    METHODS.map((method) => [
      method,
      async (request: never) => {
        const out = await (device.service[method] as (r: never) => Promise<{ ok: boolean; value?: unknown }>)(request);
        if (!out.ok) throw new QueryRefusal(1);
        return out.value;
      },
    ]),
  ) as unknown as ServiceHandlers<typeof Mantra>;
  const { channel } = createMemoryModuleChannel(schema, { service: memoryQueryService(Mantra, handlers), files: device.files, current: () => reachable });
  const host = document.body.appendChild(document.createElement('div'));
  disposers.push(render(() => createComponent(page.Page, { client: createModuleClient(channel) }), host));
  byRole(host, 'tab', 'Script')!.click();
  await vi.waitFor(() => expect(host.querySelector('.cm-editor')).not.toBeNull());

  const tab = () => host.querySelector('#mt-script') as HTMLElement;
  const button = (name: string) => byRole(tab(), 'button', name) as HTMLButtonElement;
  const name = () => tab().querySelector('.mt-name input') as HTMLInputElement;
  const editor = () => EditorView.findFromDOM(tab().querySelector('.cm-editor') as HTMLElement)!;
  return {
    host,
    button,
    name,
    rename: (value: string) => {
      name().value = value;
      name().dispatchEvent(new Event('input', { bubbles: true }));
    },
    text: () => editor().state.doc.toString(),
    type: (text: string) => editor().dispatch({ changes: { from: 0, to: editor().state.doc.length, insert: text } }),
    why: () => tab().querySelector('#mt-save-why')!.textContent,
    unsaved: () => tab().querySelector('.mt-unsaved') !== null,
    question: () => byRole(tab(), 'alert', /Cancel$/)?.textContent,
    says: (text: string) => vi.waitFor(() => expect(tab().textContent).toContain(text), { timeout: 3000 }),
    rows: () => [...tab().querySelectorAll('.mt-saved-name')].map((row) => row.textContent),
  };
}

const script = (result: string) => `fn generate(ctx: ctx) -> bools { return ${result}; }`;
const oneTrack = () => new FakeDevice([track(0, { on: true })]);
const withSaved = (...names: string[]) => {
  const device = oneTrack();
  for (const name of names) {
    const text = `// ${name}\n${script('ctx.none()')}`;
    device.files.set(`${name}.gen`, new TextEncoder().encode(text));
    device.files.set(`${name}.script`, compiledBytes(text)!);
  }
  return device;
};

describe('saved scripts', () => {
  it('saves the script under its name, which the Tracks tab then offers, and marks later changes', async () => {
    const device = oneTrack();
    const view = await opened(device);
    await view.says('No saved scripts yet.');
    expect([view.why(), view.button('Save').disabled, view.unsaved()]).toEqual(['Type a name.', true, false]);

    view.rename('Mine');
    view.type(script('ctx.trigs.copy()'));
    expect(view.unsaved()).toBe(true);
    view.button('Save').click();
    await view.says('Saved. Choose it as a generator in Tracks.');
    expect([...device.files.keys()]).toEqual(['Mine.gen', 'Mine.script']);
    expect([view.unsaved(), view.rows()]).toEqual([false, ['Mine']]);
    await vi.waitFor(() => expect(allByRole(view.host, 'combobox', 'Generator')[0]!.textContent).toContain('Mine'));

    view.type(script('ctx.none()'));
    expect(view.unsaved()).toBe(true);
    // its own name: no question
    view.button('Save').click();
    expect(view.question()).toBeUndefined();
    await view.says('Saved. Choose');
  });

  it('says why Save is off: a bad name, a shipped name, errors and 8 saved scripts', async () => {
    const view = await opened(withSaved(...Array.from({ length: 8 }, (_, n) => `s${n}`)));
    await view.says('s7');
    view.rename('a/b');
    expect(view.why()).toBe('Use only letters, digits, spaces, - and _.');
    view.rename('Wander');
    expect(view.why()).toBe('A script that comes with Mantra has this name.');
    view.rename('Mine');
    expect(view.why()).toBe('There are already 8 saved scripts. Delete one first.');
    view.rename('S1');
    expect([view.why(), view.button('Save').disabled]).toEqual(['', false]);
    view.type('fn nothing');
    await vi.waitFor(() => expect(view.why()).toBe('Fix the errors in the script first.'));
  });

  it('asks before it replaces a changed text, and before it saves over another script', async () => {
    const device = withSaved('Other');
    const view = await opened(device);
    await view.says('Other');
    view.type('mine');
    view.button('Open Other').click();
    expect(view.question()).toContain('Replace your script?');
    view.button('Cancel').click();
    expect([view.text(), view.question()]).toEqual(['mine', undefined]);

    view.type(script('ctx.none()'));
    view.rename('other');
    view.button('Save').click();
    expect(view.question()).toContain('Replace the saved script Other?');
    view.button('Cancel').click();
    expect(new TextDecoder().decode(device.files.get('Other.gen'))).toContain('// Other');

    view.button('Open Other').click();
    view.button('Replace').click();
    await vi.waitFor(() => expect(view.text()).toContain('// Other'));
    expect([view.name().value, view.unsaved()]).toEqual(['Other', false]);
  });

  it('asks before it deletes, and keeps the text of the deleted script as not saved', async () => {
    const device = withSaved('Other');
    const view = await opened(device);
    await view.says('Other');
    view.button('Open Other').click();
    await vi.waitFor(() => expect(view.name().value).toBe('Other'));

    view.button('Delete Other').click();
    expect(view.question()).toContain('Delete Other? Tracks that use it play all their trigs.');
    // the text is not saved any more, also when the device keeps the script
    await device.service.loadScripts({});
    device.service.loadScripts = async () => ({ ok: true, value: {} as never });
    view.button('Delete').click();
    await view.says('The script is deleted from the card, but the device still has it.');
    expect([...device.files.keys()]).toEqual([]);
    expect(view.unsaved()).toBe(true);
  });

  it('marks an opened text that the device does not play as not saved, and says why', async () => {
    const device = withSaved('Other');
    device.files.set('Other.script', new Uint8Array([1]));
    const view = await opened(device);
    await view.says('Other');
    view.button('Open Other').click();
    await view.says('The device plays an older version. Save to update it.');
    expect(view.unsaved()).toBe(true);
    view.button('Save').click();
    await view.says('Saved. Choose');
    expect(view.unsaved()).toBe(false);
  });

  it('answers a question with Cancel on Escape, and drops it when an example is chosen', async () => {
    const view = await opened(withSaved('Other'));
    await view.says('Other');
    view.type('mine');
    view.button('Open Other').click();
    view.button('Open Other').dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }));
    expect([view.question(), view.text()]).toEqual([undefined, 'mine']);

    view.button('Delete Other').click();
    view.type(script('ctx.none()'));
    view.button('Open Other').click();
    view.button('Replace').click();
    await vi.waitFor(() => expect(view.text()).toContain('// Other'));
    view.button('Delete Other').click();
    const example = view.host.querySelector('[aria-label="Example"] button') as HTMLButtonElement;
    example.click();
    expect(view.question()).toBeUndefined();
  });

  it('cannot open a script with no text, and says why', async () => {
    const device = oneTrack();
    device.files.set('Bare.script', new Uint8Array([1]));
    const view = await opened(device);
    await view.says('It has no text on the card, so you cannot open it.');
    expect([view.button('Open Bare').disabled, view.button('Delete Bare').disabled]).toEqual([true, false]);
  });

  it('asks for an update of a mantra that cannot say when it has read the card', async () => {
    const device = oneTrack();
    device.scriptsReading = 0;
    const view = await opened(device);
    view.rename('Mine');
    await vi.waitFor(() => expect(view.why()).toBe('Update Mantra on the device to use saved scripts.'));
    expect(view.button('Save').disabled).toBe(true);
  });

  it('works as an editor with no device, and says why it cannot save', async () => {
    const view = await opened(oneTrack(), false);
    await vi.waitFor(() => expect(view.why()).toBe('Connect a device or the emulator to save scripts.'));
    view.rename('Mine');
    expect(view.button('Save').disabled).toBe(true);
    view.type(script('ctx.none()'));
    expect(view.unsaved()).toBe(true);
  });

  it('says why a first read failed and tries it again', async () => {
    const device = oneTrack();
    device.fail.set('getGenerator', { kind: 'refused', code: 1 });
    const view = await opened(device);
    await view.says('The device did not accept that.');
    view.button('Try again').click();
    await view.says('No saved scripts yet.');
  });
});
