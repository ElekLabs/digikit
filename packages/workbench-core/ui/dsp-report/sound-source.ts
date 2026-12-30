// What a player plays. The result carries each sound as a data address, which the exported page plays as it is; a host
// whose content policy refuses data media gives its own source.

export interface PlayableSound {
  url: string;
  /** Frees the source; the player is gone. */
  release(): void;
}

export type SoundSource = (embedded: string) => PlayableSound;

export const embeddedSound: SoundSource = (embedded) => ({ url: embedded, release: () => {} });
