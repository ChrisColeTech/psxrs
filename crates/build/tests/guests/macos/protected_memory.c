/* A guest for `lift_protect.rs` (macOS): its guest memory is eight 16 KiB pages, four of them
   from 0x10000. Main's calls: protect the second of those read-only through an unaligned range
   (the image's `lx_guest_protect` really changes the page), create a semaphore whose handle goes
   into the first page, and one whose handle goes into the second. */
#define WINDOW 0x20000
#include "image.h"

#define PAGE 0x4000
#define PAGES_AT 0x10000

int lx_runner_run(const LxHost*host,int continuing){(void)continuing;
  uint64_t value=0;
  if(call(host,1,1,PAGES_AT+PAGE+0x10,0x1000,0x11,0,0,0,&value))return 1;
  fprintf(stderr,"protect: %llx\n",(unsigned long long)value);
  if(call(host,0,1,PAGES_AT,PAGES_AT+2*PAGE,0,0,1,0,&value))return 1;
  fprintf(stderr,"create: %llx, handle written: %s\n",(unsigned long long)value,
    *(uint64_t*)(window+PAGES_AT)?"true":"false");
  return call(host,0,1,PAGES_AT+PAGE,PAGES_AT+2*PAGE,0,0,1,0,&value)?1:0;}
