// The SDK sources linked into one object. It depends only on the inputs bundle, which a compile worker keeps for its life, so one worker makes it once.

export class SdkObject {
  #bytes: Uint8Array | undefined;

  /** The kept object, or the one `make` gives, which is then kept. A `make` that fails keeps nothing. */
  async get(make: () => Promise<Uint8Array>): Promise<Uint8Array> {
    this.#bytes ??= await make();
    return this.#bytes;
  }
}
