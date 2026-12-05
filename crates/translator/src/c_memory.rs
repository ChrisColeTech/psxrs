/// Every access to guest memory, at a host address already checked by `lx_range`.
///
/// Guest threads are host threads, and their code relies on x86's order. On an x86 host that order
/// is what plain moves give, if the compiler emits each access once, in program order. Volatile
/// accesses are exactly that, and cost no instruction. Their types have alignment 1, so an
/// unaligned one is defined, and they may alias anything. Each is one move of its size, so an
/// aligned one is atomic as on x86; 32 bytes are two moves of 16, as x86 promises no more.
///
/// Other hosts (the web) order less. There an aligned access of up to 8 bytes is an acquire load
/// or a release store, and an unaligned one, which cannot be atomic, has a fence. Wider accesses
/// are made of these.
pub const MEMORY_HEADER: &str = r#"#pragma once
#include <stdint.h>
#include <stddef.h>
#include <string.h>
#include <math.h>
#include <fenv.h>
#include <float.h>
#include <limits.h>
#if !defined(__wasm__) && (defined(__x86_64__) || defined(_M_X64))
#include <immintrin.h>
#include <cpuid.h>
#define LX_NATIVE_X86 1
#endif
/* In a package the guest window's base and bound are values given at link (W-ABI,
   `LX_GUEST_LINKED` from the toolchain flags; `psxrs_runtime.c` defines them from the manifest).
   They are constant objects, which no store can change, so clang loads each once per function
   and keeps it, as it did the literals before (LIFT-SPEED item 2). The bound is at least a page,
   more than any access, so `a > bound - n` is the whole check. Harnesses with their own buffer
   leave the flag out and use `Cpu`'s fields (macros: `Cpu` is declared later). */
#if defined(LX_GUEST_LINKED)
__attribute__((visibility("hidden"))) extern const uint64_t lx_guest_base, lx_guest_bound;
#define LX_MEMORY_BASE(c) lx_guest_base
#define LX_MEMORY_SIZE(c) lx_guest_bound
#define LX_OUTSIDE(c,a,n) ((a)>lx_guest_bound-(n))
#else
#define LX_MEMORY_BASE(c) ((c)->memory_base)
#define LX_MEMORY_SIZE(c) ((c)->memory_size)
#define LX_OUTSIDE(c,a,n) ((a)>(c)->memory_size||(n)>(c)->memory_size-(a))
#endif
#define LX_ANY __attribute__((aligned(1),may_alias))
#define LX_ALIAS __attribute__((may_alias))
typedef uint8_t lx_any1; typedef uint16_t LX_ANY lx_any2; /* at any address */
typedef uint32_t LX_ANY lx_any4; typedef uint64_t LX_ANY lx_any8;
typedef uint8_t lx_whole1; typedef uint16_t LX_ALIAS lx_whole2; /* at a multiple of the size */
typedef uint32_t LX_ALIAS lx_whole4; typedef uint64_t LX_ALIAS lx_whole8;
#if defined(LX_NATIVE_X86)
#define LX_GET(N,at) (*(const volatile lx_any##N*)(uintptr_t)(at))
#define LX_PUT(N,at,v) (*(volatile lx_any##N*)(uintptr_t)(at)=(lx_any##N)(v))
static inline void lx_pause(void) { _mm_pause(); }
#else
#define LX_DEFINE_ACCESS(N) \
static inline uint64_t lx_get_##N(uint64_t at) { uint64_t v; \
  if(at%N==0)return __atomic_load_n((const lx_whole##N*)(uintptr_t)at,__ATOMIC_ACQUIRE); \
  v=*(const volatile lx_any##N*)(uintptr_t)at;__atomic_thread_fence(__ATOMIC_ACQUIRE);return v;} \
static inline void lx_put_##N(uint64_t at,uint64_t v) { \
  if(at%N==0){__atomic_store_n((lx_whole##N*)(uintptr_t)at,(lx_whole##N)v,__ATOMIC_RELEASE);return;} \
  __atomic_thread_fence(__ATOMIC_RELEASE);*(volatile lx_any##N*)(uintptr_t)at=(lx_any##N)v;}
LX_DEFINE_ACCESS(1)
LX_DEFINE_ACCESS(2)
LX_DEFINE_ACCESS(4)
LX_DEFINE_ACCESS(8)
#define LX_GET(N,at) lx_get_##N(at)
#define LX_PUT(N,at,v) lx_put_##N(at,v)
static inline void lx_pause(void) {}
#endif
static inline uint64_t lx_guest_get(uint64_t at,uint32_t n) {
  return n==8?LX_GET(8,at):n==4?LX_GET(4,at):n==2?LX_GET(2,at):LX_GET(1,at);
}
static inline void lx_guest_put(uint64_t at,uint32_t n,uint64_t v) {
  if(n==8)LX_PUT(8,at,v);else if(n==4)LX_PUT(4,at,v);else if(n==2)LX_PUT(2,at,v);
  else LX_PUT(1,at,v);
}
static inline void lx_guest_get16(uint64_t at,uint8_t*v) {
#if defined(LX_NATIVE_X86)
  __m128i q=*(const volatile __m128i_u*)(uintptr_t)at; memcpy(v,&q,16);
#else
  uint64_t l=LX_GET(8,at),h=LX_GET(8,at+8); memcpy(v,&l,8); memcpy(v+8,&h,8);
#endif
}
static inline void lx_guest_put16(uint64_t at,const uint8_t*v) {
#if defined(LX_NATIVE_X86)
  __m128i q; memcpy(&q,v,16); *(volatile __m128i_u*)(uintptr_t)at=q;
#else
  uint64_t l,h; memcpy(&l,v,8); memcpy(&h,v+8,8); LX_PUT(8,at,l); LX_PUT(8,at+8,h);
#endif
}
/* Any number of bytes: vectors, x87 numbers and saved states. */
static inline void lx_guest_read(uint64_t at,uint8_t*v,uint32_t n) {
  if(n==32){lx_guest_get16(at,v);lx_guest_get16(at+16,v+16);return;}
  if(n==16){lx_guest_get16(at,v);return;}
  for(;n>=8;n-=8,at+=8,v+=8){uint64_t q=lx_guest_get(at,8);memcpy(v,&q,8);}
  if(n&4){uint32_t q=(uint32_t)lx_guest_get(at,4);memcpy(v,&q,4);at+=4;v+=4;}
  if(n&2){uint16_t q=(uint16_t)lx_guest_get(at,2);memcpy(v,&q,2);at+=2;v+=2;}
  if(n&1)*v=(uint8_t)lx_guest_get(at,1);
}
static inline void lx_guest_write(uint64_t at,const uint8_t*v,uint32_t n) {
  if(n==32){lx_guest_put16(at,v);lx_guest_put16(at+16,v+16);return;}
  if(n==16){lx_guest_put16(at,v);return;}
  for(;n>=8;n-=8,at+=8,v+=8){uint64_t q;memcpy(&q,v,8);lx_guest_put(at,8,q);}
  if(n&4){uint32_t q;memcpy(&q,v,4);lx_guest_put(at,4,q);at+=4;v+=4;}
  if(n&2){uint16_t q;memcpy(&q,v,2);lx_guest_put(at,2,q);at+=2;v+=2;}
  if(n&1)lx_guest_put(at,1,*v);
}
"#;
