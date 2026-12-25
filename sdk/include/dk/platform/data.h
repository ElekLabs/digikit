/**
 * @file dk/platform/data.h
 *
 * The data folder `data/<module id>/` in the digikit store holds the files of your module.
 *
 * Use `dk_data_path` to make the path of a file. Read the file with `dk_files_read`, or list the folder with `dk_files_list` and the root DK_FILES_STORE (<dk/platform/files.h>).
 * For `dk_files_read`, you give the buffer. Get it from `dk_alloc` and keep it as long as you need the data.
 *
 * Limits: the file functions take at most 159 bytes of path. `dk_data_path` does not check this limit. */
#ifndef DK_DATA_H
#define DK_DATA_H
/* For maintainers: the folder is not next to the .dkm because the modules/ list is capped at 32 entries. For now only the host writes the files. dk_files_read reads through the runtime's staging buffer. */
#include <dk/core/module.h>

#define DK_DATA_E_PATH (-1) /**< the error of `dk_data_path` */

/** Writes "data/<module_id>/<name>" into `out`.
    @param out receives the path, ended by NUL
    @param cap the size of `out` in bytes, the NUL included
    @param module_id the id of your module
    @param name the file name; not empty, without "/" and ".."
    @return the length of the path, or DK_DATA_E_PATH when an argument is NULL, the name is not allowed or the path does not fit */
static inline int32_t dk_data_path(char *out, uint32_t cap, const char *module_id, const char *name)
{
    static const char prefix[] = "data/";
    uint32_t n = 0, i;
    if (!out || !module_id || !name || !name[0])
        return DK_DATA_E_PATH;
    for (i = 0; name[i]; i++) {
        if (name[i] == '/' || (name[i] == '.' && name[i + 1] == '.'))
            return DK_DATA_E_PATH;
    }
    for (i = 0; prefix[i]; i++) {
        if (n + 1 >= cap)
            return DK_DATA_E_PATH;
        out[n++] = prefix[i];
    }
    for (i = 0; module_id[i]; i++) {
        if (n + 1 >= cap)
            return DK_DATA_E_PATH;
        out[n++] = module_id[i];
    }
    if (n + 1 >= cap)
        return DK_DATA_E_PATH;
    out[n++] = '/';
    for (i = 0; name[i]; i++) {
        if (n + 1 >= cap)
            return DK_DATA_E_PATH;
        out[n++] = name[i];
    }
    out[n] = 0;
    return (int32_t)n;
}
#endif
