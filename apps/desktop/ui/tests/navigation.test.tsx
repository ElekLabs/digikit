// @vitest-environment happy-dom

import { expect, test, vi } from 'vitest';
import { render } from 'solid-js/web';
import { createSignal } from 'solid-js';
import Navigation from '../src/shell/Navigation';

// The title bar toggle and the sidebar's own arrow drive one state in the shell; the shell here is a signal.
function mount() {
  const root = document.createElement('div');
  document.body.append(root);
  const onNavigate = vi.fn();
  const [open, setOpen] = createSignal(true);
  render(
    () => (
      <>
        <button class="title-toggle" aria-label="Toggle navigation" onClick={() => setOpen(!open())} />
        <Navigation
          open={open()}
          page="run"
          modules={[]}
          moduleId=""
          explore
          onToggle={() => setOpen(!open())}
          onNavigate={onNavigate}
          onOpenModule={() => {}}
          onAbout={() => {}}
        />
      </>
    ),
    root,
  );
  const nav = root.querySelector('nav')!;
  return { root, nav, onNavigate };
}

test('the arrow and the title bar toggle flip one state; folded shows labelled icon buttons', () => {
  const { root, nav, onNavigate } = mount();
  const fold = root.querySelector<HTMLButtonElement>('.side-fold')!;
  expect(nav.classList.contains('closed')).toBe(false);
  fold.click();
  expect(nav.classList.contains('closed')).toBe(true);
  expect(fold.getAttribute('aria-expanded')).toBe('false');
  root.querySelector<HTMLButtonElement>('.title-toggle')!.click();
  expect(nav.classList.contains('closed')).toBe(false);
  root.querySelector<HTMLButtonElement>('.title-toggle')!.click();
  expect(nav.classList.contains('closed')).toBe(true);
  const names = [...nav.querySelectorAll('.side')].map((b) => b.getAttribute('aria-label'));
  expect(names).toEqual(['Device', 'DSP', 'Explore', 'Transfer', 'Files', 'Firmware', 'Settings', 'About']);
  const files = nav.querySelector<HTMLButtonElement>('.side[aria-label="Files"]')!;
  expect(files.title).toBe('Files');
  files.click();
  expect(onNavigate).toHaveBeenCalledWith('files');
  expect(nav.querySelector('.side[aria-label="Device"]')!.getAttribute('aria-current')).toBe('page');
});
