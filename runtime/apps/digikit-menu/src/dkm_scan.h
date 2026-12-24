/* dkm_scan.h: what the DIGIKIT menu asks of the package's scan beside the runtime's ABI (core/runtime package/scan): numbers the ABI's structs have no room for. Package-internal; hand-written. */
#ifndef DKM_SCAN_H
#define DKM_SCAN_H
#include <stdint.h>

/* A number the scan does not know. */
#define DKM_UNKNOWN 0xffffffffu

/* The module files under modules/ that the last dkrt_scan found in the store, including those past what it could give; DKM_UNKNOWN when the scan failed, the count has not ended, or a read error
   or a busy store stopped it. */
uint32_t dkm_scan_total(void);

/* When the list of the last dkrt_scan came back full, the files are counted a few card reads at a time: takes that count on, 1 while there is more. */
uint32_t dkm_scan_count_step(void);

/* DKRT_OK when the store has the file `path`, DKRT_E_NOT_FOUND when it does not, else the error of the read. */
int32_t dkm_store_has(const uint8_t *path);

/* The percents of the DSP memory (out[0]) and the CPU memory (out[1]) that the ticked set of the last dkrt_fit takes; DKM_UNKNOWN for one without a limit, and both after a refused dkrt_fit. */
void dkm_fit_load(uint32_t out[2]);

#endif
