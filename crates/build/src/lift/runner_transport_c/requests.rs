//! The requests lift-run sends the image (READ, WRITE, MAP, RESERVE, UNMAP, PROTECT, QUERY, BASE, SPAWN,
//! JOIN, DETACH, DTORS, INVOKE, FUNCTION), each served on a thread of its own. A macro, so that
//! its text can be part of the one transport constant: it comes after the guest-thread and mapping
//! helpers it calls and before `protocol_reader`, which starts it. `FUNCTION` runs its function on
//! a new thread; it serves only a host without import slots (a test's): with slots, the thread
//! whose import calls back runs the function itself (`slots.rs`).

macro_rules! requests {
    () => {
        r#"static unsigned __stdcall service_request(void*value){char*line=value,*cursor=line;unsigned long long request,thread,a,b,c,d=0;char op[16];
 if(sscanf(cursor,"REQ %llx %llx %15s",&request,&thread,op)!=3){free(line);return 1;}cursor=strchr(cursor,' ');cursor=strchr(cursor+1,' ');cursor=strchr(cursor+1,' ')+1;
 if(!strcmp(op,"READ")&&sscanf(cursor+5,"%llx %llx",&a,&b)==2){EnterCriticalSection(&output_lock);printf("RES %llx ",request);for(size_t i=0;i<b;i++)printf("%02x",guest_base[a+i]);printf("\n");fflush(stdout);LeaveCriticalSection(&output_lock);}
 else if(!strcmp(op,"WRITE")){char*data;if(sscanf(cursor+6,"%llx %llx",&a,&b)==2&&(data=strchr(strchr(cursor+6,' ')+1,' '))){data++;for(size_t i=0;i<b;i++){unsigned v;sscanf(data+i*2,"%2x",&v);guest_base[a+i]=(unsigned char)v;}output("RES %llx OK\n",request);}}
 else if(!strcmp(op,"MAP")&&sscanf(cursor+4,"%llx %llx %llx %llx",&a,&b,&c,&d)>=2){a=map_place(a,b,d);output("RES %llx MAPPED %llx\n",request,a&&commit_guest(a,b,PAGE_READWRITE)?a:0);}
 /* Address space only (the window is reserved already): placed like MAP, nothing committed. With
    the last field set, a range with a committed page is refused (0). */
 else if(!strcmp(op,"RESERVE")&&sscanf(cursor+8,"%llx %llx %llx %llx",&a,&b,&d,&c)==4){a=c&&any_committed(a,b)?0:map_place(a,b,d);output("RES %llx MAPPED %llx\n",request,a);}
 else if(!strcmp(op,"UNMAP")&&sscanf(cursor+6,"%llx %llx",&a,&b)==2&&b&&a+b>=a&&a+b<=LX_GUEST_BOUND&&decommit_guest(a,b))output("RES %llx OK\n",request);
 else if(!strcmp(op,"PROTECT")&&sscanf(cursor+8,"%llx %llx %llx",&a,&b,&c)==3&&protect_guest(a,b,(unsigned)c))output("RES %llx OK\n",request);
 else if(!strcmp(op,"QUERY")&&sscanf(cursor+6,"%llx %llx",&a,&b)==2){int ok=a+b>=a&&a+b<=LX_GUEST_BOUND;uint64_t p=a;MEMORY_BASIC_INFORMATION m;
  while(ok&&p<a+b){if(!VirtualQuery(guest_base+p,&m,sizeof m)||m.State!=MEM_COMMIT)ok=0;else p=(uint64_t)((unsigned char*)m.BaseAddress+m.RegionSize-guest_base);}
  if(ok&&!b)ok=VirtualQuery(guest_base+a,&m,sizeof m)&&m.State==MEM_COMMIT;output("RES %llx MAPPED %d\n",request,ok);}
 else if(!strcmp(op,"BASE"))output("RES %llx BASE %llx\n",request,(unsigned long long)(uintptr_t)guest_base);
 else if(!strcmp(op,"SPAWN")){long priority;int detached;if(sscanf(cursor+6,"%llx %llx %llx %d %ld",&a,&b,&c,&detached,&priority)==5&&!spawn_guest(a,b,0,c,detached,&a))output("RES %llx CALL %llx 0\n",request,a);else output("RES %llx ERROR\n",request);}
 else if(!strcmp(op,"JOIN")&&sscanf(cursor+5,"%llx",&a)==1&&!join_guest(a,&b,0))output("RES %llx CALL %llx %llx\n",request,a,b);
 /* A thread that has already finished is not joined after this, so its id is free at once. */
 else if(!strcmp(op,"DETACH")&&sscanf(cursor+7,"%llx",&a)==1&&a<LX_THREADS&&detach_guest(a))output("RES %llx CALL %llx 0\n",request,a);
 else if(!strcmp(op,"DTORS")&&sscanf(cursor+6,"%llx",&a)==1&&a){InterlockedExchange64(&thread_exit_hook,(LONG64)a);output("RES %llx CALL 0 0\n",request);}
 /* A function that halts has no result, so its answer is ERROR. Its thread says why on stderr. */
 else if(!strcmp(op,"INVOKE")){int halted=1;if(sscanf(cursor+7,"%llx %llx",&a,&b)==2&&!spawn_guest(a,b,0,0x100000,0,&a)&&!join_guest(a,&c,&halted)&&!halted)output("RES %llx CALL 0 %llx\n",request,c);else output("RES %llx ERROR\n",request);}
 else if(!strcmp(op,"FUNCTION")){int halted=1;uint64_t more[3];unsigned long long m0,m1,m2;if(sscanf(cursor+9,"%llx %llx %llx %llx %llx",&a,&b,&m0,&m1,&m2)==5&&(more[0]=m0,more[1]=m1,more[2]=m2,!spawn_guest(a,b,more,0x100000,0,&a))&&!join_guest(a,&c,&halted)&&!halted)output("RES %llx CALL 0 %llx\n",request,c);else output("RES %llx ERROR\n",request);}
 else output("RES %llx ERROR\n",request);free(line);return 0;}
"#
    };
}
