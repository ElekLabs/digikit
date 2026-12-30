/* test/demo-machine, the peer voice: the machine contract in C for the ColdFire of a device without a SHARC DSP (the peer voice host, runtime/platform/peer-audio).
   It does nothing: `render` writes a block of silence and ends the voice. The SHARC voice (src/dsp/machine.s) is the other devices' voice of the same machine. The symbols are demo_desc,
   demo_note_on and demo_render (the machine id `demo`). Position-independent, one text and one data section, as test/sine's peer voice. */
#include <dk/machines/gen/machine.h>

#ifdef __m68k__
#define DM_TEXT __attribute__((section(".text.voice")))
#define DM_DATA __attribute__((section(".rodata.voice")))
#else
#define DM_TEXT
#define DM_DATA
#endif

DM_DATA const dk_machine_desc demo_desc = {
    .magic = DK_MAGIC,
    .contract = DK_MACHINE_V1,
    .n_params = 6, /* the six words of the machine, as the SHARC voice declares them */
    .voices = 8,
    .state_bytes = 8,
    .state_clear_bytes = 8,
    .max_call_depth = 0,
    .stack_bytes = 64,
};

DM_TEXT int32_t demo_note_on(void *state, const dk_voice_in *in, const int32_t *params)
{
    (void)state;
    (void)in;
    (void)params;
    return 0;
}

DM_TEXT int32_t demo_render(void *state, const dk_voice_in *in, const int32_t *params)
{
    (void)state;
    (void)params;
    for (int32_t i = 0; i < DK_BLOCK; i++)
        in->out[i] = 0.0f; /* the contract: one block is written, here silence */
    return DK_DONE;
}
