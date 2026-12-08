// Level integration: the shortcut hints in a real page. They are a layer over the page: showing them must not move any control, they hide
// when the modifier is released, and a click goes through them. What shows for which modifiers is a host test (key-hints.test.ts).
import { afterAll, beforeAll, describe, expect, test } from 'vitest';
import { startPreview, type Preview } from './preview';

let preview: Preview;
beforeAll(async () => {
  preview = await startPreview();
});
afterAll(() => preview?.stop());

const MARKED = '[data-shortcut],[data-shortcut-host]';
const boxes = `JSON.stringify([...document.querySelectorAll(${JSON.stringify(MARKED)})].map((el) => {
  const r = el.getBoundingClientRect();
  return [r.left, r.top, r.width, r.height];
}))`;
// a cap is in the DOM hidden at the corner until its size is known, then placed: shown means every cap is placed
const SHOWN = `(() => {
  const caps = [...document.querySelectorAll('.key-hints .key-hint')];
  return caps.length > 0 && caps.every((c) => c.style.visibility === 'visible');
})()`;
// the layer is mounted once and stays: only its caps come and go
const GONE = "document.querySelectorAll('.key-hints .key-hint').length === 0";

describe('shortcut hints', () => {
  test('holding the modifier shows caps without moving any control, releasing hides them', async () => {
    const p = await preview.newPage();
    await p.openClean('page=emulator');
    const mac = await p.eval<boolean>('/Mac/i.test(navigator.platform + navigator.userAgent)');
    await p.until(`document.querySelector('.reload-split .split-main')`);
    // Reload waits for the first workspace; once the planner enables it the controls have settled (the caps are placed where they are)
    await p.workspaceOpen();
    await p.until(`!document.querySelector('.reload-split .split-main').disabled`);
    const before = await p.eval<string>(boxes);
    expect(JSON.parse(before).length).toBeGreaterThan(5);
    expect(await p.eval<boolean>(GONE)).toBe(true);

    await p.holdModifier();
    await p.until(SHOWN);
    // Reload's cap sits under the Reload button and says its shortcut
    const key = mac ? '⌘R' : 'Ctrl+R';
    const under = await p.eval<boolean>(`(() => {
      const cap = document.querySelector('.key-hints [aria-label=${JSON.stringify(key)}]')?.closest('.key-hint');
      const button = document.querySelector('.reload-split .split-main');
      return !!cap && cap.getBoundingClientRect().top >= button.getBoundingClientRect().bottom;
    })()`);
    expect(under, `a cap ${key} under Reload`).toBe(true);
    expect(await p.eval<string>(boxes)).toBe(before);

    await p.releaseModifier();
    await p.until(GONE);
    expect(await p.eval<string>(boxes)).toBe(before);
  });

  test('a real click goes through the layer to the control', async () => {
    const p = await preview.newPage();
    await p.openClean('page=emulator');
    const button = 'button[aria-label="Instruments"]';
    const pressed = () =>
      p.eval<string>(`document.querySelector(${JSON.stringify(button)}).getAttribute('aria-pressed')`);
    const was = await pressed();
    await p.holdModifier();
    await p.until(SHOWN);
    await p.click(button);
    await p.until(
      `document.querySelector(${JSON.stringify(button)}).getAttribute('aria-pressed') !== ${JSON.stringify(was)}`,
    );
    // the press hid the hints
    await p.until(GONE);
  });
});
