// Level integration: a real pointer click on every title bar control. A control can be covered (a drag region, an overlay) so that its
// own handler never runs: `elementFromPoint` at the centre must return the control, and the click must make it react.
import { afterAll, beforeAll, describe, expect, test } from 'vitest';
import { startPreview, type Preview, type PreviewPage } from './preview';

let preview: Preview;
beforeAll(async () => {
  preview = await startPreview();
});
afterAll(() => preview?.stop());

const q = (selector: string) => JSON.stringify(selector);

/** The control is the topmost element at its box centre (or holds it). */
const hit = (p: PreviewPage, selector: string) =>
  p.eval<boolean>(`(() => {
    const el = document.querySelector(${q(selector)});
    const r = el.getBoundingClientRect();
    const top = document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2);
    return !!top && (top === el || el.contains(top));
  })()`);

interface Control {
  name: string;
  selector: string;
  /** What the click does: a menu opens, aria-pressed flips, or the label changes. */
  reaction: 'menu' | 'pressed' | 'label' | 'status';
  menu?: string;
  /** The status line the run leaves (the session runs it, so the page shows its result and the host sees no call of its own). */
  status?: string;
}

const CONTROLS: Control[] = [
  { name: 'Sidebar toggle', selector: 'button[aria-label="Sidebar"]', reaction: 'pressed' },
  { name: 'Workspace menu', selector: '.workspace-trigger', reaction: 'menu', menu: 'Workspace' },
  { name: 'Target menu', selector: '.target-trigger', reaction: 'menu', menu: 'Target' },
  { name: 'Pause', selector: 'button[aria-label^="Pause"], button[aria-label^="Run"]', reaction: 'label' },
  { name: 'Reload', selector: '.reload-split .split-main', reaction: 'status', status: 'Reloaded at' },
  { name: 'Reload arrow', selector: 'button[aria-label="Reload options"]', reaction: 'menu', menu: 'Reload options' },
  { name: 'Modules', selector: '.modules-split .split-main', reaction: 'status', status: 'Reload: booted' },
  {
    name: 'Modules arrow',
    selector: 'button[aria-label="Modules options"]',
    reaction: 'menu',
    menu: 'Modules options',
  },
  { name: 'Instruments', selector: 'button[aria-label="Instruments"]', reaction: 'pressed' },
  { name: 'Inspector', selector: 'button[aria-label="Inspector"]', reaction: 'pressed' },
];

describe('title bar clicks', () => {
  for (const control of CONTROLS) {
    test(`${control.name}: the centre is the control and a click makes it react`, async (ctx) => {
      const p = await preview.newPage();
      await p.openClean('page=emulator');
      // Reload and Modules act on the open workspace: the start has opened one when the trigger carries its name
      await p.workspaceOpen();
      const present = await p.eval<boolean>(`!!document.querySelector(${q(control.selector)})`);
      // a control that the preview state does not show is skipped, not faked
      if (!present) return ctx.skip();
      expect(await hit(p, control.selector), `${control.name} is covered at its centre`).toBe(true);
      const read = `(() => { const el = document.querySelector(${q(control.selector)}); return el.getAttribute('aria-pressed') + '|' + el.getAttribute('aria-label'); })()`;
      const state = () => p.eval<string>(read);
      const before = await state();
      await p.pointerClick(control.selector);
      if (control.reaction === 'menu') {
        const menu = `document.querySelector('.menu-popover[aria-label=${JSON.stringify(control.menu)}]')`;
        await p.until(`${menu}?.matches(':popover-open')`);
        await p.key('Escape');
        await p.until(`!${menu}.matches(':popover-open')`);
      } else if (control.reaction === 'pressed' || control.reaction === 'label') {
        await p.until(`${read} !== ${JSON.stringify(before)}`);
        await p.pointerClick(control.selector);
        await p.until(`${read} === ${JSON.stringify(before)}`);
      } else {
        await p.until(`document.body.innerText.includes(${JSON.stringify(control.status)})`);
      }
      expect(await state()).toBe(before);
    });
  }
});
