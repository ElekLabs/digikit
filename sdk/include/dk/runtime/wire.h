/**
 * @file dk/runtime/wire.h
 *
 * The wire functions read and write the protobuf format in byte buffers.
 *
 * The codecs that patchkit generates from your .proto file use them. You can also call them to read or write a message yourself.
 * A reader never reads after its end. After a failed read, `err` is set and each later call returns 0. A writer that has no room sets `err`, and its output is then not complete. */
#ifndef DK_WIRE_H
#define DK_WIRE_H
/* For maintainers: freestanding. These are declarations; the bodies are the SDK component sdk/src/wire/wire.c, which the packer links into a module that calls one. */
#include <stdint.h>

#define DK_WIRE_VARINT 0u
#define DK_WIRE_I64 1u
#define DK_WIRE_LEN 2u
#define DK_WIRE_I32 5u

/** The generated codecs use DK_WIRE_FN for their functions. It is static inline, unless the build defines it. */
#ifndef DK_WIRE_FN
#define DK_WIRE_FN static inline
#endif
/* The decoders must not use jump tables: the ColdFire check refuses data in the code. */
#if defined(__GNUC__) && !defined(__clang__)
#define DK_WIRE_NO_TABLES __attribute__((optimize("no-jump-tables")))
#else
#define DK_WIRE_NO_TABLES
#endif

/** Reads protobuf fields from a byte buffer. */
typedef struct {
    const uint8_t *p;   /**< the next byte */
    const uint8_t *end; /**< one past the last byte */
    int32_t err;        /**< 1 after a failed read */
} dk_wire_reader;

/** Writes protobuf fields into a byte buffer. */
typedef struct {
    uint8_t *p;   /**< the next byte */
    uint8_t *end; /**< one past the last byte */
    int32_t err;  /**< 1 after a write that did not fit */
} dk_wire_writer;

/** Sets a reader to the start of a buffer.
    @param r the reader
    @param p the bytes; they must stay valid while the reader is used
    @param n the number of bytes */
void dk_wire_reader_init(dk_wire_reader *r, const uint8_t *p, uint32_t n);
/** Reads a varint of up to 10 bytes and keeps the low 32 bits.
    @param r the reader
    @return the number; 0, with `err` set, past the end or after 10 bytes */
uint32_t dk_wire_get_varint(dk_wire_reader *r);
/** Reads the key of the next field.
    @param r the reader
    @param wire_type receives a DK_WIRE_* value
    @return the field number, or 0 at the end or on an error */
uint32_t dk_wire_get_key(dk_wire_reader *r, uint32_t *wire_type);
/** Reads a field with a length.
    @param r the reader
    @param n receives the length
    @return the start of the bytes in the buffer of the reader, or 0 with `err` set when the length passes the end */
const uint8_t *dk_wire_get_len(dk_wire_reader *r, uint32_t *n);
/** Skips a field. Groups are not supported.
    @param r the reader
    @param wire_type the DK_WIRE_* value of the field */
void dk_wire_skip(dk_wire_reader *r, uint32_t wire_type);
/** Sets a writer to the start of a buffer.
    @param w the writer
    @param p the buffer
    @param cap the number of bytes in the buffer */
void dk_wire_writer_init(dk_wire_writer *w, uint8_t *p, uint32_t cap);
/** Writes a number as a varint. Sets `err` when it does not fit.
    @param w the writer
    @param v the number */
void dk_wire_put_varint(dk_wire_writer *w, uint32_t v);
/** Writes a signed number as protobuf does: a negative number takes 10 bytes. Sets `err` when it does not fit.
    @param w the writer
    @param s the number */
void dk_wire_put_int32(dk_wire_writer *w, int32_t s);
/** Returns the number of bytes of a number as a varint.
    @param v the number */
uint32_t dk_wire_size_varint(uint32_t v);
/** Returns the number of bytes that `dk_wire_put_int32` writes: 10 for a negative number.
    @param v the number */
uint32_t dk_wire_size_int32(int32_t v);
/** Writes the key of a field. Sets `err` when it does not fit.
    @param w the writer
    @param field the field number
    @param wire_type a DK_WIRE_* value */
void dk_wire_put_key(dk_wire_writer *w, uint32_t field, uint32_t wire_type);
/** Copies bytes without a call of the C library.
    @param to the target
    @param from the source
    @param n the number of bytes */
void dk_wire_copy(void *to, const void *from, uint32_t n);
/** Writes bytes as they are. Sets `err` and writes nothing when they do not fit.
    @param w the writer
    @param p the bytes
    @param n the number of bytes */
void dk_wire_put_bytes(dk_wire_writer *w, const void *p, uint32_t n);
/** Sets bytes to zero without a call of the C library.
    @param to the target
    @param n the number of bytes */
void dk_wire_zero(void *to, uint32_t n);
#endif
