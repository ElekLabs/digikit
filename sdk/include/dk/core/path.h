/**
 * @file dk/core/path.h
 *
 * The path functions join and split file paths that use "/".
 *
 * Use them on the paths of the file list and of samples. You give the text and a buffer. A path has at most 255 bytes.
 */
#ifndef DK_PATH_H
#define DK_PATH_H
/* For maintainers: the system package serves `dk_path_join` and `dk_path_leaf` as imports (runtime/apps/ui-components/src/path.c); the module build links `dk_path_parent` and `dk_path_split` into the module that calls them (sdk/src/core/path.c). */
#include <stdint.h>

#define DK_PATH_MAX 255 /**< the longest path, in bytes without the NUL */

/**
 * Writes `dir`, "/" and `leaf` into `out`. With `dir` "" (the root) it writes `leaf` only.
 * @return the length of the path, or 0 and `out` not written, when `leaf` is empty or the path does not fit 255 bytes or `cap`
 */
uint32_t dk_path_join(char *out, uint32_t cap, const char *dir, const char *leaf);
/** Removes the last part of the path in `dir`. Returns 1, or 0 when `dir` is the root ("") already. */
int dk_path_parent(char *dir);
/** Returns the part of the path after its last "/". The result points into `path`. */
const char *dk_path_leaf(const char *path);
/**
 * Splits a path from the root into its folder and file name: "a/b/k.wav" gives "a/b" and "k.wav". A file at the root gives the folder "".
 * @param path the path
 * @param dir the buffer for the folder
 * @param dir_cap the size of `dir` in bytes
 * @param leaf the buffer for the file name
 * @param leaf_cap the size of `leaf` in bytes; when the name does not fit, `leaf` gets ""
 * @return 1 on success; 0 when the path is empty or its folder does not fit `dir`, and nothing is written
 * @since 0.20.7
 */
int dk_path_split(const char *path, char *dir, uint32_t dir_cap, char *leaf, uint32_t leaf_cap);
#endif
