// @vitest-environment happy-dom
// The module-ui components (packages/module-ui/ui) and the key caps: what a user sees and clicks, not how it is drawn.
import { render } from 'solid-js/web';
import { ErrorLine, PathText } from '@digi/module-ui/ui';
import { expect, test, vi } from 'vitest';
import { keyCaps } from '@digi/workbench-core/ui/components/KeyCap.tsx';

function mount(view: () => unknown) {
  const host = document.createElement('div');
  document.body.append(host);
  const dispose = render(view, host);
  return { host, dispose };
}

const shown = (path: string) => {
  const { host, dispose } = mount(() => <PathText path={path} copy={() => {}} />);
  const parts = {
    head: host.querySelector('.dku-path-head')?.textContent ?? '',
    tail: host.querySelector('.dku-path-tail')?.textContent,
  };
  dispose();
  return parts;
};

test('a long path keeps its last two segments and gives its start to the ellipsis; a short path is not split', () => {
  expect(shown('/Users/me/src/digi/out/firmware/fw-1.17/dsp/review.html')).toEqual({
    head: '/Users/me/src/digi/out/firmware/fw-1.17',
    tail: '/dsp/review.html',
  });
  expect(shown('C:\\Users\\me\\Documents\\modules\\imported')).toEqual({
    head: 'C:\\Users\\me\\Documents',
    tail: '\\modules\\imported',
  });
  expect(shown('/data/modules')).toEqual({ head: '', tail: '/data/modules' });
});

test('PathText shows the full path on hover, and Copy and Show in the file manager call what the parent gave', async () => {
  const path = '/Users/me/src/digi/out/firmware/fw-1.17/dsp/review.html';
  const copy = vi.fn();
  const reveal = vi.fn();
  const { host, dispose } = mount(() => <PathText path={path} copy={copy} reveal={reveal} fileManager="Explorer" />);
  expect(host.querySelector('.dku-path-name')?.getAttribute('title')).toBe(path);
  const buttons = [...host.querySelectorAll('button')];
  expect(buttons.map((b) => b.textContent)).toEqual(['Copy', 'Show in Explorer']);
  buttons[0].click();
  buttons[1].click();
  expect(copy).toHaveBeenCalledWith(path);
  expect(reveal).toHaveBeenCalledWith(path);
  await Promise.resolve();
  expect(host.querySelector('button')?.textContent).toBe('Copied');
  dispose();
});

test('PathText offers no Show button when the host cannot reveal a path', () => {
  const { host, dispose } = mount(() => <PathText path="/a/b" copy={() => {}} />);
  expect([...host.querySelectorAll('button')].map((b) => b.textContent)).toEqual(['Copy']);
  dispose();
});

test('ErrorLine shows one sentence and keeps the raw text behind its disclosure', () => {
  const raw = '/x/review.addrmap.json: No such file or directory (os error 2)';
  const { host, dispose } = mount(() => <ErrorLine message="File not found." detail={raw} />);
  const details = host.querySelector('details')!;
  expect(host.querySelector('summary')?.textContent).toContain('File not found.');
  expect(details.open).toBe(false);
  expect(host.querySelector('pre')?.textContent).toBe(raw);
  details.open = true;
  expect(details.open).toBe(true);
  dispose();
});

test('a shortcut breaks into one cap per key', () => {
  expect(keyCaps('⇧⌘S')).toEqual(['⇧', '⌘', 'S']);
  expect(keyCaps('Ctrl+Shift+S')).toEqual(['Ctrl', 'Shift', 'S']);
  expect(keyCaps('F5')).toEqual(['F5']);
  expect(keyCaps('⌥⌘0')).toEqual(['⌥', '⌘', '0']);
});
