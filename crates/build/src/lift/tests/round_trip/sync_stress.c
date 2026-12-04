/* The sync stress title (`sync_stress.rs`, F6): eight threads at once on every kind of mutex,
   trylock and timed lock, a bounded queue on two conditions, and a malloc-like free list under one
   static-initializer lock. Every count and invariant is exact; a failed check traps. */
typedef unsigned long u64;
typedef unsigned int u32;
typedef int s32;
#define KERNEL(nid) __asm__(nid "#K#K")
#define EXPORT __attribute__((visibility("default")))
EXPORT extern char library_kernel __asm__("libkernel");
char library_kernel;
s32 mutex_init(u64 *, u64 *, const char *) KERNEL("cmo1RIYva9o");
s32 mutex_lock(u64 *) KERNEL("9UK1vLZQft4");
s32 mutex_trylock(u64 *) KERNEL("upoVrzMHFeE");
s32 mutex_timedlock(u64 *, u32) KERNEL("IafI2PxcPnQ");
s32 mutex_unlock(u64 *) KERNEL("tn3VlD0hG60");
s32 mutex_destroy(u64 *) KERNEL("2Of0f+3mhhE");
s32 attr_init(u64 *) KERNEL("F8bUHwAG284");
s32 attr_settype(u64 *, s32) KERNEL("iMp8QpE+XO4");
s32 cond_init(u64 *, u64 *, const char *) KERNEL("2Tb92quprl0");
s32 cond_wait(u64 *, u64 *) KERNEL("WKAXJ4XBPQ4");
s32 cond_timedwait(u64 *, u64 *, u64) KERNEL("BmMjYxmew1w");
s32 cond_signal(u64 *) KERNEL("kDh-NfxgMtE");
s32 cond_broadcast(u64 *) KERNEL("JGgj7Uvrl+A");
s32 cond_destroy(u64 *) KERNEL("g+PZd2hiacg");
s32 thread_create(u64 *, void *, u64 (*)(void *), void *, const char *) KERNEL("6UgtwV+0zb4");
s32 thread_join(u64, u64 *) KERNEL("onNY9Byn-W8");
#define CHECK(condition) do { if (!(condition)) __builtin_trap(); } while (0)
#define TIMED_OUT 0x8002003c
#define BUSY 0x80020010
#define THREADS 8
#define ROUNDS 3000
#define ITEMS 4000
#define SLOTS 16
#define BLOCKS 64

static u64 normal, recursive, checked, queue_lock, not_empty, not_full, heap_lock, idle;
static volatile u64 normal_count, recursive_count, checked_count, try_count, timed_count;
static u64 queue[SLOTS], head, tail, used, produced, consumed, total;
/* The free list: next[] links, owner[] says who holds a block (0 free); `inside` counts the
   threads in the critical section, which must never be more than one. */
static u32 next_free[BLOCKS], owner[BLOCKS], free_head, inside, allocations;

static u64 make(s32 type) {
  u64 attr = 0, mutex = 0;
  CHECK(attr_init(&attr) == 0);
  CHECK(attr_settype(&attr, type) == 0);
  CHECK(mutex_init(&mutex, &attr, "m") == 0);
  return mutex;
}

static void counters(void) {
  for (int i = 0; i < ROUNDS; i++) {
    CHECK(mutex_lock(&normal) == 0);
    normal_count++;
    CHECK(mutex_unlock(&normal) == 0);
    CHECK(mutex_lock(&recursive) == 0);
    CHECK(mutex_lock(&recursive) == 0);
    recursive_count++;
    CHECK(mutex_unlock(&recursive) == 0);
    CHECK(mutex_unlock(&recursive) == 0);
    CHECK(mutex_lock(&checked) == 0);
    checked_count++;
    CHECK(mutex_unlock(&checked) == 0);
    while (mutex_trylock(&normal) != 0)
      ;
    try_count++;
    CHECK(mutex_unlock(&normal) == 0);
    s32 timed;
    while ((timed = mutex_timedlock(&checked, 50)) != 0)
      CHECK(timed == TIMED_OUT);
    timed_count++;
    CHECK(mutex_unlock(&checked) == 0);
  }
}

/* A malloc-like pattern: take a block off the free list, own it, give it back. */
static void heap(u32 me) {
  for (int i = 0; i < ROUNDS; i++) {
    CHECK(mutex_lock(&heap_lock) == 0);
    CHECK(++inside == 1);
    u32 block = free_head;
    CHECK(block < BLOCKS && owner[block] == 0);
    free_head = next_free[block];
    owner[block] = me;
    allocations++;
    CHECK(--inside == 0);
    CHECK(mutex_unlock(&heap_lock) == 0);
    CHECK(owner[block] == me);
    CHECK(mutex_lock(&heap_lock) == 0);
    CHECK(++inside == 1);
    CHECK(owner[block] == me);
    owner[block] = 0;
    next_free[block] = free_head;
    free_head = block;
    CHECK(--inside == 0);
    CHECK(mutex_unlock(&heap_lock) == 0);
  }
}

static u64 producer(void) {
  for (u64 i = 1; i <= ITEMS; i++) {
    CHECK(mutex_lock(&queue_lock) == 0);
    while (used == SLOTS)
      CHECK(cond_wait(&not_full, &queue_lock) == 0);
    queue[tail] = i;
    tail = (tail + 1) % SLOTS;
    used++;
    produced++;
    CHECK(cond_signal(&not_empty) == 0);
    CHECK(mutex_unlock(&queue_lock) == 0);
  }
  return 0;
}

static u64 consumer(void) {
  for (;;) {
    CHECK(mutex_lock(&queue_lock) == 0);
    while (used == 0 && consumed < (THREADS / 2) * (u64)ITEMS)
      CHECK(cond_wait(&not_empty, &queue_lock) == 0);
    if (used == 0) {
      CHECK(mutex_unlock(&queue_lock) == 0);
      return 0;
    }
    total += queue[head];
    head = (head + 1) % SLOTS;
    used--;
    consumed++;
    /* The last item wakes every consumer still waiting, so that they finish. */
    CHECK((consumed == (THREADS / 2) * (u64)ITEMS ? cond_broadcast(&not_empty)
                                                 : cond_signal(&not_full)) == 0);
    CHECK(cond_signal(&not_full) == 0);
    CHECK(mutex_unlock(&queue_lock) == 0);
  }
}

static u64 worker(void *argument) {
  u64 me = (u64)argument;
  counters();
  heap((u32)me + 1);
  return me < THREADS / 2 ? producer() : consumer();
}

__attribute__((force_align_arg_pointer, visibility("hidden"))) void start(void) {
  normal = make(3);
  recursive = make(2);
  checked = make(1);
  CHECK(mutex_init(&queue_lock, 0, "queue") == 0);
  CHECK(cond_init(&not_empty, 0, "not empty") == 0);
  CHECK(cond_init(&not_full, 0, "not full") == 0);
  /* heap_lock and idle stay static initializers until their first use. */
  for (u32 i = 0; i < BLOCKS; i++)
    next_free[i] = i + 1;
  u64 threads[THREADS], result = 0;
  for (u64 i = 0; i < THREADS; i++)
    CHECK(thread_create(&threads[i], 0, worker, (void *)i, "worker") == 0);
  for (u64 i = 0; i < THREADS; i++)
    CHECK(thread_join(threads[i], &result) == 0);
  CHECK(normal_count == THREADS * ROUNDS && recursive_count == THREADS * ROUNDS);
  CHECK(checked_count == THREADS * ROUNDS && try_count == THREADS * ROUNDS);
  CHECK(timed_count == THREADS * ROUNDS && allocations == THREADS * ROUNDS);
  for (u32 i = 0; i < BLOCKS; i++)
    CHECK(owner[i] == 0);
  CHECK(produced == (THREADS / 2) * (u64)ITEMS && consumed == produced && used == 0);
  CHECK(total == (THREADS / 2) * (u64)ITEMS * (ITEMS + 1) / 2);
  /* A timed wait nobody signals ends in ETIMEDOUT with the mutex held again. */
  CHECK(mutex_lock(&heap_lock) == 0);
  CHECK(cond_timedwait(&idle, &heap_lock, 500) == TIMED_OUT);
  CHECK(mutex_trylock(&heap_lock) == BUSY);
  CHECK(mutex_unlock(&heap_lock) == 0);
  CHECK(mutex_destroy(&normal) == 0 && cond_destroy(&not_empty) == 0);
}
