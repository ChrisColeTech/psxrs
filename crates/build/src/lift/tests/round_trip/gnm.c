/* The PS4 Gnm packet writers' title (`gnm.rs`): every writer the image answers, checked word by
   word against os's packets (`os/src/gnm_{shaders,draws,packets}.rs`), with the word after each
   left alone, and each refusal answered -1 with nothing written. */
typedef unsigned long u64;
typedef unsigned int u32;
typedef int s32;
#define GNM(nid) __asm__(nid "#G#G")
#define EXPORT __attribute__((visibility("default")))
EXPORT extern char library_gnm __asm__("libSceGnmDriver");
char library_gnm;
u64 set_vs(u32 *, u32, const u32 *, u32) GNM("gAhCn6UiU4Y");
u64 update_vs(u32 *, u32, const u32 *, u32) GNM("V31V01UiScY");
u64 set_ps(u32 *, u32, const u32 *) GNM("5uFKckiJYRM");
u64 update_ps(u32 *, u32, const u32 *) GNM("mLVL7N7BVBg");
u64 draw_index(u32 *, u32, u32, u64, u32, u32) GNM("HlTPoZ-oY7Y");
u64 draw_auto(u32 *, u32, u32, u32) GNM("GGsn7jMTxw4");
u64 draw_offset(u32 *, u32, u32, u32, u32) GNM("oYM+YzfCm2Y");
#define CHECK(condition) do { if (!(condition)) __builtin_trap(); } while (0)
#define MARK 0xaaaaaaaau
#define REFUSED 0xfffffffful
#define DRAWS 2000

static u32 words[64], wanted[64], count;
static const u32 vertex[7] = {0x100, 0, 0x22222222, 0x33, 0x44, 0x55, 0x66};
static const u32 bad_vertex[7] = {0x100, 1, 0x22222222, 0x33, 0x44, 0x55, 0x66};
static const u32 pixel[12] = {0x200, 0, 2, 3, 4, 5, 6, 7, 8, 9, 0xa, 0xb};
static const u32 bad_pixel[12] = {0x200, 1, 2, 3, 4, 5, 6, 7, 8, 9, 0xa, 0xb};

static u32 *fresh(void) {
  for (u32 i = 0; i < 64; i++) words[i] = MARK;
  count = 0;
  return words;
}
static u32 header(u32 op, u32 data, u32 flags) {
  return 0xc0000000u | ((data - 1) & 0x3fff) << 16 | op << 8 | flags;
}
static void put(u32 word) { wanted[count++] = word; }
static void set(u32 op, u32 offset, const u32 *values, u32 n) {
  put(header(op, n + 1, 0));
  put(offset);
  for (u32 i = 0; i < n; i++) put(values[i]);
}
static void context(int deferred, u32 offset, const u32 *values, u32 n) {
  if (deferred) set(0x10, 0xc01e0000u | offset, values, n);
  else set(0x69, offset, values, n);
}
static void filler(u32 n) {
  put(header(0x10, n - 1, 0));
  put(0);
}
/* The words written are the ones wanted, and the one after them is untouched. */
static void same(void) {
  for (u32 i = 0; i < count; i++) CHECK(words[i] == wanted[i]);
  CHECK(words[count] == MARK);
}
static void untouched(void) { CHECK(words[0] == MARK); }

static void vertices(int deferred, u32 modifier) {
  u64 (*call)(u32 *, u32, const u32 *, u32) = deferred ? update_vs : set_vs;
  u32 *at = fresh();
  CHECK(call(at, 0x1d, vertex, modifier) == 0);
  u32 first[2] = {vertex[0], 0};
  u32 resource = modifier ? (vertex[2] & 0xfcfffc3fu) | modifier : vertex[2];
  u32 second[2] = {resource, vertex[3]};
  set(0x76, 0x48, first, 2);
  set(0x76, 0x4a, second, 2);
  context(deferred, 0x207, vertex + 6, 1);
  context(deferred, 0x1b1, vertex + 4, 1);
  context(deferred, 0x1c3, vertex + 5, 1);
  filler(12);
  same();
  CHECK(call(fresh(), 0x1c, vertex, 0) == REFUSED);
  untouched();
  CHECK(call(fresh(), 0x1d, 0, 0) == REFUSED);
  untouched();
  CHECK(call(fresh(), 0x1d, vertex, 4) == REFUSED);
  untouched();
  CHECK(call(fresh(), 0x1d, bad_vertex, 0) == REFUSED);
  untouched();
}

static void pixels(int deferred) {
  u64 (*call)(u32 *, u32, const u32 *) = deferred ? update_ps : set_ps;
  u32 *at = fresh();
  CHECK(call(at, 0x28, pixel) == 0);
  u32 first[2] = {pixel[0], 0};
  set(0x76, 8, first, 2);
  set(0x76, 10, pixel + 2, 2);
  context(deferred, 0x1c4, pixel + 4, 2);
  context(deferred, 0x1b3, pixel + 6, 2);
  context(deferred, 0x1b6, pixel + 8, 1);
  context(deferred, 0x1b8, pixel + 9, 1);
  context(deferred, 0x203, pixel + 10, 1);
  context(deferred, 0x8f, pixel + 11, 1);
  filler(12);
  same();
  /* Null registers unbind the stage. */
  at = fresh();
  CHECK(call(at, 0x28, 0) == 0);
  static const u32 zero[2] = {0, 0}, all = 0xf;
  set(0x76, 8, zero, 2);
  context(deferred, 0x203, zero, 1);
  set(0x69, 0x8f, &all, 1);
  filler(0x1e);
  same();
  CHECK(call(fresh(), 0x27, pixel) == REFUSED);
  untouched();
  CHECK(call(fresh(), 0x28, bad_pixel) == REFUSED);
  untouched();
}

static void draws(void) {
  u64 indices = 0x1234567890ul;
  CHECK(draw_index(fresh(), 10, 36, indices, 0x80000001u, 0) == 0);
  put(header(0x27, 5, 0)), put(36), put((u32)indices), put((u32)(indices >> 32)), put(36), put(0);
  filler(4);
  same();
  CHECK(draw_index(fresh(), 9, 36, indices, 0, 0) == REFUSED);
  untouched();
  CHECK(draw_index(fresh(), 10, 36, 0, 0, 0) == REFUSED);
  untouched();
  CHECK(draw_index(fresh(), 10, 36, indices + 1, 0, 0) == REFUSED);
  untouched();
  CHECK(draw_index(fresh(), 10, 36, indices, 2, 0) == REFUSED);
  untouched();
  CHECK(draw_auto(fresh(), 7, 3, 0) == 0);
  put(header(0x2d, 2, 0)), put(3), put(2);
  filler(4);
  same();
  CHECK(draw_auto(fresh(), 8, 3, 0) == REFUSED);
  untouched();
  CHECK(draw_auto(fresh(), 7, 3, 4) == REFUSED);
  untouched();
  CHECK(draw_offset(fresh(), 9, 5, 7, 1) == 0);
  put(header(0x35, 4, 1)), put(7), put(5), put(7), put(0);
  filler(4);
  same();
  CHECK(draw_offset(fresh(), 10, 5, 7, 0) == REFUSED);
  untouched();
}

__attribute__((force_align_arg_pointer, visibility("hidden"))) void start(void) {
  vertices(0, 0);
  vertices(0, 0x3c0);
  vertices(1, 0);
  vertices(1, 0x3c0);
  pixels(0);
  pixels(1);
  draws();
  for (u32 i = 0; i < DRAWS; i++) CHECK(draw_auto(fresh(), 7, i, 0) == 0);
}
