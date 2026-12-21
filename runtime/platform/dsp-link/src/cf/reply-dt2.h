/* OS 1.17 DSPI reply layout, shared with the DSP writer. */
#ifndef DL_REPLY_DT2_H
#define DL_REPLY_DT2_H
#include <stdint.h>
#include "../../../../../sdk/dsp/contract/dk_dt2_reply.inc"

extern volatile uint32_t dl_reply_extension[(DK_REPLY_RECORDER - DK_REPLY_STOCK) / 4];
extern volatile uint32_t dl_reply_generation;
#endif
