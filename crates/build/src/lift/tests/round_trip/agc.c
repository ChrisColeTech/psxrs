/* The AGC packet builders' title (`agc.rs`): every builder the image answers, checked word by
   word against os's packets (`os/src/ps5_agc`), with full, empty and refilled buffers. Case 1
   passes; cases 2 to 6 each make one call os refuses, which ends the run with its name. */
typedef unsigned long u64;
typedef unsigned int u32;
typedef int s32;
#define KERNEL(nid) __asm__(nid "#K#K")
#define AGC(nid) __asm__(nid "#A#A")
#define EXPORT __attribute__((visibility("default")))
EXPORT extern char library_kernel __asm__("libkernel");
EXPORT extern char library_agc __asm__("libSceAgc");
char library_kernel, library_agc;
s32 file_open(const char *, s32, s32) KERNEL("1G3lF1Gg1k8");
long file_read(s32, void *, u64) KERNEL("Cg4srZ6TKbU");
u64 add_cx(u64, u64) AGC("d-6uF9sZDIU");
u64 add_uc(u64, u64) AGC("vRoArM9zaIk");
u64 add_sh(u64, u64) AGC("z2duB-hHQSM");
u64 set_cx(u64, u64) AGC("vcmNN+AAXnY");
u64 set_sh(u64, u64) AGC("Qrj4c+61z4A");
u64 table_cx(u64, u64, u64) AGC("ZvwO9euwYzc");
u64 table_sh(u64, u64, u64) AGC("-HOOCn0JY48");
u64 table_uc(u64, u64, u64) AGC("hvUfkUIQcOE");
u64 instances(u64, u64) AGC("tSBxhAPyytQ");
u64 context(u64, u64) AGC("qj7QZpgr9Uw");
u64 range(u64, u64, u64, u64) AGC("n2fD4A+pb+g");
u64 index_buffer(u64, u64) AGC("l4fM9K-Lyks");
u64 index_size(u64, u64, u64, u64) AGC("-KRzWekV120");
u64 draw_auto(u64, u64, u64) AGC("Yw0jKSqop+E");
u64 draw_offset(u64, u64, u64, u64) AGC("B+aG9DUnTKA");
#define CHECK(condition) do { if (!(condition)) __builtin_trap(); } while (0)
#define INVALID 0x8a6c000cul
#define MARK 0xaaaaaaaau
#define ADDS 2000

/* A command buffer object: write position at 0x10, end 0x18, callback 0x20, argument 0x28,
   words kept free at 0x30. */
static u64 object[8];
static u32 words[1024], spare[256];
static u32 pairs[8] __attribute__((aligned(8)));

static void buffer(u32 *at, u64 count, u64 callback, u32 kept) {
  for (u64 i = 0; i < count; i++) at[i] = MARK;
  object[2] = (u64)at;
  object[3] = (u64)(at + count);
  object[4] = callback;
  object[5] = 0x55;
  object[6] = kept;
}

static u64 refill(u64 which, u64 needed, u64 argument) {
  CHECK(which == (u64)object && argument == 0x55 && needed >= 5);
  buffer(spare, 256, 0, 0);
  return 1;
}

static void same(const u32 *at, const u32 *wanted, u64 count) {
  for (u64 i = 0; i < count; i++) CHECK(at[i] == wanted[i]);
}

static void packets(void) {
  u64 b = (u64)object, p = (u64)pairs;
  buffer(words, 1024, 0, 0);
  CHECK(table_cx(b, p, 3) == (u64)&words[0]);
  u32 cx[] = {0xc0039f00u, (u32)p, (u32)(p >> 32), 0x80000000u, 3};
  same(&words[0], cx, 5);
  CHECK(table_sh(b, 0, 0) == (u64)&words[5]);
  u32 sh[] = {0xc0036300u, 0, 0, 0x80000000u, 0};
  same(&words[5], sh, 5);
  CHECK(table_uc(b, p, 0x3fff) == (u64)&words[10]);
  CHECK(words[10] == 0xc0036400u && words[14] == 0x3fff);
  CHECK(object[2] == (u64)&words[15]);
  /* Patches: the count, the address, a wrong packet, none. */
  CHECK(add_cx((u64)&words[0], 5) == 0 && words[4] == 8);
  CHECK(add_uc((u64)&words[0], 1) == INVALID && words[4] == 8);
  CHECK(add_cx(0, 1) == INVALID);
  CHECK(add_uc((u64)&words[10], 0) == 0 && words[14] == 0x3fff);
  CHECK(add_sh((u64)&words[5], 0x3fff) == 0 && words[9] == 0x3fff);
  u64 q = p + 16;
  CHECK(set_cx((u64)&words[0], q) == 0 && words[1] == (u32)q && words[2] == (u32)(q >> 32));
  CHECK(set_sh((u64)&words[0], q) == INVALID && set_cx(0, q) == INVALID);
  /* Instances and shader registers, with values and for the caller to fill. */
  CHECK(instances(b, 7) == (u64)&words[15] && words[15] == 0xc0002f00u && words[16] == 7);
  u32 values[] = {1, 2, 3};
  CHECK(range(b, 0x40, (u64)values, 3) == (u64)&words[17]);
  u32 run[] = {0xc0037600u, 0x40, 1, 2, 3};
  same(&words[17], run, 5);
  CHECK(range(b, 0xfffe, 0, 2) == (u64)&words[22]);
  CHECK(words[22] == 0xc0027600u && words[23] == 0xfffe && words[24] == MARK);
  CHECK(object[2] == (u64)&words[26]);
  /* Draw state and draws: the index buffer, its size, and the initiator's bit 0x20 from the
     modifier's bit 8, which bit 32 turns off. */
  CHECK(index_buffer(b, 0x123456789a) == (u64)&words[26]);
  u32 base[] = {0xc0012600u, 0x3456789a, 0x12};
  same(&words[26], base, 3);
  CHECK(index_size(b, 0x101, 0x2ff, 0x101) == (u64)&words[29]);
  u32 size[] = {0xc0017a00u, 0x20000243u, 0x400u | 1 | 3 << 6 | 1 << 14};
  same(&words[29], size, 3);
  CHECK(draw_auto(b, 36, 0x100) == (u64)&words[32]);
  u32 automatic[] = {0xc0012d00u, 36, 0x22};
  same(&words[32], automatic, 3);
  CHECK(draw_auto(b, 6, 0x100000100ul) == (u64)&words[35] && words[37] == 2);
  CHECK(draw_offset(b, 12, 0, 0x100) == (u64)&words[38]);
  u32 offset[] = {0xc0033500u, 1, 12, 0, 0x20};
  same(&words[38], offset, 5);
  CHECK(draw_offset(b, 3, 99, 0) == (u64)&words[43] && words[44] == 99 && words[47] == 0);
}

static void contexts(void) {
  u64 b = (u64)object;
  static const u32 sizes[4][6] = {{5}, {5, 8, 9, 3, 2}, {3, 5, 8, 9, 2}, {5, 8, 9, 3, 2, 5}};
  static const u32 counts[4] = {1, 5, 5, 6};
  for (u32 op = 0; op < 4; op++) {
    buffer(words, 1024, 0, 0);
    CHECK(context(b, op) == (u64)&words[0]);
    u32 at = 0;
    for (u32 i = 0; i < counts[op]; i++) {
      u32 size = sizes[op][i];
      CHECK(words[at] == (0xc0001000u | (size - 2) << 16 | (i ? 0 : 0x68)));
      for (u32 k = 1; k < size; k++) CHECK(words[at + k] == (i == 0 && k == 1 ? op : 0));
      at += size;
    }
    CHECK(words[at] == MARK && object[2] == (u64)&words[at]);
  }
}

static void rooms(void) {
  u64 b = (u64)object, p = (u64)pairs;
  /* No room and no callback: nothing written, 0. */
  buffer(words, 4, 0, 0);
  CHECK(table_cx(b, p, 1) == 0 && instances(b, 1) != 0 && range(b, 0, 0, 3) == 0);
  CHECK(context(b, 0) == 0 && words[2] == MARK);
  CHECK(table_cx(0, p, 1) == 0);
  /* Kept words: 7 free, 2 kept, so 5 fit and nothing after. */
  buffer(words, 7, 0, 2);
  CHECK(table_cx(b, p, 1) == (u64)&words[0] && instances(b, 1) == 0);
  /* Part of a context operation, then no room: os writes the first packet and answers 0. */
  buffer(words, 4, 0, 0);
  CHECK(context(b, 2) == 0 && words[0] == 0xc0011068u && words[1] == 2 && words[3] == MARK);
  CHECK(object[2] == (u64)&words[3]);
  /* The callback gives new room. */
  buffer(words, 2, (u64)refill, 0);
  CHECK(table_cx(b, p, 2) == (u64)&spare[0] && spare[0] == 0xc0039f00u && spare[4] == 2);
}

__attribute__((force_align_arg_pointer, visibility("hidden"))) void start(void) {
  char which = 0;
  s32 file = file_open("/app0/case.txt", 0, 0);
  CHECK(file >= 0 && file_read(file, &which, 1) == 1);
  u64 b = (u64)object, p = (u64)pairs;
  buffer(words, 1024, 0, 0);
  u64 at = table_cx(b, p, 8);
  switch (which) {
  case '2': add_cx(at, 0x3ff8); break;
  case '3': set_cx(at, p + 2); break;
  case '4': table_cx(b, p, 0x4000); break;
  case '5': context(b, 4); break;
  case '6': range(b, 0xffff, 0, 2); break;
  case '7': index_buffer(b, p + 1); break;
  case '8': index_size(b, 3, 0, 0); break;
  default:
    packets();
    contexts();
    rooms();
    buffer(words, 1024, 0, 0);
    at = table_cx(b, p, 8);
    for (u32 i = 0; i < ADDS; i++) CHECK(add_cx(at, 0) == 0);
  }
}
