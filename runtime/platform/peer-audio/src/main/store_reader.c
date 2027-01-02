#include "dkrt_store_reader.h"

/* Reuse the resident store's leases. The reader retains the extent between
 * bounded reads. The adapter adds a table and owns none of the file policy. */
DK_STORE_READER_INFO;
