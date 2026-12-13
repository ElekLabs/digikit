// Level integration: a notice posted while a modal dialog (showModal, the top layer) is open is painted above it. Top-layer stacking and layout exist only in a real browser, so this is the lowest level that sees them.
import { afterAll, beforeAll, expect, test } from 'vitest';
import { startPreview, type Preview } from './preview';

let preview: Preview;
beforeAll(async () => {
  preview = await startPreview();
});
afterAll(() => preview?.stop());

test('a notice posted while a modal dialog is open is painted above it', async () => {
  const p = await preview.newPage();
  // boot=failed: a start of the emulator fails and posts an error notice
  await p.openClean('page=emulator&boot=failed');
  await p.until(`document.querySelector('.notice.error')`);
  await p.eval(`document.querySelectorAll('.notice .dismiss').forEach((b) => b.click())`);
  await p.until(`!document.querySelector('.notice')`);
  await p.click('.workspace-trigger');
  await p.until(`document.querySelector('.menu-row')`);
  await p.eval(
    `[...document.querySelectorAll('.menu-row')].find((r) => r.textContent.startsWith('New Workspace')).click()`,
  );
  await p.until(`document.querySelector('dialog.workspace-draft')?.open`);
  // the New Workspace dialog closes with its answer; a modal dialog of the test stands in while the start fails
  await p.eval(
    `window.__modal = document.createElement('dialog'); window.__modal.style.cssText = 'position:fixed;inset:0;width:100vw;height:100vh;max-width:none;max-height:none;margin:0;border:0;background:red'; document.body.append(window.__modal); window.__modal.showModal()`,
  );
  await p.eval(
    `[...document.querySelectorAll('dialog.workspace-draft button')].find((b) => b.textContent === 'Use Without Saving').click()`,
  );
  await p.until(`document.querySelector('.notice.error')`, 'the failure notice');
  // the notice's own (opaque, dark) button, seen in a screenshot, is not painted over by the red modal dialog
  const rect = await p.eval<{ x: number; y: number; width: number; height: number }>(
    `(() => { const r = document.querySelector('.notice.error .tb').getBoundingClientRect(); return { x: r.x + r.width / 2, y: r.y + r.height / 2, width: 1, height: 1 }; })()`,
  );
  const shot = await p.cdp.send('Page.captureScreenshot', { format: 'png', clip: { ...rect, scale: 1 } });
  const red = await p.eval<number>(
    `new Promise((resolve) => {
    const img = new Image();
    img.onload = () => {
      const c = document.createElement('canvas');
      c.width = c.height = 1;
      const g = c.getContext('2d');
      g.drawImage(img, 0, 0);
      resolve(g.getImageData(0, 0, 1, 1).data[0]);
    };
    img.src = 'data:image/png;base64,SHOT';
  })`.replace('SHOT', shot.data),
  );
  expect(red).toBeLessThan(100);
});
