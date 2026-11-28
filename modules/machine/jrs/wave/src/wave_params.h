#ifndef WAVE_PARAMS_H
#define WAVE_PARAMS_H
// WAVE parameter words and the table format, shared by the C sources and src/dsp/wave.s (decimal defines and comment lines only).
// The DSP reads the words in this order (R12 points at them). Word w is stored on the w-th DT2 knob B C E F G H, so POS A, POS B, BLND,
// WARP and DET sit on their own knobs and TBL (shown on D) on H. A is the stock TUNE, folded into the voice's pitch.
#define WAVE_P_POSA 0
#define WAVE_P_POSB 1
#define WAVE_P_BLND 2
#define WAVE_P_WARP 3
#define WAVE_P_DET 4
#define WAVE_P_TBL 5
#define WAVE_P_COUNT 6
// WARP and DET: unit 64 is 0, shown -64 .. +63.
#define WAVE_BIPOLAR_ZERO 64
// TBL picks a table pair 0 .. 7: table A is pool entry 2 * pair, table B is pool entry 2 * pair + 1.
#define WAVE_PAIRS 8
// A table: frames of WAVE_FRAME samples, WAVE_MAX_FRAMES at most. A table with mips holds WAVE_LEVELS band-limited copies of every
// frame: level k keeps the harmonics 1 .. 1024 >> k in frames of 2048 samples (k below 5) or 32768 >> k samples
// (16 samples for each harmonic pair, so the linear interpolation's images stay about 70 dB down). All frames of level 0
// come first (a standard 2048-sample wavetable), then all frames of level 1, and so on: WAVE_MIP_FRAME samples for each frame.
#define WAVE_FRAME 2048
#define WAVE_MAX_FRAMES 64
#define WAVE_LEVELS 11
#define WAVE_MIP_FRAME 12256
#endif
