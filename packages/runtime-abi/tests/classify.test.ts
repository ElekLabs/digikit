import { describe, expect, it } from 'vitest';
import { classify, readRuntimeInterface } from '../src/index.ts';

const sdk = (version: string, imports: string): string => `[runtime]\nversion = "${version}"\n${imports}`;
const confirm = `[[import]]\nname = "dk_ui_confirm"\nsig = "i32 (dk_ui *ui)"\ndoc = "Ask."\n`;
const message = `[[import]]\nname = "dk_ui_message"\nsig = "i32 (dk_ui *ui, const char *a)"\n`;
const abi = (fields: string[], fn = 'i32 dkrt_load(const u8 *path)'): string =>
  `[[struct]]\nname = "DkrtStatus"\nfields = [${fields.map((f) => `"${f}"`).join(', ')}]\n\n[[fn]]\nname = "dkrt_load"\nsig = "${fn}"\nat = "api"\n`;
const A = abi(['u32 magic // DKRT', 'u32 runtime']);

const run = (before: [string, string], after: [string, string]) =>
  classify(readRuntimeInterface(...before), readRuntimeInterface(...after));

describe('runtime interface classes', () => {
  it('is none when only prose changed', () => {
    const r = run([sdk('0.17.0', confirm), A], [sdk('0.17.0', confirm.replace('Ask.', 'Ask the user.')), A]);
    expect(r.class).toBe('none');
  });

  it('is additive when an import is added, with the version bumped by a patch', () => {
    const r = run([sdk('0.17.0', confirm), A], [sdk('0.17.1', confirm + message), A]);
    expect(r).toEqual({
      class: 'additive',
      reasons: [{ id: 'import:dk_ui_message', class: 'additive', what: 'added' }],
    });
  });

  it('is none when only the patch version moved', () => {
    expect(run([sdk('0.17.0', confirm), A], [sdk('0.17.1', confirm), A]).class).toBe('none');
  });

  it('is breaking when an import is removed', () => {
    const r = run([sdk('0.17.0', confirm + message), A], [sdk('0.17.0', confirm), A]);
    expect(r.class).toBe('breaking');
    expect(r.reasons).toEqual([{ id: 'import:dk_ui_message', class: 'breaking', what: 'removed' }]);
  });

  it('is breaking when a signature changes', () => {
    const r = run([sdk('0.17.0', confirm), A], [sdk('0.17.0', confirm.replace('dk_ui *ui', 'dk_ui *ui, u32 n')), A]);
    expect(r.class).toBe('breaking');
    expect(r.reasons[0]?.id).toBe('import:dk_ui_confirm');
    const fn = run(
      [sdk('0.17.0', confirm), A],
      [sdk('0.17.0', confirm), abi(['u32 magic', 'u32 runtime'], 'i32 dkrt_load(const u8 *path, u32 n)')],
    );
    expect(fn.reasons).toMatchObject([{ id: 'fn:dkrt_load', class: 'breaking' }]);
  });

  it('is additive when a struct grows at its end and breaking when a field moves or changes', () => {
    const grown = run(
      [sdk('0.17.0', confirm), A],
      [sdk('0.17.0', confirm), abi(['u32 magic', 'u32 runtime', 'u32 extra'])],
    );
    expect(grown.reasons).toMatchObject([{ id: 'struct:DkrtStatus', class: 'additive' }]);
    const moved = run([sdk('0.17.0', confirm), A], [sdk('0.17.0', confirm), abi(['u32 runtime', 'u32 magic'])]);
    expect(moved.class).toBe('breaking');
    const widened = run([sdk('0.17.0', confirm), A], [sdk('0.17.0', confirm), abi(['u32 magic', 'u16 runtime'])]);
    expect(widened.class).toBe('breaking');
  });

  it('is breaking when the runtime moves by a MINOR with no declared change', () => {
    const r = run([sdk('0.17.1', confirm), A], [sdk('0.18.0', confirm), A]);
    expect(r.class).toBe('breaking');
    expect(r.reasons[0]?.id).toBe('version');
  });
});
