// alexdorfler/freefx: the parameter words and the type numbers, shared by src/module.c and src/dsp/freefx.s.
// Only `//` comments on their own line and decimal `#define`s (the SHARC+ assembler keeps a trailing comment in the macro text).

// Parameter word p0: TYPE, 0 .. 63.5, two knob steps a type; 47 and above is the last.
#define FREEFX_TYPE_WORD 0
// Parameter words p1 and p2: EDIT1 and EDIT2, 0 .. 1.
#define FREEFX_EDIT1_WORD 1
#define FREEFX_EDIT2_WORD 2
#define FREEFX_KNOBS 3
// The types. Saved kits hold these numbers: never renumber them.
#define FREEFX_T_REVERB 0
#define FREEFX_T_BPM 1
#define FREEFX_T_SHORT 2
#define FREEFX_T_MODDLY 3
#define FREEFX_T_GRAIN 4
#define FREEFX_T_CHORUS 5
#define FREEFX_T_PHASER 6
#define FREEFX_T_RING 7
#define FREEFX_T_TALK 8
#define FREEFX_T_PITCH 9
#define FREEFX_T_COMP 10
#define FREEFX_T_DIST 11
#define FREEFX_T_DECI 12
#define FREEFX_T_EQ 13
#define FREEFX_T_LPF 14
#define FREEFX_T_HPF 15
#define FREEFX_T_TAPE 16
#define FREEFX_T_HPDLY 17
#define FREEFX_T_HALL 18
#define FREEFX_T_ROOM 19
#define FREEFX_T_WET 20
#define FREEFX_T_LOOP 21
#define FREEFX_T_PITCHLOOP 22
#define FREEFX_T_STEP 23
#define FREEFX_T_SLICER 24
#define FREEFX_T_JAG 25
#define FREEFX_T_VINYL 26
#define FREEFX_T_BANDPLUS 27
#define FREEFX_T_WAH 28
#define FREEFX_T_TUBEEQ 29
#define FREEFX_T_LIMIT 30
#define FREEFX_T_XYFLG 31
#define FREEFX_T_XYPHA 32
#define FREEFX_T_PAN 33
#define FREEFX_T_MODELS 34
// 34 .. 47: the filter models, LPF MS MG P5 OB ACID, HPF MS P5 OB ACID, BPF, BPF MS P5 OB ACID.
// The halfword of the DSP's frame copy that holds the song's tempo times 120 (docs/findings/195-song-tempo-on-the-dsp.md).
#define FREEFX_TEMPO_HW 108
