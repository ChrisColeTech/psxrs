//! The three helpers the emitted header declares and the runner defines on a host without
//! `rdtsc`/`rdtscp`/`cpuid` (docs/13 §2.2 item 1; `translator`'s `c_remaining.rs`, the `#else`
//! side). Every value is `reference-matched` (docs/14, M5b row): no console measurement exists.
//!
//! - `lx_tsc` is `mach_absolute_time`, the counter `os`'s `read_tsc` reads, at the rate its
//!   `tsc_frequency` reports (Apple silicon: 24 MHz, Q-M10). One clock everywhere.
//! - **Host choice, not `reference-matched`** (docs/waves/M7.md, Host load): a thread spinning on
//!   the counter naps `LX_TSC_NAP_NS` (20 µs) after `LX_TSC_SPIN_READS` (32) spinning reads.
//!   A spinning read is one at the same site as the read before it, whose site was last read
//!   under `LX_TSC_SPIN_GAP` ticks (2 µs) ago; a read at either of the thread's two latest sites
//!   keeps the run, any other read or an older site ends it. So a timed wait entered again and
//!   again (First Light's `f_14060bb40`: one read to set the deadline, then a loop of reads, at
//!   a measured 0.7-1.3 µs from one entry's loop to the next) counts across its entries, and
//!   two sites read in turn never count. The console spins; on the Mac the waiting guest
//!   thread pinned a core. The value read is still `mach_absolute_time` after the nap, so the
//!   clock stays monotonic at the same rate and the guest's wait still ends on its own
//!   deadline. The nap is a requested duration, not an upper bound on scheduler wakeup
//!   latency; the returned counter includes any oversleep.
//! - `lx_tsc_aux` is a fixed processor id, 0: arm64 user code has no TSC_AUX. Leaf 1's initial
//!   APIC id below is the same processor.
//! - `lx_cpuid` answers the PS4's processor (AMD Jaguar, family 16h, docs/13 §2.2) from a fixed
//!   table of the leaves First Light reads (its four `cpuid` sites, all in one function: leaves
//!   0, 1, 0x8000_0000 and 0x8000_0006; docs/waves/M5b.md §5). Any other leaf, at any subleaf,
//!   answers zero and stops the guest thread by name (halt class 12), so a title that reads more
//!   says which leaf it needs; nothing is guessed for it.

pub const CPU: &str = r#"#include <mach/mach_time.h>
#include <time.h>
#define LX_TSC_SPIN_GAP 48u
#define LX_TSC_SPIN_READS 32u
#define LX_TSC_NAP_NS 20000l
/* The spin detector: per thread, the two sites read most lately and when each was last read
   (`lx_tsc_old` is the slot to give a new site), the site read last, the run of spinning reads
   and the naps taken (read by the clock test). */
static __thread const void*lx_tsc_sites[2],*lx_tsc_site;
static __thread uint64_t lx_tsc_at[2],lx_tsc_naps;static __thread uint32_t lx_tsc_run,lx_tsc_old;
__attribute__((noinline)) uint64_t lx_tsc(void){
 const void*site=__builtin_return_address(0);uint64_t now=mach_absolute_time();
 uint32_t k=site==lx_tsc_sites[0]?0u:site==lx_tsc_sites[1]?1u:2u;
 if(k==2u){k=lx_tsc_old;lx_tsc_sites[k]=site;lx_tsc_run=0;}
 else if(now-lx_tsc_at[k]>=LX_TSC_SPIN_GAP)lx_tsc_run=0;
 else if(site==lx_tsc_site&&++lx_tsc_run>=LX_TSC_SPIN_READS){
  struct timespec nap={0,LX_TSC_NAP_NS};nanosleep(&nap,NULL);
  lx_tsc_run=0;lx_tsc_naps++;now=mach_absolute_time();}
 lx_tsc_old=1u-k;lx_tsc_at[k]=now;lx_tsc_site=site;return now;}
uint64_t lx_tsc_aux(void){return 0;}
/* leaf, then eax ebx ecx edx. 0: highest standard leaf 0xd, "AuthenticAMD". 1: family 16h
   model 0 stepping 0; 64-byte CLFLUSH, 8 logical processors, APIC id 0; Jaguar's features
   (ecx: SSE3 PCLMULQDQ SSSE3 CX16 SSE4.1 SSE4.2 MOVBE POPCNT AES XSAVE OSXSAVE AVX F16C;
   edx: AMD's 0x178bfbff, x87 through SSE2 and HTT). 0x80000000: highest extended leaf
   0x8000001e and the vendor again. 0x80000006: L2 of 2048 KiB, 16-way, 64-byte lines, no L3;
   its L2 TLB words are not modelled and read zero. */
static const struct{uint32_t leaf,r[4];}lx_cpuid_table[]={
 {0x00000000u,{0x0000000du,0x68747541u,0x444d4163u,0x69746e65u}},
 {0x00000001u,{0x00700f00u,0x00080800u,0x3ed82203u,0x178bfbffu}},
 {0x80000000u,{0x8000001eu,0x68747541u,0x444d4163u,0x69746e65u}},
 {0x80000006u,{0x00000000u,0x00000000u,0x08008140u,0x00000000u}}};
void lx_cpuid(uint32_t leaf,uint32_t subleaf,uint32_t out[4]){
 for(size_t i=0;i<sizeof lx_cpuid_table/sizeof lx_cpuid_table[0];i++)
  if(lx_cpuid_table[i].leaf==leaf){memcpy(out,lx_cpuid_table[i].r,16);return;}
 memset(out,0,16);ThreadContext*v=thread_context();
 fprintf(stderr,"lift cpuid stopped: leaf %#x subleaf %#x is not in the console's table thread=%llu\n",
  leaf,subleaf,(unsigned long long)current_thread_id());fflush(stderr);
 if(v&&v->cpu){v->cpu->unsupported_address=v->cpu->rip;v->cpu->unsupported_class=12;v->cpu->halted=1;}}
"#;
