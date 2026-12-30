/* test/machine-minimal, the peer voice of a device without a SHARC DSP: one block of zeros, then the voice ends. The SHARC voice is src/dsp/minimal.s. */
#include <dk/machines/gen/machine.h>
#include <stddef.h>

#ifdef __m68k__
/* The packer takes one text section and one data section. */
#define MM_TEXT __attribute__((section(".text.voice")))
#define MM_DATA __attribute__((section(".rodata.voice")))
#else
#define MM_TEXT
#define MM_DATA
#endif

MM_DATA const dk_machine_desc mm_desc = {
    .magic = DK_MAGIC,
    .contract = DK_MACHINE_V1,
    .voices = 8,
    .state_bytes = 4,
    .state_clear_bytes = 4,
    .stack_bytes = 64,
};

MM_TEXT int32_t mm_note_on(void *state, const dk_voice_in *in, const int32_t *params)
{
    (void)state;
    (void)in;
    (void)params;
    return 0;
}

MM_TEXT int32_t mm_render(void *state, const dk_voice_in *in, const int32_t *params)
{
    uint32_t *out = (uint32_t *)in->out;
    (void)state;
    (void)params;
    for (uint32_t i = 0; i < DK_BLOCK; ++i)
        out[i] = 0;
    return DK_DONE;
}
