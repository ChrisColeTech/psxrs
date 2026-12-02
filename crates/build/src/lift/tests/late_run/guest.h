/* What the late-module test's two guest modules share. A symbol is named as a console module
   names one, `NID#library#module`, with K for libkernel and L for the late module. */
typedef unsigned long u64;
typedef int s32;
#define KERNEL(nid) __asm__(nid "#K#K")
#define LATE(nid) __asm__(nid "#L#L")
#define EXPORT __attribute__((visibility("default")))
#ifdef __cplusplus
extern "C" {
#endif
/* What the late module's start and stop routines were called with, and how often. */
typedef struct Seen { u64 starts, size, argp, third, constructed; } Seen;
EXPORT s32 late_add(s32, s32) LATE("YQ0navp+YIc"); /* `puts`, so that a lookup by name finds it */
EXPORT u64 late_tls(void) LATE("LATEtls0001");     /* adds 1 to a thread's own 41 */
EXPORT s32 late_throw(s32) LATE("LATEthrow01");    /* throws it through three frames */
EXPORT extern Seen late_seen LATE("LATEseen001");
/* The names of the two libraries, for the dynamic table to point at. */
EXPORT extern char library_kernel __asm__("libkernel");
EXPORT extern char library_late __asm__("libLate");
#ifdef __cplusplus
}
#endif
