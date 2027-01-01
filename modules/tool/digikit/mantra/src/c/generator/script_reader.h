/* script_reader: reads the script files of mantra's data folder into `script_store`, at most one
 * file in each step. UI task: `dk_files_read` shares one buffer with all its users there. */
#ifndef SCRIPT_READER_H
#define SCRIPT_READER_H
#include <dk/core/module.h>

#define SCRIPT_FOLDER "data/digikit/mantra"

/* Empties the store and asks for a reading. */
void script_reader_init(dk_files *files);

/* Asks for a new reading. Safe to repeat. */
void script_reader_request(void);

/* One step of the reading. */
void script_reader_step(void);

/* The `script_store_hash` at the end of the last reading; 0 before the first one ends. */
uint32_t script_reader_revision(void);

#endif
