// @vitest-environment happy-dom
import { createComponent, type ComponentProps } from 'solid-js';
import { render } from 'solid-js/web';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { EditorView } from '@codemirror/view';
import ScriptEditor from '../workbench/script-editor/ScriptEditor';
import { CHECK_AFTER_MS } from '../workbench/script-editor/script-check';
import { FakeClock } from './page-support/fake-device';
import { ScriptLibrary } from '../workbench/script-editor/script-library';
import { allByRole, byRole } from './page-support/page-queries';

type ScriptVm = Awaited<ReturnType<ComponentProps<typeof ScriptEditor>['interpreter']>>;

/**
 * The picked steps depend on the size of the loaded file, the first param and the pass (`byPass` steps more each pass).
 * A pass from `failFrom` fails. A load after the first `loads` fails.
 */
const fakeInterpreter =
  ({ failFrom = Infinity, loads = Infinity, byPass = 4 } = {}) =>
  async (): Promise<ScriptVm> => {
    let size = 0;
    return {
      load: (bytes) => ((size = bytes.length), loads-- > 0 ? null : 'bad-file'),
      run: ({ pass, length, params = [] }) =>
        pass >= failFrom
          ? { error: 'divide-by-zero' }
          : { steps: Array.from({ length }, (_, s) => (s < (size + (params[0] ?? 0) + byPass * pass) % length ? 'x' : '.')).join('') },
    };
  };

// happy-dom sends `selectionchange` during the call that moves the selection. CodeMirror fails on this. A browser sends it later.
window.addEventListener('selectionchange', (event) => event.stopImmediatePropagation(), true);

afterEach(() => {
  document.body.innerHTML = '';
});

const script = (result: string) => `fn generate(ctx: ctx) -> bools { return ${result}; }`;

/** The editor on a fake clock and interpreter, with the preview ready. */
async function opened(given?: Parameters<typeof fakeInterpreter>[0]) {
  const clock = new FakeClock();
  const host = document.body.appendChild(document.createElement('div'));
  const interpreter = fakeInterpreter(given);
  // no device: the tests of saved scripts are script-library's
  const library = new ScriptLibrary({ files: {} as never, device: { tellsReading: () => undefined } as never, clock });
  const saving = { library, off: () => ({ why: 'No device.' }), revision: () => undefined };
  const dispose = render(() => createComponent(ScriptEditor, { clock, interpreter, saving }), host);
  const button = (name: RegExp) => byRole(host, 'button', name) as HTMLButtonElement;
  await vi.waitFor(async () => {
    await clock.advance(0);
    expect(button(/^Play$/).disabled).toBe(false);
  });
  const click = async (name: RegExp) => {
    button(name).click();
    await clock.advance(0);
  };
  return {
    clock,
    host,
    button,
    click,
    dispose,
    steps: () => allByRole(host, 'button', /^Step /).map((step) => step.getAttribute('aria-label')),
    at: () => host.querySelector('[aria-current=step]')?.getAttribute('aria-label'),
    pass: () => host.querySelector('.mt-transport-pass')?.textContent.trim(),
    failure: () => byRole(host, 'alert')?.textContent,
  };
}

/** One pass of 16 sixteenths at 120 BPM. */
const PASS_MS = 16 * 125;

describe('the script editor', () => {
  it('shows a mistake with its place, keeps the old preview, and shows the new steps when it is fixed', async () => {
    const { clock, host, steps, dispose } = await opened();
    const view = EditorView.findFromDOM(host.querySelector('.cm-editor') as HTMLElement)!;
    const type = async (text: string) => {
      view.dispatch({ changes: { from: 0, to: view.state.doc.length, insert: text } });
      await clock.advance(CHECK_AFTER_MS);
    };
    const before = steps();

    await type(script('nothing'));
    const problem = () => host.querySelector('.mt-problem');
    const first = problem();
    expect(first?.textContent).toContain('line 1, column 41');
    expect(first?.textContent).toContain('nothing');
    expect(host.textContent).toContain('Old preview');
    expect(steps()).toEqual(before);
    (first as HTMLButtonElement).click();
    expect(view.state.selection.main.head).toBe(40);
    // the same problem keeps its line, so a screen reader does not read it again
    await type(` ${script('nothing')}`);
    expect(problem()).toBe(first);
    expect(first?.textContent).toContain('column 42');

    // the fake picks by the file's size and the first param: enough for another trig step
    await type(`param extra 0..15 = 8;\n${script('ctx.none()')}`);
    expect(problem()).toBeNull();
    expect(host.textContent).not.toContain('Old preview');
    expect(steps()).not.toEqual(before);
    dispose();
  });

  it('plays the steps with a trig that the user added, and goes on to the next pass', async () => {
    const { clock, button, click, at, pass, dispose } = await opened();
    const added = button(/^Step 2,/);
    await click(/^Step 2,/);
    expect(added.getAttribute('aria-pressed')).toBe('true');

    await click(/^Play$/);
    expect(at()).toMatch(/^Step 1,/);
    // a sixteenth at 120 BPM
    await clock.advance(125);
    expect(at()).toMatch(/^Step 2,/);
    // the same button, so that the focus and a slow click are not lost
    expect(button(/^Step 2,/)).toBe(added);
    await clock.advance(PASS_MS - 125);
    expect(at()).toMatch(/^Step 1,/);
    expect(pass()).toBe('Pass 2');

    await click(/^Stop$/);
    expect(at()).toBeUndefined();
    expect(pass()).toBe('Pass 1');
    dispose();
    expect(clock.waiting).toBe(0);
  });

  it('steps through the passes while stopped, and plays from the first', async () => {
    const { button, click, pass, steps, dispose } = await opened();
    const first = steps();
    expect(button(/^Previous pass$/).disabled).toBe(true);
    await click(/^Next pass$/);
    await click(/^Next pass$/);
    expect(pass()).toBe('Pass 3');
    expect(steps()).not.toEqual(first);
    await click(/^Previous pass$/);
    expect(pass()).toBe('Pass 2');

    await click(/^Play$/);
    expect(pass()).toBe('Pass 1');
    expect(steps()).toEqual(first);
    expect(button(/^Previous pass$/).disabled).toBe(true);
    expect(button(/^Next pass$/).disabled).toBe(true);
    dispose();
  });

  it('marks a trig that changes during a pass, and uses it from the next pass', async () => {
    const { clock, button, click, dispose } = await opened();
    await click(/^Play$/);
    const step = button(/^Step 1,/);
    const made = step.getAttribute('aria-label')!;
    await click(/^Step 1,/);
    expect(step.getAttribute('aria-label')).toBe(`${made}, trig removed for the next pass`);
    await clock.advance(PASS_MS);
    expect(step.getAttribute('aria-label')).toBe('Step 1, no trig');
    dispose();
  });

  it('uses a changed script and a changed param from the next pass while it plays', async () => {
    // only a change can change the steps
    const { clock, host, click, steps, dispose } = await opened({ byPass: 0 });
    const view = EditorView.findFromDOM(host.querySelector('.cm-editor') as HTMLElement)!;
    await click(/^Play$/);
    const first = steps();
    const text = `param more 0..8 = 0;\n${script('ctx.none()')}`;
    view.dispatch({ changes: { from: 0, to: view.state.doc.length, insert: text } });
    await clock.advance(CHECK_AFTER_MS);
    await clock.advance(PASS_MS - CHECK_AFTER_MS - 1);
    expect(steps()).toEqual(first);
    await clock.advance(1);
    const second = steps();
    expect(second).not.toEqual(first);

    const more = byRole(host, 'slider', 'More') as HTMLInputElement;
    more.value = '3';
    more.dispatchEvent(new Event('input', { bubbles: true }));
    await clock.advance(PASS_MS - 1);
    expect(steps()).toEqual(second);
    await clock.advance(1);
    expect(steps()).not.toEqual(second);
    dispose();
  });

  it('says why a later pass stopped the playback, until a change', async () => {
    const { clock, click, at, pass, failure, dispose } = await opened({ failFrom: 2 });
    await click(/^Play$/);
    await clock.advance(2 * PASS_MS);
    expect(at()).toBeUndefined();
    expect(pass()).toBe('Pass 1');
    expect(failure()).toBe('Pass 3 stopped: the script divided by 0.');
    await click(/^Step 2,/);
    expect(failure()).toBeUndefined();
    dispose();
  });

  it('can still stop after the interpreter refuses a script during playback', async () => {
    const { click, button, at, failure, dispose } = await opened({ loads: 1 });
    await click(/^Play$/);
    await click(/^Step 2,/);
    expect(failure()).toBe('The preview cannot read this script.');
    expect(button(/^Stop$/).disabled).toBe(false);
    await click(/^Stop$/);
    expect(at()).toBeUndefined();
    dispose();
  });

  it('asks before an example replaces a changed text', async () => {
    const { clock, host, button, click, dispose } = await opened();
    const view = EditorView.findFromDOM(host.querySelector('.cm-editor') as HTMLElement)!;
    const text = () => view.state.doc.toString();
    await click(/^Wander$/);
    expect(text()).toContain('param hits');
    expect(byRole(host, 'alert')).toBeUndefined();

    view.dispatch({ changes: { from: 0, insert: '// mine\n' } });
    await click(/^Simple$/);
    await click(/^Cancel$/);
    expect(document.activeElement).toBe(button(/^Simple$/));
    expect(text()).toContain('// mine');
    await click(/^Simple$/);
    await click(/^Replace$/);
    expect(text()).toContain('param keep');
    await clock.advance(CHECK_AFTER_MS);
    dispose();
  });
});
