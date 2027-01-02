// What happens to a sample cursor that has left [start, end). One rule for every reader: a loop of 2 frames or more takes
// the index back by its length, one time, and keeps the fraction; else, or if the index is still outside, the voice ends.
//
// DK_CURSOR_WRAP(INDEX, FLAGS, LOAD_LO, LO, HI, LEN, TWO, UP, WRAPPED, END)
//   INDEX     the frame index, outside [LO, HI); after the macro it is inside, or the code is at END
//   FLAGS     the cursor's done word (bit 1: loop); destroyed
//   LOAD_LO   an instruction that makes LO valid (it may write FLAGS' register)
//   LEN, TWO  scratch
//   UP, WRAPPED   two labels of the caller's own; END: where the voice ends
#define DK_CURSOR_WRAP(INDEX, FLAGS, LOAD_LO, LO, HI, LEN, TWO, UP, WRAPPED, END) \
    LEN = 2; \
    FLAGS = FLAGS AND LEN; \
    IF EQ JUMP END; \
    LOAD_LO; \
    LEN = HI - LO; \
    TWO = 2; \
    COMP(LEN, TWO); \
    IF LT JUMP END; \
    COMP(INDEX, LO); \
    IF LT JUMP UP; \
    INDEX = INDEX - LEN; \
    JUMP WRAPPED; \
UP: \
    INDEX = INDEX + LEN; \
WRAPPED: \
    COMP(INDEX, LO); \
    IF LT JUMP END; \
    COMP(INDEX, HI); \
    IF GE JUMP END
