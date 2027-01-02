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

/* The `scripts_reading` values of mantra.proto. */
typedef enum script_reading {
    SCRIPT_READING_RUNS = 1,
    SCRIPT_READING_COMPLETE = 2,
    SCRIPT_READING_FAILED = 3,
} script_reading;

/* The last requested reading. It runs from `script_reader_request` on. It failed when the listing
 * failed, or when the card was busy and files were not read. */
script_reading script_reader_state(void);

/* The `script_store_hash` at the end of the last reading; 0 before the first one ends. */
uint32_t script_reader_revision(void);

#endif
