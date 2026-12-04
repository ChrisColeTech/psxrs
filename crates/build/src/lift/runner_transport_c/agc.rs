//! AGC packet builders answered inside the image (docs/11 S8a): the calls whose whole work is
//! writing the title's own command buffer or patching a packet in it, with os's exact words
//! (`os/src/ps5_agc/{registers,draws,packets}.rs`, reference-matched to rps5e). Anything else
//! goes to the host, as before: a refusal, a buffer that needs its callback for room, an
//! address outside guest memory. A macro, so that its text is part of the one transport
//! constant; it comes after `host_call` and before `lx_host_import`.

macro_rules! agc {
    () => {
        r#"/* A run that continues into the game answers these here; a compared or traced run, or one
   with PSXRS_LIFT_AGC_HOST, asks the host. -1: the host's (no answer here). */
enum{AG_ADD_CX,AG_ADD_UC,AG_ADD_SH,AG_SET_CX,AG_SET_UC,AG_SET_SH,AG_TABLE_CX,AG_TABLE_SH,AG_TABLE_UC,AG_INSTANCES,AG_CONTEXT,AG_RANGE,
 AG_INDEX_BUFFER,AG_INDEX_SIZE,AG_DRAW_AUTO,AG_DRAW_OFFSET};
typedef struct{const char*nid;int call;uint32_t opcode;}AgcName;
static const AgcName agc_names[]={{"d-6uF9sZDIU",AG_ADD_CX,0x9f},{"vRoArM9zaIk",AG_ADD_UC,0x64},{"z2duB-hHQSM",AG_ADD_SH,0x63},
 {"vcmNN+AAXnY",AG_SET_CX,0x9f},{"6lNcCp+fxi4",AG_SET_UC,0x64},{"Qrj4c+61z4A",AG_SET_SH,0x63},{"ZvwO9euwYzc",AG_TABLE_CX,0x9f},
 {"-HOOCn0JY48",AG_TABLE_SH,0x63},{"hvUfkUIQcOE",AG_TABLE_UC,0x64},{"tSBxhAPyytQ",AG_INSTANCES,0x2f},{"qj7QZpgr9Uw",AG_CONTEXT,0x10},
 {"n2fD4A+pb+g",AG_RANGE,0x76},{"l4fM9K-Lyks",AG_INDEX_BUFFER,0x26},{"-KRzWekV120",AG_INDEX_SIZE,0x7a},{"Yw0jKSqop+E",AG_DRAW_AUTO,0x2d},
 {"B+aG9DUnTKA",AG_DRAW_OFFSET,0x35}};
/* os's draw initiator bit for a modifier; bit 32 turns it off. */
static uint32_t agc_initiator(uint64_t modifier){return modifier&(1ull<<32)?0:((uint32_t)modifier>>3&0x20u);}
#define LX_AGC_NAMES (sizeof agc_names/sizeof agc_names[0])
#define LX_AGC_INVALID 0x8a6c000cull
static struct{uint32_t x,name;}agc_map[LX_AGC_NAMES];static uint32_t agc_count,agc_low=UINT32_MAX,agc_high;
static volatile LONG64 agc_fast_calls[LX_THREADS];
static int agc_in(uint64_t a,uint64_t bytes){return a<=LX_GUEST_SIZE&&bytes<=LX_GUEST_SIZE-a;}
static uint32_t agc_r32(uint64_t a){uint32_t v;memcpy(&v,guest_base+a,4);return v;}
static uint64_t agc_r64(uint64_t a){uint64_t v;memcpy(&v,guest_base+a,8);return v;}
static void agc_w32(uint64_t a,uint32_t v){memcpy(guest_base+a,&v,4);}
/* os's gnm_packets::header with the words in all: the count field is the words less two. */
static uint32_t agc_header(uint32_t opcode,uint32_t words,uint32_t low){return 0xc0000000u|((words-2)&0x3fffu)<<16|opcode<<8|low;}
/* Room for `words` at the buffer object's write position (+0x10; end +0x18, callback +0x20,
   words kept free +0x30): 1 with `*at`, 0 for none and no callback (the builder answers 0),
   -1 when only the title's callback could make room (the host's). */
static int agc_room(uint64_t buffer,uint32_t words,uint64_t*at){if(!buffer||!words)return 0;if(!agc_in(buffer+0x10,0x24))return -1;
 uint64_t position=agc_r64(buffer+0x10),end=agc_r64(buffer+0x18),callback=agc_r64(buffer+0x20);uint32_t kept=agc_r32(buffer+0x30);
 uint64_t free=(end-position)>>2;free=free>kept?free-kept:0;if(words<=free){*at=position;return 1;}return callback?-1:0;}
/* Writes the packets of `sizes` (their words in `words`) one after another; all must fit at once. */
static int agc_emit(uint64_t buffer,const uint32_t*words,uint32_t count,uint64_t*at){int room=agc_room(buffer,count,at);if(room<=0)return room;
 if(!agc_in(*at,(uint64_t)count*4))return -1;for(uint32_t i=0;i<count;i++)agc_w32(*at+i*4ull,words[i]);uint64_t next=*at+(uint64_t)count*4;memcpy(guest_base+buffer+0x10,&next,8);return 1;}
static int agc_packet(Cpu*c,const uint32_t*words,uint32_t count,uint64_t*result){uint64_t at=0;int done=agc_emit(c->gpr[7],words,count,&at);if(done<0)return -1;*result=done?at:0;return 0;}
static int agc_fast(Cpu*c,int call,uint32_t opcode,uint64_t*result){uint64_t a0=c->gpr[7],a1=c->gpr[6],a2=c->gpr[2],a3=c->gpr[1];
 switch(call){
 case AG_ADD_CX:case AG_ADD_UC:case AG_ADD_SH:{if(!a0||!agc_in(a0,20))return a0?-1:(*result=LX_AGC_INVALID,0);
  if((agc_r32(a0)>>8&0xff)!=opcode){*result=LX_AGC_INVALID;return 0;}uint64_t total=(uint64_t)agc_r32(a0+16)+(uint32_t)a1;if(total>0x3fff)return -1;
  agc_w32(a0+16,(uint32_t)total);*result=0;return 0;}
 case AG_SET_CX:case AG_SET_UC:case AG_SET_SH:{if(!a0||!agc_in(a0,12))return a0?-1:(*result=LX_AGC_INVALID,0);
  if((agc_r32(a0)>>8&0xff)!=opcode){*result=LX_AGC_INVALID;return 0;}if(!a1||(a1&3))return -1;
  agc_w32(a0+4,(uint32_t)a1);agc_w32(a0+8,(uint32_t)(a1>>32));*result=0;return 0;}
 case AG_TABLE_CX:case AG_TABLE_SH:case AG_TABLE_UC:{uint32_t count=(uint32_t)a2;if(count>0x3fff||(!a1&&count)||(a1&3))return -1;
  uint32_t w[5]={agc_header(opcode,5,0),(uint32_t)a1,(uint32_t)(a1>>32),0x80000000u,count};return agc_packet(c,w,5,result);}
 case AG_INSTANCES:{uint32_t w[2]={agc_header(0x2f,2,0),(uint32_t)a1};return agc_packet(c,w,2,result);}
 case AG_INDEX_BUFFER:{if(a1&1)return -1;uint32_t w[3]={agc_header(0x26,3,0),(uint32_t)a1,(uint32_t)(a1>>32)};return agc_packet(c,w,3,result);}
 case AG_INDEX_SIZE:{uint32_t size=(uint32_t)a1&0xff,cache=(uint32_t)a2&0xff,object=(uint32_t)a3&0xff;if(size>2||object>1)return -1;
  uint32_t w[3]={agc_header(0x7a,3,0),0x20000243u,0x400u|size|(cache&3)<<6|object<<14};return agc_packet(c,w,3,result);}
 case AG_DRAW_AUTO:{uint32_t w[3]={agc_header(0x2d,3,0),(uint32_t)a1,agc_initiator(a2)|2};return agc_packet(c,w,3,result);}
 case AG_DRAW_OFFSET:{uint32_t count=(uint32_t)a2;uint32_t w[5]={agc_header(0x35,5,0),count?count:1,(uint32_t)a1,count,agc_initiator(a3)};return agc_packet(c,w,5,result);}
 case AG_RANGE:{uint32_t reg=(uint32_t)a1,count=(uint32_t)a3;if(count>0x3ffe||reg>0xffff||reg+count>0x10000)return -1;if(a2&&!agc_in(a2,(uint64_t)count*4))return -1;
  uint64_t at=0;int room=agc_room(a0,count+2,&at);if(room<0)return -1;if(!room){*result=0;return 0;}if(!agc_in(at,(uint64_t)(a2?count+2:2)*4))return -1;
  agc_w32(at,agc_header(0x76,count+2,0));agc_w32(at+4,reg);for(uint32_t i=0;a2&&i<count;i++)agc_w32(at+8+i*4ull,agc_r32(a2+i*4ull));
  uint64_t next=at+(uint64_t)(count+2)*4;memcpy(guest_base+a0+0x10,&next,8);*result=at;return 0;}
 case AG_CONTEXT:{uint32_t op=(uint32_t)a1;static const uint32_t plans[4][6]={{5},{5,8,9,3,2},{3,5,8,9,2},{5,8,9,3,2,5}};static const uint32_t lengths[4]={1,5,5,6};
  if(op>3)return -1;uint32_t total=0,w[64];for(uint32_t i=0;i<lengths[op];i++)total+=plans[op][i];uint32_t n=0;
  for(uint32_t i=0;i<lengths[op];i++){uint32_t size=plans[op][i];w[n]=agc_header(0x10,size,i?0:0x68);for(uint32_t k=1;k<size;k++)w[n+k]=0;if(!i)w[n+1]=op;n+=size;}
  /* All of it fits, or the host does it packet by packet (its callback, or a partial answer of 0). */
  uint64_t at=0;int room=agc_room(a0,total,&at);if(room<=0)return -1;if(!agc_in(at,(uint64_t)total*4))return -1;
  for(uint32_t i=0;i<total;i++)agc_w32(at+i*4ull,w[i]);uint64_t next=at+(uint64_t)total*4;memcpy(guest_base+a0+0x10,&next,8);*result=at;return 0;}}
 return -1;}
static int answers_agc(Cpu*c,uint32_t x){if(x<agc_low||x>agc_high)return 0;int n=-1;for(uint32_t i=0;i<agc_count;i++)if(agc_map[i].x==x)n=(int)agc_map[i].name;if(n<0)return 0;
 uint64_t result=0;if(agc_fast(c,agc_names[n].call,agc_names[n].opcode,&result))return 0;uint64_t thread=current_thread_id();if(thread&&thread<LX_THREADS)InterlockedIncrement64(&agc_fast_calls[thread]);
 c->gpr[0]=result;lx_import_return(c);return 1;}
static unsigned __stdcall report_agc(void*unused){(void)unused;static LONG64 last[LX_THREADS];for(;;){Sleep(10000);LONG64 all=0;
 for(size_t i=1;i<LX_THREADS;i++){LONG64 now=InterlockedCompareExchange64(&agc_fast_calls[i],0,0);all+=now-last[i];last[i]=now;}
 char text[160];DWORD wrote;int n=snprintf(text,sizeof text,"lift image: %lld AGC packet calls answered here, not by the host, in 10 s\n",(long long)all);if(all)WriteFile(GetStdHandle(STD_ERROR_HANDLE),text,(DWORD)n,&wrote,0);}return 0;}
static void start_agc(void){if(!getenv("PSXRS_X5_CONTINUE")||getenv("PSXRS_X5_IMPORT_TRACE")||getenv("PSXRS_THREAD_TRACE")||getenv("PSXRS_LIFT_AGC_HOST"))return;
 for(size_t i=0;imports[i].slot;i++){if(imports[i].target<LX_HOST_BASE)continue;uint32_t x=(uint32_t)(imports[i].target-LX_HOST_BASE);if(strcmp(hosts[x].library,"libSceAgc"))continue;
  for(uint32_t n=0;n<LX_AGC_NAMES&&agc_count<LX_AGC_NAMES;n++){if(strcmp(imports[i].nid,agc_names[n].nid))continue;int seen=0;
   for(uint32_t k=0;k<agc_count;k++)seen|=agc_map[k].x==x;if(!seen){agc_map[agc_count].x=x;agc_map[agc_count].name=n;agc_count++;if(x<agc_low)agc_low=x;if(x>agc_high)agc_high=x;}}}
 if(agc_count&&getenv("PSXRS_LIFT_PROGRESS")){uintptr_t report=_beginthreadex(0,0,report_agc,0,0,0);if(report)CloseHandle((HANDLE)report);}}
"#
    };
}
