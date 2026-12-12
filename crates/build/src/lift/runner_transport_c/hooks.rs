//! A title's hook (translator `emit_hook.rs`), the runner's side: the thread's sixteen registers go
//! to the host through its import slot (`words::HOOK`), and come back with the hook's answer.
//! While it waits the thread runs the host's calls of guest functions on itself, as an import
//! does. A macro, so that its text can be part of the one transport constant; it comes after
//! `slots!()`, whose functions it calls.

macro_rules! hooks {
    () => {
        r#"#define LX_SLOT_HOOK 0xfffffffeu
_Static_assert(sizeof(((Cpu*)0)->gpr)==sizeof(((LxSlot*)0)->xmm),"hook registers");
/* Without slots (a test's own host over the pipe) no hook is answered, and the guest runs its own
   code. A failed or stopped post, or an answer that is not an integer, ends the thread as a failed
   import does: halted, which the hook's caller checks. */
int lx_hook(Cpu*c,uint32_t id){if(!lx_slots)return 0;uint64_t thread=current_thread_id();
 if(InterlockedCompareExchange(&lx_slots->stop,0,0)||!thread||thread>=LX_THREADS||!slot_ready(thread)){lx_ending(c);return 0;}
 LxSlot*s=&lx_slots->slot[thread];s->index=LX_SLOT_HOOK;s->request=(uint64_t)InterlockedIncrement64(&next_request);
 s->thread=thread;s->caller=0;s->integers[0]=id;memcpy(s->xmm,c->gpr,sizeof(c->gpr));s->thread_pointer=c->fs_base;
 if(slot_serve(c,s,thread)){lx_ending(c);return 0;}uint32_t kind=s->kind;uint64_t value=s->value;
 if(kind==1)memcpy(c->gpr,s->xmm,sizeof(c->gpr));InterlockedExchange(&s->state,0);
 if(kind!=1||InterlockedCompareExchange(&lifecycle_fault,0,0)){lx_ending(c);return 0;}return value!=0;}
"#
    };
}
