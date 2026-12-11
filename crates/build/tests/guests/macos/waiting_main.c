/* A guest for `lift_fault.rs` (macOS): main waits on a semaphore nobody signals while guest
   thread 2 calls a function that is not implemented. As in the runner, a failed call on thread
   2 ends nothing by itself: main ends when its wait is answered. */
#define WINDOW 0x4000
#include "image.h"
#include <pthread.h>

static const LxHost*host;

static void*second(void*unused){(void)unused;uint64_t value=0;
  call(host,2,2,0,0,0,0,0,0,&value);return 0;}

int lx_runner_run(const LxHost*given,int continuing){(void)continuing;
  uint64_t value=0;host=given;
  if(call(host,0,1,0x1000,0x2000,0,0,1,0,&value))return 1;
  uint64_t semaphore=*(uint64_t*)(window+0x1000);
  pthread_t thread;if(pthread_create(&thread,0,second,0))return 1;
  int ended=call(host,1,1,semaphore,1,0,0,0,0,&value);
  pthread_join(thread,0);
  return ended?1:0;}
