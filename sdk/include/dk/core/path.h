/* <dk/core/path.h>: file path helpers. Paths use '/' and the public limit of 255 bytes. The system package serves each function as an import
   (runtime/apps/ui-components/src/path.c), so a module carries no copy. */
#ifndef DK_PATH_H
#define DK_PATH_H
#include <stdint.h>

#define DK_PATH_MAX 255 /* longest public path, in bytes without the NUL */

/* dir + "/" + leaf into out of cap bytes; returns the length, or 0 when leaf is empty or the path does not fit in 255 bytes or in cap
   (out is then not written). dir "" is the root: the result is leaf alone. */
uint32_t dk_path_join(char *out, uint32_t cap, const char *dir, const char *leaf);
/* Cuts the last part of dir. 1 when it cut one, 0 at the root. */
int dk_path_parent(char *dir);
/* The part of a path after its last '/'. */
const char *dk_path_leaf(const char *path);
/**
 * Splits a root-relative path into its folder and its file name: "a/b/k.wav" gives folder "a/b" and name "k.wav". A file at the root gives the folder "".
 * @param path the path
 * @param dir the buffer for the folder
 * @param dir_cap the size of `dir` in bytes
 * @param leaf the buffer for the file name
 * @param leaf_cap the size of `leaf` in bytes; a name that does not fit gives "" (the cursor then has no file to find)
 * @return 1 when it is split; 0 when the path is empty or its folder does not fit `dir_cap` (nothing is written then)
 * @since 0.20.7
 */
int dk_path_split(const char *path, char *dir, uint32_t dir_cap, char *leaf, uint32_t leaf_cap);
#endif
