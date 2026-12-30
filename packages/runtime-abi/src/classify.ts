// How the runtime's interface changed between two snapshots (runtime-interface.ts):
//   none      no declared change;
//   additive  declarations or list items only added; nothing an existing module or service uses changed;
//   breaking  a declaration removed or changed, a list changed anywhere but its end, a positional list (the optional imports) inserted into, reordered or shortened before its end, or the runtime moved by a MINOR or MAJOR.
import type { Entry, RuntimeInterface } from './runtime-interface.ts';

export type AbiClass = 'none' | 'additive' | 'breaking';

export interface Reason {
  id: string;
  class: Exclude<AbiClass, 'none'>;
  what: string;
}

export interface Classification {
  class: AbiClass;
  reasons: Reason[];
}

const version = (v: string): [number, number, number] => {
  const [major = 0, minor = 0, patch = 0] = v.split('.').map(Number);
  return [major, minor, patch];
};

// 0.x: "a MINOR may break" (sdk/decl), and the formats a snapshot does not hold (the .dkm and service file, the store, SysEx) move with it.
function versionReason(base: string, head: string): Reason | undefined {
  const [bMajor, bMinor, bPatch] = version(base);
  const [hMajor, hMinor, hPatch] = version(head);
  if (hMajor !== bMajor || hMinor !== bMinor) {
    return {
      id: 'version',
      class: 'breaking',
      what: `runtime ${base} to ${head}: a MAJOR or MINOR change may break formats outside the snapshot`,
    };
  }
  if (hPatch < bPatch)
    return { id: 'version', class: 'breaking', what: `runtime ${base} to ${head}: the PATCH went back` };
  return undefined;
}

function entryReason(id: string, base: Entry, head: Entry): Reason | undefined {
  if (base.kind === 'item' && head.kind === 'item') {
    return base.value === head.value
      ? undefined
      : { id, class: 'breaking', what: `changed: ${base.value} to ${head.value}` };
  }
  if (base.kind === 'list' && head.kind === 'list') {
    const kept = head.values.slice(0, base.values.length);
    if (kept.length === base.values.length && kept.every((v, i) => v === base.values[i])) {
      return head.values.length === base.values.length
        ? undefined
        : { id, class: 'additive', what: `grew at the end: ${head.values.slice(base.values.length).join(', ')}` };
    }
    return { id, class: 'breaking', what: 'a list item was removed, changed or reordered' };
  }
  return { id, class: 'breaking', what: 'the kind of declaration changed' };
}

// A struct embedded by value in another changes that one's layout: the chain of embedding structs, from the changed one up.
function embeddingReasons(base: RuntimeInterface, head: RuntimeInterface, changed: Set<string>): Reason[] {
  const embeds = (id: string): string[] => [...new Set([...(base.embeds[id] ?? []), ...(head.embeds[id] ?? [])])];
  const ids = [...new Set([...Object.keys(base.embeds), ...Object.keys(head.embeds)])].toSorted();
  const via = new Map<string, string>();
  for (let grew = true; grew;) {
    grew = false;
    for (const id of ids) {
      if (changed.has(id)) continue;
      const inner = embeds(id).find((e) => changed.has(e));
      if (inner === undefined) continue;
      changed.add(id);
      via.set(id, inner);
      grew = true;
    }
  }
  return [...via].map(([id, inner]) => {
    const chain = [id];
    for (let at: string | undefined = inner; at !== undefined; at = via.get(at)) chain.push(at);
    return { id, class: 'breaking', what: `embeds a changed struct: ${chain.join(' > ')}` };
  });
}

// A positional list: appended at the end is additive (the entry's own "added" reason says so); an entry before the end that is
// removed, inserted before an existing one or reordered moves the entries after it, each now at another slot. Names the first
// base entry that moved. A removal of the last entries moves none and is already a "removed" reason.
function orderReasons(base: RuntimeInterface, head: RuntimeInterface): Reason[] {
  const out: Reason[] = [];
  for (const [name, was] of Object.entries(base.orders)) {
    const now = head.orders[name] ?? [];
    const at = was.findIndex((id, i) => now[i] !== id);
    if (at < 0) continue;
    const moved = was.slice(at).find((id) => now.includes(id));
    if (moved === undefined) continue;
    out.push({
      id: `order:${name}`,
      class: 'breaking',
      what: `${moved} moved from position ${was.indexOf(moved)} to ${now.indexOf(moved)}: the list is positional`,
    });
  }
  return out;
}

/** Compare two interface snapshots. Reasons are sorted by id. */
export function classify(base: RuntimeInterface, head: RuntimeInterface): Classification {
  const reasons: Reason[] = [];
  const ids = [...new Set([...Object.keys(base.entries), ...Object.keys(head.entries)])].toSorted();
  for (const id of ids) {
    const b = base.entries[id];
    const h = head.entries[id];
    if (b === undefined && h !== undefined) reasons.push({ id, class: 'additive', what: 'added' });
    else if (b !== undefined && h === undefined) reasons.push({ id, class: 'breaking', what: 'removed' });
    else if (b !== undefined && h !== undefined) {
      const r = entryReason(id, b, h);
      if (r) reasons.push(r);
    }
  }
  const changedStructs = new Set(
    reasons.filter((r) => r.id.startsWith('struct:') && r.class === 'breaking').map((r) => r.id),
  );
  reasons.push(...embeddingReasons(base, head, changedStructs), ...orderReasons(base, head));
  const v = versionReason(base.version, head.version);
  if (v) reasons.push(v);
  reasons.sort((x, y) => (x.id < y.id ? -1 : x.id > y.id ? 1 : 0));
  const cls: AbiClass = reasons.some((r) => r.class === 'breaking')
    ? 'breaking'
    : reasons.length > 0
      ? 'additive'
      : 'none';
  return { class: cls, reasons };
}
