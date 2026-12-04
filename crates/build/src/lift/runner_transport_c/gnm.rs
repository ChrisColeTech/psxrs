//! PS4 Gnm packet writers answered inside the image (docs/11, after S8a): the libSceGnmDriver
//! calls whose whole work is writing the title's reserved command words, with os's exact words
//! (`os/src/gnm_shaders.rs`, `os/src/gnm_draws.rs`, `os/src/gnm_packets.rs`). Anything else
//! goes to the host, as before: every refusal (the host answers it) and any address outside guest
//! memory. A macro, so that its text is part of the one transport constant; it comes after
//! `agc`, whose guest-memory helpers it uses, and before `lx_host_import`.

macro_rules! gnm {
    () => {
        r#"/* A run that continues into the game answers these here; a compared or traced run, or one
   with PSXRS_LIFT_GNM_HOST, asks the host. */
enum{GN_SET_VS,GN_UPDATE_VS,GN_SET_PS,GN_UPDATE_PS,GN_DRAW_INDEX,GN_DRAW_AUTO,GN_DRAW_OFFSET};
typedef struct{const char*nid;int call;}GnmName;
static const GnmName gnm_names[]={{"gAhCn6UiU4Y",GN_SET_VS},{"V31V01UiScY",GN_UPDATE_VS},{"5uFKckiJYRM",GN_SET_PS},
 {"mLVL7N7BVBg",GN_UPDATE_PS},{"HlTPoZ-oY7Y",GN_DRAW_INDEX},{"GGsn7jMTxw4",GN_DRAW_AUTO},{"oYM+YzfCm2Y",GN_DRAW_OFFSET}};
#define LX_GNM_NAMES (sizeof gnm_names/sizeof gnm_names[0])
/* The bits of the vertex stage's resource word a modifier may not touch; the draw flags refused. */
#define LX_GNM_KEPT 0xfcfffc3fu
#define LX_GNM_FLAGS 0x1ffffffeu
static struct{uint32_t x,name;}gnm_map[LX_GNM_NAMES];static uint32_t gnm_count,gnm_low=UINT32_MAX,gnm_high;
static volatile LONG64 gnm_fast_calls[LX_THREADS];
/* os's gnm_packets: header (the count field is the data words less one), set, update, filler. */
static uint32_t gnm_header(uint32_t op,uint32_t data,uint32_t flags){return 0xc0000000u|((data-1)&0x3fffu)<<16|op<<8|flags;}
static void gnm_set(uint32_t*w,uint32_t*n,uint32_t op,uint32_t offset,const uint32_t*v,uint32_t count){w[(*n)++]=gnm_header(op,count+1,0);w[(*n)++]=offset;
 for(uint32_t i=0;i<count;i++)w[(*n)++]=v[i];}
static void gnm_context(uint32_t*w,uint32_t*n,int deferred,uint32_t offset,const uint32_t*v,uint32_t count){
 if(deferred)gnm_set(w,n,0x10,0xc01e0000u|offset,v,count);else gnm_set(w,n,0x69,offset,v,count);}
static void gnm_filler(uint32_t*w,uint32_t*n,uint32_t words){w[(*n)++]=gnm_header(0x10,words-1,0);w[(*n)++]=0;}
/* A stage's register block: 0 when it is outside guest memory (the host's). */
static int gnm_read(uint64_t a,uint32_t*r,uint32_t count){if(!agc_in(a,(uint64_t)count*4))return 0;for(uint32_t i=0;i<count;i++)r[i]=agc_r32(a+i*4ull);return 1;}
/* 1: the words are written and the call answers 0; 0: the host's. */
static int gnm_fast(Cpu*c,int call){uint64_t a0=c->gpr[7],a1=c->gpr[6],a2=c->gpr[2],a3=c->gpr[1],a4=c->gpr[8];uint32_t size=(uint32_t)a1,w[40],n=0,r[12];
 switch(call){
 case GN_SET_VS:case GN_UPDATE_VS:{int d=call==GN_UPDATE_VS;uint32_t modifier=(uint32_t)a3;
  if(!a0||size<=0x1c||!a2||(modifier&LX_GNM_KEPT)||!gnm_read(a2,r,7)||r[1])return 0;
  uint32_t first[2]={r[0],0},second[2]={modifier?(r[2]&LX_GNM_KEPT)|modifier:r[2],r[3]};gnm_set(w,&n,0x76,0x48,first,2);gnm_set(w,&n,0x76,0x4a,second,2);
  gnm_context(w,&n,d,0x207,r+6,1);gnm_context(w,&n,d,0x1b1,r+4,1);gnm_context(w,&n,d,0x1c3,r+5,1);gnm_filler(w,&n,12);break;}
 case GN_SET_PS:case GN_UPDATE_PS:{int d=call==GN_UPDATE_PS;static const uint32_t zero[2]={0,0},all=0xf;if(!a0||size<=0x27)return 0;
  if(!a2){gnm_set(w,&n,0x76,8,zero,2);gnm_context(w,&n,d,0x203,zero,1);gnm_set(w,&n,0x69,0x8f,&all,1);gnm_filler(w,&n,0x1e);break;}
  if(!gnm_read(a2,r,12)||r[1])return 0;uint32_t first[2]={r[0],0};gnm_set(w,&n,0x76,8,first,2);gnm_set(w,&n,0x76,10,r+2,2);
  gnm_context(w,&n,d,0x1c4,r+4,2);gnm_context(w,&n,d,0x1b3,r+6,2);gnm_context(w,&n,d,0x1b6,r+8,1);gnm_context(w,&n,d,0x1b8,r+9,1);
  gnm_context(w,&n,d,0x203,r+10,1);gnm_context(w,&n,d,0x8f,r+11,1);gnm_filler(w,&n,12);break;}
 case GN_DRAW_INDEX:{if(!a0||size!=10||!a3||(a3&1)||((uint32_t)a4&LX_GNM_FLAGS))return 0;
  w[n++]=gnm_header(0x27,5,0);w[n++]=(uint32_t)a2;w[n++]=(uint32_t)a3;w[n++]=(uint32_t)(a3>>32);w[n++]=(uint32_t)a2;w[n++]=0;gnm_filler(w,&n,4);break;}
 case GN_DRAW_AUTO:{if(!a0||size!=7||((uint32_t)a3&LX_GNM_FLAGS))return 0;w[n++]=gnm_header(0x2d,2,0);w[n++]=(uint32_t)a2;w[n++]=2;gnm_filler(w,&n,4);break;}
 case GN_DRAW_OFFSET:{if(!a0||size!=9)return 0;w[n++]=gnm_header(0x35,4,(uint32_t)a4&1);w[n++]=(uint32_t)a3;w[n++]=(uint32_t)a2;w[n++]=(uint32_t)a3;w[n++]=0;
  gnm_filler(w,&n,4);break;}
 default:return 0;}
 if(!agc_in(a0,(uint64_t)n*4))return 0;for(uint32_t i=0;i<n;i++)agc_w32(a0+i*4ull,w[i]);return 1;}
static int answers_gnm(Cpu*c,uint32_t x){if(x<gnm_low||x>gnm_high)return 0;int n=-1;for(uint32_t i=0;i<gnm_count;i++)if(gnm_map[i].x==x)n=(int)gnm_map[i].name;if(n<0)return 0;
 if(!gnm_fast(c,gnm_names[n].call))return 0;uint64_t thread=current_thread_id();if(thread&&thread<LX_THREADS)InterlockedIncrement64(&gnm_fast_calls[thread]);
 c->gpr[0]=0;lx_import_return(c);return 1;}
static unsigned __stdcall report_gnm(void*unused){(void)unused;static LONG64 last[LX_THREADS];for(;;){Sleep(10000);LONG64 all=0;
 for(size_t i=1;i<LX_THREADS;i++){LONG64 now=InterlockedCompareExchange64(&gnm_fast_calls[i],0,0);all+=now-last[i];last[i]=now;}
 char text[160];DWORD wrote;int n=snprintf(text,sizeof text,"lift image: %lld Gnm packet calls answered here, not by the host, in 10 s\n",(long long)all);if(all)WriteFile(GetStdHandle(STD_ERROR_HANDLE),text,(DWORD)n,&wrote,0);}return 0;}
static void start_gnm(void){if(!getenv("PSXRS_X5_CONTINUE")||getenv("PSXRS_X5_IMPORT_TRACE")||getenv("PSXRS_THREAD_TRACE")||getenv("PSXRS_LIFT_GNM_HOST"))return;
 for(size_t i=0;imports[i].slot;i++){if(imports[i].target<LX_HOST_BASE)continue;uint32_t x=(uint32_t)(imports[i].target-LX_HOST_BASE);if(strcmp(hosts[x].library,"libSceGnmDriver"))continue;
  for(uint32_t n=0;n<LX_GNM_NAMES&&gnm_count<LX_GNM_NAMES;n++){if(strcmp(imports[i].nid,gnm_names[n].nid))continue;int seen=0;
   for(uint32_t k=0;k<gnm_count;k++)seen|=gnm_map[k].x==x;if(!seen){gnm_map[gnm_count].x=x;gnm_map[gnm_count].name=n;gnm_count++;if(x<gnm_low)gnm_low=x;if(x>gnm_high)gnm_high=x;}}}
 if(gnm_count&&getenv("PSXRS_LIFT_PROGRESS")){uintptr_t report=_beginthreadex(0,0,report_gnm,0,0,0);if(report)CloseHandle((HANDLE)report);}}
"#
    };
}
