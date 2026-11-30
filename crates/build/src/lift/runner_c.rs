pub const PREFIX: &str = r#"#include "psxrs_cpu.h"
#include <windows.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#define LX_SENTINEL 0x7ffeffffffffffffull
#define LX_GUEST_SIZE 0x400000000ull
#define LX_TLS 0x200000000ull
#define LX_DATA 0x210000000ull
#define LX_STACK 0x300000000ull
typedef struct{uint64_t slot,target;const char*nid;}Import;
typedef struct{const char*library,*nid;}Host;
typedef struct{uint64_t id,image,file,memory,alignment;int64_t offset;}Tls;
static const char*modules[];static const Import imports[];static const Tls tls[];static const uint64_t tls_slots[];
static unsigned char*guest_base;
static int reserve_guest(void){guest_base=VirtualAlloc(0,LX_GUEST_SIZE,MEM_RESERVE,PAGE_NOACCESS);return!guest_base;}
static void*commit_guest(uint64_t a,uint64_t n,DWORD protection){return VirtualAlloc(guest_base+a,(size_t)n,MEM_COMMIT,protection);}
static void set_root(void){char p[MAX_PATH];DWORD n=GetModuleFileNameA(0,p,MAX_PATH);while(n&&p[n]!='\\')n--;
 if(n){p[n]=0;SetCurrentDirectoryA(p);}}
static uint64_t host_data(const char*n){static int ready;if(!ready){if(!commit_guest(LX_DATA,0x1000,PAGE_READWRITE))return 0;
 *(uint64_t*)(guest_base+LX_DATA)=0x595e9fbd94fda766ull;memcpy(guest_base+LX_DATA+0x100,"eboot.bin",10);
 *(uint64_t*)(guest_base+LX_DATA+0x200)=LX_DATA+0x100;*(uint32_t*)(guest_base+LX_DATA+0x208)=1;ready=1;}
 if(!strcmp(n,"f7uOxY9mM1U"))return LX_DATA;if(!strcmp(n,"djxxOmW6-aw"))return LX_DATA+0x200;
 if(!strcmp(n,"ZT4ODD2Ts9o"))return LX_DATA+0x208;if(!strcmp(n,"2sWzhYqFH4E"))return LX_DATA+0x300;return 0;}
static int map_range(uint64_t a,uint64_t n){uint64_t p=a&~0xfffull,e=(a+n+0xfff)&~0xfffull;
 return!commit_guest(p,e-p,PAGE_EXECUTE_READWRITE);}
static int load_one(const char*path){FILE*f=fopen(path,"rb");if(!f){fprintf(stderr,"open %s\n",path);return 1;}unsigned char h[28];
 if(fread(h,1,28,f)!=28||memcmp(h,"PSXNAT3",7)){fprintf(stderr,"header %s\n",path);fclose(f);return 1;}uint32_t count=*(uint32_t*)(h+24);
 for(uint32_t i=0;i<count;i++){unsigned char s[32];if(fread(s,1,32,f)!=32){fprintf(stderr,"segment header %s\n",path);return 1;}
  uint64_t a=*(uint64_t*)s,n=*(uint64_t*)(s+8),z=*(uint64_t*)(s+16);uint32_t r=*(uint32_t*)(s+28);if(z>n||map_range(a,n)){fprintf(stderr,"map %s %llx %llx\n",path,(unsigned long long)a,(unsigned long long)n);return 1;}
  unsigned char*b=malloc((size_t)n);if(!b||fread(b,1,(size_t)n,f)!=(size_t)n){free(b);fprintf(stderr,"segment data %s\n",path);return 1;}memcpy(guest_base+a,b,(size_t)z);
  for(uint32_t j=0;j<r;j++){uint64_t q[2];if(fread(q,8,2,f)!=2||q[0]+q[1]>n){free(b);return 1;}memcpy(guest_base+a+q[0],b+q[0],(size_t)q[1]);}free(b);}fclose(f);return 0;}
static int load_modules(void){for(size_t i=0;modules[i];i++)if(load_one(modules[i]))return 1;return 0;}
static int bind_imports(void){for(size_t i=0;imports[i].slot;i++){uint64_t t=imports[i].target;
 if(!t)t=host_data(imports[i].nid);if(!t)return 1;*(uint64_t*)(guest_base+imports[i].slot)=t;}return 0;}
static int setup_tls(Cpu*c){uint64_t total=0,max=0;for(size_t i=0;tls[i].id;i++){
 uint64_t n=(uint64_t)(-tls[i].offset);if(n>total)total=n;if(tls[i].id>max)max=tls[i].id;}
 size_t dto=(size_t)((total+0x10f)&~15ull),size=dto+(size_t)(max+1)*8;
 unsigned char*p=commit_guest(LX_TLS,size,PAGE_READWRITE);if(!p)return 1;uint64_t*dtv=(uint64_t*)(p+dto);
 for(size_t i=0;tls[i].id;i++){unsigned char*d=p+total+tls[i].offset;memcpy(d,guest_base+tls[i].image,(size_t)tls[i].file);
 dtv[tls[i].id]=LX_TLS+total+tls[i].offset;}unsigned char*tcb=p+total;uint64_t gtcb=LX_TLS+total;
 *(uint64_t*)tcb=gtcb;*(uint64_t*)(tcb+8)=LX_TLS+dto;*(uint64_t*)(tcb+0x10)=gtcb;
 *(uint64_t*)(tcb+0x28)=0x595e9fbd94fda766ull;for(size_t i=0;tls_slots[i];i++)
 *(uint64_t*)(guest_base+tls_slots[i])=gtcb;c->fs_base=gtcb;return 0;}
static void run_at(Cpu*c,uint64_t a){c->gpr[4]-=8;lx_store(c,c->gpr[4],8,LX_SENTINEL);c->rip=a;lx_dispatch(c);}
void lx_dynamic_dispatch(Cpu*c){unsigned char*p=guest_base+c->rip;if(p[0]==0xff&&p[1]==0x25){int32_t d;
 memcpy(&d,p+2,4);c->dispatch_kind=5;c->rip=lx_load(c,c->rip+6+d,8);lx_dispatch(c);return;}lx_unsupported(c,c->rip,6);}
static void bytes_out(const unsigned char*p,size_t n){for(size_t i=0;i<n;i++)printf("%02x",p[i]);putchar('\n');fflush(stdout);}
void lx_host_import(Cpu*c,uint32_t x){uint64_t rsp=c->gpr[4],caller=lx_load(c,rsp,8);printf("CALL %u %llx",x,(unsigned long long)caller);
 unsigned r[]={7,6,2,1,8,9};for(int i=0;i<6;i++)printf(" %llx",(unsigned long long)c->gpr[r[i]]);
 for(int i=0;i<8;i++){uint64_t lo=0,hi=0;memcpy(&lo,c->ymm[i].bytes,8);memcpy(&hi,c->ymm[i].bytes+8,8);printf(" %llx%016llx",(unsigned long long)hi,(unsigned long long)lo);}
 for(int i=0;i<4;i++)printf(" %llx",(unsigned long long)lx_load(c,rsp+8+i*8,8));printf(" %llx\n",(unsigned long long)c->fs_base);fflush(stdout);
 char op[16];for(;;){if(scanf("%15s",op)!=1){c->halted=1;return;}if(!strcmp(op,"RETURN")){char k;unsigned long long v;
  if(scanf(" %c %llx",&k,&v)!=2){c->halted=1;return;}if(k=='I')c->gpr[0]=v;else memcpy(c->ymm[0].bytes,&v,8);return;}
 if(!strcmp(op,"ERROR")){c->halted=1;return;}if(!strcmp(op,"READ")){unsigned long long a,n;scanf("%llx %llx",&a,&n);bytes_out(guest_base+a,(size_t)n);}
 else if(!strcmp(op,"WRITE")){unsigned long long a,n;scanf("%llx %llx",&a,&n);unsigned char*p=guest_base+a;for(size_t i=0;i<n;i++){unsigned v;scanf("%2x",&v);p[i]=(unsigned char)v;}puts("OK");fflush(stdout);}
 else if(!strcmp(op,"MAP")){unsigned long long h,n,pr,al;scanf("%llx %llx %llx %llx",&h,&n,&pr,&al);if(!h)h=0x220000000ull;void*p=commit_guest(h,n,PAGE_READWRITE);printf("MAPPED %llx\n",p?h:0);fflush(stdout);}}}
"#;
