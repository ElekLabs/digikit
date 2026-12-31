// The range of a knob value: 0.0 to 1.0, for any float32 bits.
//
// DK_UNIT(R, ONE, ZERO)
//   maths:         R = the float32 value of R taken into 0.0 .. 1.0. The bits are compared as integers, so it also holds for a
//                  value that is not a number or is infinite: the result is the end that the sign bit points to.
//   arguments:     R = the value (in and out), ONE = 0x3f800000, ZERO = 0 (all R registers)
//   instructions:  2
//
// The caller writes the trailing ";".

#define DK_UNIT(R, ONE, ZERO) \
    R = MIN(R, ONE); \
    R = MAX(R, ZERO)
