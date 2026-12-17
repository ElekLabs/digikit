import { describe, expect, it } from 'vitest';
import { errorText } from '../src/index.ts';

describe('errorText', () => {
  it('gives the message of an Error', () => expect(errorText(new TypeError('bad'))).toBe('bad'));
  it('gives a string itself', () => expect(errorText('plain')).toBe('plain'));
  it('gives the string message of an object', () => expect(errorText({ message: 'boom', code: 1 })).toBe('boom'));
  it('gives compact JSON of another object', () => expect(errorText({ a: 1, b: [2] })).toBe('{"a":1,"b":[2]}'));
  it('gives the constructor name of a cyclic object', () => {
    const o: Record<string, unknown> = {};
    o.self = o;
    expect(errorText(o)).toBe('Object');
  });
  it('gives the class name when JSON fails on an instance', () => {
    class Loop {
      self = this;
    }
    expect(errorText(new Loop())).toBe('Loop');
  });
  it('caps long JSON with an ellipsis', () => {
    const text = errorText({ s: 'x'.repeat(500) });
    expect(text).toHaveLength(201);
    expect(text.endsWith('…')).toBe(true);
  });
  it('names null and undefined', () => {
    expect(errorText(null)).toBe('null');
    expect(errorText(undefined)).toBe('undefined');
  });
  it('converts primitives', () => {
    expect(errorText(42)).toBe('42');
    expect(errorText(true)).toBe('true');
  });
  it('names a function or a symbol', () => {
    expect(errorText(() => 1)).toBe('function');
    expect(errorText(Symbol('s'))).toBe('Symbol(s)');
  });
  it('never gives [object Object]', () => {
    expect(errorText(Object.create(null))).not.toBe('[object Object]');
    expect(errorText({ toString: () => 'x' })).not.toContain('[object');
  });
  it('never throws, even for a value whose message getter throws', () => {
    const hostile = Object.defineProperty({}, 'message', {
      get() {
        throw new Error('no');
      },
    });
    expect(errorText(hostile)).toBe('an unreadable error value');
  });
  it('never throws for a revoked proxy', () => {
    const { proxy, revoke } = Proxy.revocable({}, {});
    revoke();
    expect(errorText(proxy)).toBe('an unreadable error value');
  });
});
