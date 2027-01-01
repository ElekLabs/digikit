import { FX_TRACK, FX_TRACK_NAME, SOUND_TRACK_NAME } from './gen/tracks.ts';

/** The name of a track as the Workbench shows it: "Track 3" or "FX". The first track is 0. */
export const trackName = (track: number): string =>
  track === FX_TRACK ? FX_TRACK_NAME : SOUND_TRACK_NAME.replace('{n}', String(track + 1));
