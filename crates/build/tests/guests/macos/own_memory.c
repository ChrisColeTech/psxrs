/* A guest for `lift_memory.rs` (macOS): its guest memory is three 16 KiB pages, the last never
   accessible. Main's calls are a semaphore's creation (its handle is written into a cell), the
   unlock of the destroyed mutex a cell names (read from it), and an unlock through a pointer
   at the page that cannot be read. */
#define WINDOW 0xc000
#define NONE_FROM 0x8000
#include "image.h"

#define CELLS 0x1000

int lx_runner_run(const LxHost*host,int continuing){(void)continuing;
  uint64_t*cells=(uint64_t*)(window+CELLS),value=0;
  cells[1]=2; /* a mutex handle that says destroyed */
  if(call(host,0,1,CELLS,0x2000,0,0,1,0,&value))return 1;
  fprintf(stderr,"create: %llx, handle written: %s\n",(unsigned long long)value,
    cells[0]?"true":"false");
  if(call(host,1,1,CELLS+8,0,0,0,0,0,&value))return 1;
  fprintf(stderr,"unlock a destroyed mutex: %llx\n",(unsigned long long)value);
  return call(host,1,1,NONE_FROM,0,0,0,0,0,&value)?1:0;}
