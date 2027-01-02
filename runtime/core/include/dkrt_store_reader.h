/* The table `store_reader_info` (dkrt_abi::store_reader): the store's leased reads, for a service file, which cannot link the calls
 * itself. A module publishes it with `[[info]] name = "store_reader_info"` and defines it with DK_STORE_READER_INFO. */
#ifndef DKRT_STORE_READER_H
#define DKRT_STORE_READER_H
#include "dkrt.h"

#define DK_STORE_READER_INFO                                                                       \
    const struct {                                                                                 \
        uint32_t magic, version;                                                                   \
        int32_t (*open)(const uint8_t *, DkrtStoreFile *);                                         \
        int32_t (*read)(const DkrtStoreFile *, uint32_t, uint32_t, uint8_t *);                     \
        void (*close)(int32_t);                                                                    \
    } store_reader_info = {                                                                        \
        0x444b5352, 1, dkrt_store_lease, dkrt_store_read, dkrt_store_unlease,                      \
    }

#endif
