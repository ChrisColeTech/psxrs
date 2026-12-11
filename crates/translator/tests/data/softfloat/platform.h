/* The SoftFloat 3e platform header for psxrs's test build (docs/13 D-M16). Apple clang on arm64
   is little-endian and has a builtin 64-bit count-leading-zeros and 128-bit integers; the source
   is unchanged from Berkeley SoftFloat 3e (COPYING.txt), compiled only by the `mac_reference`
   test, never linked into a lifted image. */
#define LITTLEENDIAN 1
#define INLINE static inline
#define SOFTFLOAT_BUILTIN_CLZ 1
#define SOFTFLOAT_INTRINSIC_INT128 1
#include "opts-GCC.h"
