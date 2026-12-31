import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { packageIdentityOf } from '../src/modules-reply.ts';

const fixture = JSON.parse(
  readFileSync(new URL('../../../tests/fixtures/protocol/modules-reply-identity.json', import.meta.url), 'utf8'),
) as { body: string; identity: unknown };
const body = Uint8Array.from(Buffer.from(fixture.body, 'hex'));

describe('the identity of the system package in a MODULES reply', () => {
  it('reads the bytes the runtime writes', () => expect(packageIdentityOf(body)).toEqual(fixture.identity));

  it('reads the hash of the running file after them, in the form LIST gives', () => {
    const withFile = Uint8Array.from([...body, 0x0a, 0xbb, 0xcc, 0xdd]);
    expect(packageIdentityOf(withFile)).toEqual({
      ...(fixture.identity as object),
      fileHash: '0abbccdd'.padEnd(64, '0'),
    });
  });

  it('an older package, whose reply ends after the header, has none', () =>
    expect(packageIdentityOf(body.subarray(0, 18))).toBeNull());
});
