//! One call of a host function, over the import slots or the pipe. A macro, so that its text can
//! be part of the one transport constant; it comes before the mutex protocol and
//! `lx_host_import`, which call it.

macro_rules! host_call {
    () => {
        r#"/* One call of host function `x` with the thread's registers: its value and whether it is an
   integer (else a float). Nonzero: the run is ending, and the thread has halted. */
static int host_call(Cpu*c,uint32_t x,uint64_t*value,int*integer){uint64_t rsp=c->gpr[4],caller=lx_load(c,rsp,8);
 if(lx_slots){uint32_t kind;if(slot_call(c,x,caller,rsp,value,&kind)||!kind){InterlockedExchange(&lifecycle_fault,1);c->halted=1;return 1;}*integer=kind==1;return 0;}
 char command[4096],response[8192];int n=snprintf(command,sizeof(command),"CALL %u %llx",x,(unsigned long long)caller);
 unsigned r[]={7,6,2,1,8,9};for(int i=0;i<6;i++)n+=snprintf(command+n,sizeof(command)-n," %llx",(unsigned long long)c->gpr[r[i]]);
 for(int i=0;i<8;i++){uint64_t lo=0,hi=0;memcpy(&lo,c->ymm[i].bytes,8);memcpy(&hi,c->ymm[i].bytes+8,8);n+=snprintf(command+n,sizeof(command)-n," %llx%016llx",(unsigned long long)hi,(unsigned long long)lo);}
 for(int i=0;i<4;i++)n+=snprintf(command+n,sizeof(command)-n," %llx",(unsigned long long)lx_load(c,rsp+8+i*8,8));snprintf(command+n,sizeof(command)-n," %llx",(unsigned long long)c->fs_base);
 if(transact(current_thread_id(),command,response)||!strncmp(response,"ERROR",5)){InterlockedExchange(&lifecycle_fault,1);c->halted=1;return 1;}char kind;unsigned long long got;if(sscanf(response,"RETURN %c %llx",&kind,&got)!=2){InterlockedExchange(&lifecycle_fault,1);c->halted=1;return 1;}
 *value=got;*integer=kind=='I';return 0;}
"#
    };
}
