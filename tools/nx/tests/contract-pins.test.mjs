// The pin's extraction is parsing: when it silently finds nothing or too much, the pin goes blind. These cases keep it honest.
import { expect, it } from 'vitest';
import { rpcMethodsOf, squash, stripComments } from '../contract-pins.mjs';

const body = stripComments(`
  match method {
    "a.one" | "a.two" => x(),   // multi-pattern arm
    "b.guarded" if ok => y(),
    // "c.commented" => z(),
    /* "d.block" => z(), */
    _ => other("not.a.method"),
  }`);

it('rpc arms: a multi-pattern arm gives every name, a guard is allowed, commented-out arms and call arguments are not methods', () => {
  expect(rpcMethodsOf(body)).toEqual(['a.one', 'a.two', 'b.guarded']);
});

it('normalisation: comments, whitespace and trailing commas do not change the text, string contents do', () => {
  const a = squash(stripComments('struct S { /// doc\n  a:  u32, // note\n  b: Vec<u8>,\n}'));
  const b = squash(stripComments('struct S{a:u32,b:Vec<u8>}'));
  expect(a).toBe(b);
  expect(squash('f("a  b")')).not.toBe(squash('f("a b")'));
  expect(squash('pub  struct  S')).toBe('pub struct S');
});
