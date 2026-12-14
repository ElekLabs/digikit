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

  describe('optional imports are positional', () => {
    const opt = (name: string): string =>
      `[[import]]\nname = "${name}"\nsig = "i32 (dk_ui *ui)"\nrequires = "core/ui"\nabsent = "-1"\n`;
    const [a, b, c] = ['dk_opt_a', 'dk_opt_b', 'dk_opt_c'].map(opt) as [string, string, string];
    const order = (before: string, after: string) => run([sdk('0.17.0', before), A], [sdk('0.17.0', after), A]);

    it('is additive when one is appended at the end', () => {
      expect(order(a + b, a + b + c)).toEqual({
        class: 'additive',
        reasons: [{ id: 'import:dk_opt_c', class: 'additive', what: 'added' }],
      });
    });

    it('is breaking when one is inserted before existing ones, naming the first that shifted', () => {
      const r = order(a + c, a + b + c);
      expect(r.class).toBe('breaking');
      expect(r.reasons).toContainEqual({
        id: 'order:optional imports',
        class: 'breaking',
        what: 'import:dk_opt_c moved from position 1 to 2: the list is positional',
      });
    });

    it('is breaking when they are reordered', () => {
      const r = order(a + b + c, a + c + b);
      expect(r.class).toBe('breaking');
      expect(r.reasons).toMatchObject([{ id: 'order:optional imports', what: expect.stringContaining('dk_opt_b') }]);
    });

    it('is breaking when one is removed, naming the first that shifted', () => {
      const r = order(a + b + c, a + c);
      expect(r.reasons.map((x) => x.id)).toEqual(['import:dk_opt_b', 'order:optional imports']);
      expect(r.class).toBe('breaking');
    });

    it('does not count the imports without requires as positional', () => {
      expect(order(confirm + message, message + confirm).class).toBe('none');
    });

    it('is additive when an import without requires is inserted mid-list: modules bind it by name', () => {
      const extra = `[[import]]\nname = "dk_ui_extra"\nsig = "i32 (dk_ui *ui)"\n`;
      expect(order(a + confirm + b, a + confirm + extra + b)).toEqual({
        class: 'additive',
        reasons: [{ id: 'import:dk_ui_extra', class: 'additive', what: 'added' }],
      });
    });
  });

  it('is breaking when a struct grows, moves or changes a field', () => {
    const grown = run(
      [sdk('0.17.0', confirm), A],
      [sdk('0.17.0', confirm), abi(['u32 magic', 'u32 runtime', 'u32 extra'])],
    );
    expect(grown.reasons).toMatchObject([{ id: 'struct:DkrtStatus', class: 'breaking' }]);
    const moved = run([sdk('0.17.0', confirm), A], [sdk('0.17.0', confirm), abi(['u32 runtime', 'u32 magic'])]);
    expect(moved.class).toBe('breaking');
    const widened = run([sdk('0.17.0', confirm), A], [sdk('0.17.0', confirm), abi(['u32 magic', 'u16 runtime'])]);
    expect(widened.class).toBe('breaking');
  });

  it('is breaking for every struct that embeds a grown struct, with the chain, but not for one that holds a pointer', () => {
    const nested = (inner: string[]): string =>
      `${abi(inner)}\n[[struct]]\nname = "Mid"\nfields = ["DkrtStatus st", "u32 n"]\n\n[[struct]]\nname = "Top"\nfields = ["Mid m[2]"]\n\n[[struct]]\nname = "Ref"\nfields = ["const DkrtStatus *p"]\n`;
    const r = run(
      [sdk('0.17.0', confirm), nested(['u32 magic'])],
      [sdk('0.17.0', confirm), nested(['u32 magic', 'u32 more'])],
    );
    expect(r.class).toBe('breaking');
    expect(r.reasons.map((x) => x.id)).toEqual(['struct:DkrtStatus', 'struct:Mid', 'struct:Top']);
    expect(r.reasons.find((x) => x.id === 'struct:Top')?.what).toContain('struct:Top > struct:Mid > struct:DkrtStatus');
  });

  it('is breaking when a key other than prose changes, known or not', () => {
    const entry = (extra: string): string => `${A}\n[[host_dir]]\nname = "DSP"\nowner = "package"\n${extra}\n`;
    const key = (k: string) => run([sdk('0.17.0', confirm), entry('')], [sdk('0.17.0', confirm), entry(k)]);
    expect(key('size = 8').class).toBe('breaking');
    expect(key('tombstone = true').class).toBe('breaking');
    expect(key('doc = "words"').class).toBe('none');
    expect(key('params = { a = "words" }').class).toBe('none');
    expect(key('example = "x();"').class).toBe('none');
    const at = (v: string) => abi(['u32 magic']).replace('at = "api"', `at = "${v}"`);
    expect(run([sdk('0.17.0', confirm), at('api')], [sdk('0.17.0', confirm), at('report')]).class).toBe('breaking');
  });

  it('is breaking when the runtime moves by a MINOR with no declared change', () => {
    const r = run([sdk('0.17.1', confirm), A], [sdk('0.18.0', confirm), A]);
    expect(r.class).toBe('breaking');
    expect(r.reasons[0]?.id).toBe('version');
  });
});
