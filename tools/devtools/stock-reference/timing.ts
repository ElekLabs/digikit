// The time of a take: which notes are played when, and which emulator instruction each panel event falls on.
import type { Course } from './course.ts';

/** 132 000 emulator instructions a millisecond of emulated time. */
export const PER_MS = 132_000;
/** One DSP block of 32 samples, 2/3 ms. */
export const BLOCK = 88_000;

const STRIKE_MS = 250;
/** The time between the release of a struck note and the next one. */
const GAP_MS = 50;
/** The first event of a take: nothing can fall on instruction 0. */
const START_MS = 1;

export interface Event {
  at_instr: number;
  button?: number;
  down?: boolean;
  turn?: number;
  detents?: number;
}

export interface Take {
  course: Course;
  /** The note is struck every 0.25 s, not held. */
  struck: boolean;
  trig: number;
  /** The encoder that is turned on the course; none when the value moves another way or rests. */
  encoder?: number;
}

const lengthMs = (course: Course) => (course.blocks * 2) / 3;
const instr = (ms: number) => Math.round(ms * PER_MS);

/** The times at which a note starts, in milliseconds. */
export function noteStarts(course: Course, struck: boolean): number[] {
  const strikes = struck ? Math.ceil(lengthMs(course) / STRIKE_MS) : 1;
  return Array.from({ length: strikes }, (_, i) => START_MS + i * STRIKE_MS);
}

/** The blocks in which a note starts. */
export const triggerBlocks = (course: Course, struck: boolean): number[] =>
  noteStarts(course, struck).map((ms) => Math.floor((ms * PER_MS) / BLOCK));

/** The key presses and encoder turns of a take, in the order of their time. */
export function events({ course, struck, trig, encoder }: Take): Event[] {
  const out: Event[] = noteStarts(course, struck).flatMap((at) => [
    { at_instr: instr(at), button: trig, down: true },
    // a held note is let go after the course
    {
      at_instr: instr(struck ? at + STRIKE_MS - GAP_MS : lengthMs(course) + 20),
      button: trig,
      down: false,
    },
  ]);
  if (encoder !== undefined)
    for (const turn of course.turns)
      out.push({ at_instr: instr(START_MS + turn.ms), turn: encoder, detents: turn.detents });
  return out.toSorted((a, b) => a.at_instr - b.at_instr);
}

/** A byte the firmware ignores (active sensing), for the time between two control changes. */
const IDLE_BYTE = 0xfe;

/** The MIDI bytes of the course for control change `cc`: three in each millisecond, idle where the value stays. */
export const midiBytes = (course: Course, cc: number): number[] =>
  course.midi.flatMap((v) => (v === null ? [IDLE_BYTE, IDLE_BYTE, IDLE_BYTE] : [0xb0, cc, v]));
