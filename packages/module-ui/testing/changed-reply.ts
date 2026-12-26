// A device whose values moved, for a test that asks whether a page shows it: an encoded reply with other values in it.
import { fromBinary, toBinary, type DescMessage } from '@bufbuild/protobuf';

/** Fields the live reads and the paging act on: a change of one says how to read, not what to show. */
const PROTOCOL = new Set(['loading', 'changed', 'next', 'total']);

type Fields = Record<string, unknown>;

/** Another value of the same type. */
function other(value: unknown): unknown {
  if (typeof value === 'string') return `${value}~`;
  if (typeof value === 'boolean') return !value;
  if (typeof value === 'number') return value + 1;
  if (typeof value === 'bigint') return value + 1n;
  if (value instanceof Uint8Array) return value.map((byte) => byte ^ 0xff);
  return value;
}

/** Changes every field of `message`, or only its revisions (`onlyRevisions`): what a device does when something else changed. */
function change(desc: DescMessage, message: Fields, onlyRevisions: boolean) {
  for (const field of desc.fields) {
    const value = message[field.localName];
    if (field.fieldKind === 'message') {
      if (value) change(field.message, value as Fields, onlyRevisions);
    } else if (field.fieldKind === 'list') {
      if (field.listKind === 'message')
        for (const item of value as Fields[]) change(field.message, item, onlyRevisions);
      else if (field.listKind === 'scalar' && !onlyRevisions)
        message[field.localName] = (value as unknown[]).map(other);
    } else if (field.fieldKind === 'scalar') {
      if (field.name === 'revision' || (!onlyRevisions && !PROTOCOL.has(field.name)))
        message[field.localName] = other(value);
    }
  }
}

/** `reply` of the message `desc` with every field another value, or with only its revisions moved. */
export function changedReply(desc: DescMessage, reply: Uint8Array, onlyRevisions: boolean): Uint8Array {
  const message = fromBinary(desc, reply);
  change(desc, message as unknown as Fields, onlyRevisions);
  return toBinary(desc, message);
}
