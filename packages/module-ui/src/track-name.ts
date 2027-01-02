import { FX_TRACK_NAME, SOUND_TRACK_NAME } from './gen/tracks.ts';

/**
 * The name of a track as the Workbench shows it: "Track 3" or "FX". The first track is 0.
 * `fxTrack` is the number of the FX track as the device says it. Leave it out for a track that has a sound.
 */
export const trackName = (track: number, fxTrack?: number): string =>
  track === fxTrack ? FX_TRACK_NAME : SOUND_TRACK_NAME.replace('{n}', String(track + 1));
