//! Guest-thread key destructors, after its entry and exit hook return.
macro_rules! destructors {
    () => {
        r#"/* The runtime's LX_KEY_NEXT writes one (destructor, value) pair at `out` per request,
   answering 1 until there are none. Each destructor runs on this thread with its value. */
static void run_key_destructors(Cpu*c,uint64_t out){char command[256],response[8192];char kind;unsigned long long more;
 while(!c->halted&&!InterlockedCompareExchange(&lifecycle_fault,0,0)){
  snprintf(command,sizeof(command),"CALL %u 0 %llx 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 %llx",LX_KEY_NEXT,(unsigned long long)out,(unsigned long long)c->fs_base);
  if(transact(current_thread_id(),command,response)||sscanf(response,"RETURN %c %llx",&kind,&more)!=2){InterlockedExchange(&lifecycle_fault,1);c->halted=1;return;}
  if(!more)return;uint64_t destructor=lx_load(c,out,8);c->gpr[7]=lx_load(c,out+8,8);run_at(c,destructor);}}
"#
    };
}
