// Level integration: a real pointer click on every title bar control. A control can be covered (a drag region, an overlay) so that its
// own handler never runs: `elementFromPoint` at the centre must return the control, and the click must make it react.
import { afterAll, beforeAll, describe, expect, test } from 'vitest';
import { byRole, startPreview, type Locator, type Preview, type PreviewPage } from './preview';

let preview: Preview;
beforeAll(async () => {
  preview = await startPreview();
});
afterAll(() => preview?.stop());

/** The control is the topmost element at its box centre (or holds it). */
const hit = (p: PreviewPage, target: Locator) =>
  p.eval<boolean>(`(() => {
    const el = ${target};
    const r = el.getBoundingClientRect();
    const top = document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2);
    return !!top && (top === el || el.contains(top));
  })()`);

interface Control {
  name: string;
  target: Locator;
  /** What the click does: a menu opens, aria-pressed flips, or the label changes. */
  reaction: 'menu' | 'pressed' | 'label' | 'status';
  menu?: Locator;
  /** The status line the run leaves (the session runs it, so the page shows its result and the host sees no call of its own). */
  status?: string;
}

const CONTROLS: Control[] = [
  { name: 'Sidebar toggle', target: byRole('button', 'Sidebar'), reaction: 'pressed' },
  {
    name: 'Workspace menu',
    target: byRole('button', 'Workspace'),
    reaction: 'menu',
    menu: byRole('menu', 'Workspace'),
  },
  { name: 'Target menu', target: byRole('button', 'Target'), reaction: 'menu', menu: byRole('menu', 'Target') },
  { name: 'Pause', target: byRole('button', /^(Pause|Run)/), reaction: 'label' },
  // the Reload button's name carries its detail ("Reload" and what the next press does); the arrow is "Reload options"
  { name: 'Reload', target: byRole('button', /^Reload(?! options)/), reaction: 'status', status: 'Reloaded at' },
  {
    name: 'Reload arrow',
    target: byRole('button', 'Reload options'),
    reaction: 'menu',
    menu: byRole('menu', 'Reload options'),
  },
  { name: 'Modules', target: byRole('button', 'Modules'), reaction: 'status', status: 'Reload: booted' },
  {
    name: 'Modules arrow',
    target: byRole('button', 'Modules options'),
    reaction: 'menu',
    menu: byRole('menu', 'Modules options'),
  },
  { name: 'Instruments', target: byRole('button', 'Instruments'), reaction: 'pressed' },
  { name: 'Inspector', target: byRole('button', 'Inspector'), reaction: 'pressed' },
];

describe('title bar clicks', () => {
  test('the Target menu opens during a job on the target and greys what waits for it', async () => {
    const p = await preview.newPage();
    await p.openClean('page=emulator&setup&mode=modules');
    await p.workspaceOpen();
    await p.click(byRole('button', 'Transfer'));
    const box = `${byRole('checkbox', /^Install (analog|bd|pluck)/).all}.find((x) => !x.disabled)`;
    await p.until(box);
    await p.eval(`${box}.click()`);
    const install = byRole('button', /^Install/);
    await p.until(`${install} && !(${install}).disabled`);
    await p.eval('window.__sim.holdUploads()');
    await p.click(install);
    await p.until('window.__sim.counts.heldUploads > 0', 'the install job to run');

    // `click` fails on a disabled button
    await p.click(byRole('button', 'Target'));
    const menu = byRole('menu', 'Target');
    const within = { within: menu };
    const rows = [
      byRole('menuitemcheckbox', /^Emulator/, within),
      byRole('menuitem', /^(Start|Stop) Emulator/, within),
      byRole('menuitem', 'Rescan Devices', within),
    ];
    for (const row of rows) await p.until(`(${row})?.getAttribute('aria-disabled') === 'true'`);
    const reason = await p.eval<string>(`(${rows[2]}).title`);
    const holder = reason.replace(/^Wait for (.*) to finish$/, '$1');
    await p.until(`(${menu}).textContent.includes(${JSON.stringify(`${holder}…`)})`);
    for (const name of ['Firmware', 'Card']) {
      await p.click(byRole('menuitem', new RegExp(`^${name}`), within));
      await p.until(byRole('menu', name).toString());
    }

    await p.eval('window.__sim.releaseUploads()');
    for (const row of rows) await p.until(`(${row}) && !(${row}).hasAttribute('aria-disabled')`);
  });

  for (const control of CONTROLS) {
    test(`${control.name}: the centre is the control and a click makes it react`, async (ctx) => {
      const p = await preview.newPage();
      await p.openClean('page=emulator');
      // Reload and Modules act on the open workspace: the start has opened one when the trigger carries its name
      await p.workspaceOpen();
      const present = await p.eval<boolean>(`!!${control.target}`);
      // a control that the preview state does not show is skipped, not faked
      if (!present) return ctx.skip();
      expect(await hit(p, control.target), `${control.name} is covered at its centre`).toBe(true);
      const read = `(() => { const el = ${control.target}; return el.getAttribute('aria-pressed') + '|' + el.getAttribute('aria-label'); })()`;
      const state = () => p.eval<string>(read);
      const before = await state();
      await p.pointerClick(control.target);
      if (control.reaction === 'menu') {
        // a closed menu is not shown, so it is there exactly while it is open
        await p.until(`${control.menu}`);
        await p.key('Escape');
        await p.until(`!${control.menu}`);
      } else if (control.reaction === 'pressed' || control.reaction === 'label') {
        await p.until(`${read} !== ${JSON.stringify(before)}`);
        await p.pointerClick(control.target);
        await p.until(`${read} === ${JSON.stringify(before)}`);
      } else {
        await p.until(`document.body.innerText.includes(${JSON.stringify(control.status)})`);
      }
      expect(await state()).toBe(before);
    });
  }
});
