//! Protocol 2's import slots, the runner's side (`constants/slots.rs` has the layout and
//! `services/platform/slots.rs` the host's side). A macro, so that its text can be part of the
//! one transport constant; it comes before `lx_host_import`, which calls it. An import call
//! writes its arguments into its thread's slot and spins for up to `LX_SLOT_SPIN_MICROS` on the
//! answer before it sleeps on the slot's event. Started without `PSXRS_LIFT_SLOTS` (a test's own
//! host), calls go over the pipe as text, as before.

macro_rules! slots {
    () => {
        r#"#define LX_SLOT_SPIN_MICROS 25
typedef struct{volatile LONG state,host_waits,guest_waits,active;uint32_t index,kind;uint64_t request,thread,caller,integers[6],xmm[16],stack[4],thread_pointer,value;char pad[48];}LxSlot;
typedef struct{uint32_t magic,version;volatile LONG stop;char pad[52];LxSlot slot[LX_THREADS];}LxSlots;
_Static_assert(sizeof(LxSlot)==320&&offsetof(LxSlots,slot)==64,"slot layout");
_Static_assert(offsetof(LxSlot,integers)==48&&offsetof(LxSlot,xmm)==96&&offsetof(LxSlot,stack)==224&&offsetof(LxSlot,thread_pointer)==256&&offsetof(LxSlot,value)==264,"slot payload");
static LxSlots*lx_slots;static char slots_name[200];static HANDLE slot_door,slot_events[LX_THREADS][2];static LONGLONG slot_spin;
static int open_slots(void){const char*name=getenv("PSXRS_LIFT_SLOTS");if(!name)return 0;LxSlots*s=0;HANDLE m=0;
 if(strlen(name)<sizeof(slots_name)-16&&(m=OpenFileMappingA(FILE_MAP_ALL_ACCESS,FALSE,name)))s=MapViewOfFile(m,FILE_MAP_ALL_ACCESS,0,0,sizeof(LxSlots));
 if(m)CloseHandle(m);char e[256];snprintf(e,sizeof e,"%s-door",name);if(s&&s->magic==0x54584c53u&&s->version==1)slot_door=OpenEventA(EVENT_MODIFY_STATE,FALSE,e);
 if(!slot_door){if(s)UnmapViewOfFile(s);fprintf(stderr,"lift image: the import slots %s cannot be opened, or are not of layout 1\n",name);fflush(stderr);return 1;}
 strcpy(slots_name,name);LARGE_INTEGER f;QueryPerformanceFrequency(&f);slot_spin=f.QuadPart*LX_SLOT_SPIN_MICROS/1000000;lx_slots=s;return 0;}
/* A thread's first call opens its slot's two events and rings the door, so the host starts the
   slot's worker. Ids are reused, one thread at a time: the last one retired the slot (closing
   its events) before its id was free, so the next one opens them again. */
static int slot_ready(uint64_t thread){if(slot_events[thread][0])return 1;char e[256];
 snprintf(e,sizeof e,"%s-q%llu",slots_name,(unsigned long long)thread);HANDLE q=OpenEventA(EVENT_MODIFY_STATE,FALSE,e);
 snprintf(e,sizeof e,"%s-a%llu",slots_name,(unsigned long long)thread);HANDLE a=OpenEventA(SYNCHRONIZE|EVENT_MODIFY_STATE,FALSE,e);
 if(!q||!a){if(q)CloseHandle(q);if(a)CloseHandle(a);return 0;}slot_events[thread][1]=a;slot_events[thread][0]=q;InterlockedExchange(&lx_slots->slot[thread].active,1);SetEvent(slot_door);return 1;}
static int slot_call(Cpu*c,uint32_t x,uint64_t caller,uint64_t rsp,uint64_t*value,uint32_t*kind){uint64_t thread=current_thread_id();
 if(InterlockedCompareExchange(&lx_slots->stop,0,0)||!thread||thread>=LX_THREADS||!slot_ready(thread))return 1;LxSlot*s=&lx_slots->slot[thread];
 s->index=x;s->request=(uint64_t)InterlockedIncrement64(&next_request);s->thread=thread;s->caller=caller;
 unsigned r[]={7,6,2,1,8,9};for(int i=0;i<6;i++)s->integers[i]=c->gpr[r[i]];for(int i=0;i<8;i++)memcpy(&s->xmm[i*2],c->ymm[i].bytes,16);
 for(int i=0;i<4;i++)s->stack[i]=lx_load(c,rsp+8+i*8,8);s->thread_pointer=c->fs_base;
 InterlockedExchange(&s->state,1);if(InterlockedCompareExchange(&s->host_waits,0,0))SetEvent(slot_events[thread][0]);
 LARGE_INTEGER start,now;QueryPerformanceCounter(&start);
  for(;;){if(InterlockedCompareExchange(&lx_slots->stop,0,0))return 1;if(InterlockedCompareExchange(&s->state,2,2)==2)break;QueryPerformanceCounter(&now);if(now.QuadPart-start.QuadPart<slot_spin){YieldProcessor();continue;}
   InterlockedExchange(&s->guest_waits,1);DWORD wait=WAIT_OBJECT_0;if(InterlockedCompareExchange(&s->state,2,2)!=2&&!InterlockedCompareExchange(&lx_slots->stop,0,0))wait=WaitForSingleObject(slot_events[thread][1],INFINITE);InterlockedExchange(&s->guest_waits,0);if(wait!=WAIT_OBJECT_0)return 1;}
 *value=s->value;*kind=s->kind;InterlockedExchange(&s->state,0);return 0;}
/* The thread has finished: its worker ends. */
static void retire_slot(uint64_t thread){if(lx_slots&&thread<LX_THREADS&&slot_events[thread][0]){InterlockedExchange(&lx_slots->slot[thread].active,2);SetEvent(slot_events[thread][0]);CloseHandle(slot_events[thread][0]);CloseHandle(slot_events[thread][1]);slot_events[thread][0]=slot_events[thread][1]=0;}}
"#
    };
}
