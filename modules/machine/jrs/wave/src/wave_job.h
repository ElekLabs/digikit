/* wave_job.h: the table builder's job: GEN (a random table from the seed) or CONVERT (the sample of a pool entry into a table), written
   to the +Drive as WAVE/<name> and loaded into the entry. The table is built and written on the runtime's I/O task; the sample is read
   in the UI task. One job at a time. */
#ifndef WAVE_JOB_H
#define WAVE_JOB_H
#include <stdint.h>

enum { WAVE_JOB_GEN, WAVE_JOB_CONVERT };

/* Starts a job for pool entry `slot` with the tools' values (wave_tool). 0, or a negative status with a toast on the screen. */
int32_t wave_job_start(unsigned kind, unsigned slot);
/* -1 when no job runs, else its progress 0 .. 100. */
int wave_job_progress(void);
/* Keeps `path` as the file of pool entry `slot` in the module's settings (0: forgets the entry). */
void wave_job_keep(unsigned slot, const char *path);
void wave_job_fini(void);
#endif
