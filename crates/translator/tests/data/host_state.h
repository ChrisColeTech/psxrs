/* Runs code on the host CPU from a whole guest state: `host_run` loads `host_in`, jumps to
   `host_code`, and stores `host_out` when the code jumps or returns to `host_exit`. */
typedef struct __attribute__((aligned(64))) State {
  uint64_t gpr[16], rflags; uint32_t mxcsr, pad[13];
  uint8_t ymm[16][32]; /* at 192 */
  uint8_t fx[512];     /* at 704 */
} State;
_Static_assert(offsetof(State, ymm) == 192 && offsetof(State, fx) == 704, "the assembly's offsets");
State host_in, host_out;
uint64_t host_code, host_rsp;
void host_run(void);
extern char host_exit[];
#define GPR(op, n, r) op(n, r)
#define IN(n, r) "mov host_in+8*" #n "(%rip),%" #r "\n"
#define OUT(n, r) "mov %" #r ",host_out+8*" #n "(%rip)\n"
#define REGISTERS(op) op(0,rax) op(1,rcx) op(2,rdx) op(3,rbx) op(5,rbp) op(6,rsi) op(7,rdi) \
  op(8,r8) op(9,r9) op(10,r10) op(11,r11) op(12,r12) op(13,r13) op(14,r14) op(15,r15)
#define YIN(n) "vmovdqu host_in+192+32*" #n "(%rip),%ymm" #n "\n"
#define YOUT(n) "vmovdqu %ymm" #n ",host_out+192+32*" #n "(%rip)\n"
#define VECTORS(op) op(0) op(1) op(2) op(3) op(4) op(5) op(6) op(7) \
  op(8) op(9) op(10) op(11) op(12) op(13) op(14) op(15)
#define SAVE(n) "movaps %xmm" #n ",16*(" #n "-6)(%rsp)\n"
#define LOAD(n) "movaps 16*(" #n "-6)(%rsp),%xmm" #n "\n"
#define KEPT(op) op(6) op(7) op(8) op(9) op(10) op(11) op(12) op(13) op(14) op(15)
__asm__(".globl host_run\n.globl host_exit\nhost_run:\n"
  "push %rbx\npush %rbp\npush %rdi\npush %rsi\npush %r12\npush %r13\npush %r14\npush %r15\n"
  "sub $168,%rsp\n" KEPT(SAVE) "stmxcsr 160(%rsp)\nmov %rsp,host_rsp(%rip)\n"
  "fxrstor64 host_in+704(%rip)\n" VECTORS(YIN) "ldmxcsr host_in+136(%rip)\n"
  "pushq host_in+128(%rip)\npopfq\n" REGISTERS(IN) "mov host_in+32(%rip),%rsp\n"
  "jmp *host_code(%rip)\n"
  "host_exit:\n" REGISTERS(OUT) "mov %rsp,host_out+32(%rip)\nmov host_rsp(%rip),%rsp\n"
  "pushfq\npopq host_out+128(%rip)\ncld\nstmxcsr host_out+136(%rip)\n" VECTORS(YOUT)
  "fxsave64 host_out+704(%rip)\nvzeroupper\nfninit\nldmxcsr 160(%rsp)\n" KEPT(LOAD)
  "add $168,%rsp\npop %r15\npop %r14\npop %r13\npop %r12\npop %rsi\npop %rdi\npop %rbp\npop %rbx\n"
  "ret\n");
