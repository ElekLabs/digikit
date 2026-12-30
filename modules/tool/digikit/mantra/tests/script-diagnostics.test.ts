import { describe, expect, it } from 'vitest';
import { editorDiagnostics } from '../workbench/script-editor/editor-diagnostics';

const at = (start: number, end: number) => ({
  start,
  end,
  severity: 'error' as const,
  kind: 'syntax' as const,
  message: 'unexpected',
  line: 1,
  column: 1,
});

describe('the editor range of a diagnostic', () => {
  it.each([
    ['a word', at(2, 5), [2, 5]],
    ['a point', at(2, 2), [2, 3]],
    ['the end of the text', at(10, 10), [9, 10]],
    ['past the end of the text', at(20, 22), [9, 10]],
  ])('covers a character or more at %s', (_, diagnostic, range) => {
    const [found] = editorDiagnostics([diagnostic], 10);
    expect([found!.from, found!.to]).toEqual(range);
  });

  it('is empty in an empty text', () => {
    expect(editorDiagnostics([at(0, 0)], 0)[0]).toMatchObject({ from: 0, to: 0, message: 'Unexpected' });
  });
});
