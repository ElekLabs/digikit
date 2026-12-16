/* Byte layout of dk_page_state and dk_canvas on the ColdFire (4-byte pointers), shared with the machines service, which builds them
 * (services/machines/src/native_page/state.rs and canvas_bytes.rs). module.c asserts it against the structs as the compiler lays them out; the Rust
 * test `layout_header_matches_the_constants` checks these numbers against the service's constants. */
#ifndef NATIVE_PAGE_LAYOUT_H
#define NATIVE_PAGE_LAYOUT_H
#define NP_STATE_BYTES 116
#define NP_OFF_VERSION 0
#define NP_OFF_SIZE 4
#define NP_OFF_TRACK 8
#define NP_OFF_PARAMS 12
#define NP_OFF_WORD_COUNT 44
#define NP_OFF_WORD_VALUES 48
#define NP_OFF_LEVEL 80
#define NP_OFF_WORD_STEPS 84
#define NP_CANVAS_BYTES 48
#define NP_OFF_CANVAS_WIDTH 0
#define NP_OFF_CANVAS_HEIGHT 4
#define NP_OFF_CANVAS_CALLS 8
#endif
