/* A guest for `lift_child_end.rs` (macOS). It runs inside `lift-run` (one process), in the
   image's folder: it writes its process id into `guest-started`, counts in `guest-alive` every
   20 ms while it runs, ends the process with code 1 when the test makes `guest-end`, and ends by
   itself after 40 s so that a failing test leaves nothing running for long. */
#define WINDOW 0x4000
#include "image.h"
#include <dlfcn.h>
#include <pthread.h>
#include <stdlib.h>
#include <unistd.h>

static char folder[1024];
/// Set once `beat` has written its first count, so `guest-alive` is never empty when the test acts.
static volatile int counted;

static void in_folder(char*out,size_t size,const char*name){snprintf(out,size,"%s/%s",folder,name);}

/* The count is written to a sibling and renamed over `guest-alive`, so a reader never sees the
   file truncated or half-written, and a process that dies mid-count leaves the last whole value.
   A plain fopen(path,"w") leaves an empty file if the process ends between the truncate and the
   flush, which made `lift_child_end`'s stability check flaky. */
static void*beat(void*unused){(void)unused;char path[1100],temp[1116];
  in_folder(path,sizeof path,"guest-alive");
  snprintf(temp,sizeof temp,"%s.new",path);
  for(unsigned long n=1;;n++){FILE*f=fopen(temp,"w");if(f){fprintf(f,"%lu",n);fclose(f);rename(temp,path);counted=1;}
    usleep(20000);}
  return 0;}

static void*ender(void*unused){(void)unused;char path[1100];
  in_folder(path,sizeof path,"guest-end");
  while(access(path,F_OK))usleep(20000);
  exit(1);}

int lx_runner_run(const LxHost*host,int continuing){(void)host;(void)continuing;Dl_info info;
  if(!dladdr((const void*)lx_runner_run,&info)||!info.dli_fname)return 1;
  snprintf(folder,sizeof folder,"%s",info.dli_fname);
  char*slash=strrchr(folder,'/');if(slash)*slash=0;
  pthread_t a,b;if(pthread_create(&a,0,beat,0)||pthread_create(&b,0,ender,0))return 1;
  while(!counted)usleep(2000);
  char path[1100];in_folder(path,sizeof path,"guest-started");
  FILE*f=fopen(path,"w");if(f){fprintf(f,"%d",(int)getpid());fclose(f);}
  sleep(40);return 1;}
