/* One input of one case: builds the state, runs both, compares. Bit 0 of the result is a
   difference; bit 1 says only MXCSR's status flags differ (`status.rs` judges those). */

static int hex(char *why, size_t n, const char *what, int at, uint64_t lifted, uint64_t host) {
  snprintf(why, n, "%s%d lifted=%llx host=%llx rax=%llx rcx=%llx rbx=%llx mxcsr=%x", what, at,
           (unsigned long long)lifted, (unsigned long long)host,
           (unsigned long long)host_in.gpr[0], (unsigned long long)host_in.gpr[1],
           (unsigned long long)host_in.gpr[3], host_in.mxcsr);
  return 1;
}

/* Which flags the manuals leave undefined. iced knows every instruction's but a shift's, whose
   flags depend on its masked count. ~0 says the whole result is undefined. */
static uint32_t undefined_flags(const Case *k) {
  if (k->rule == SCAN && (host_out.rflags & LX_ZF)) return ~0u;
  if (k->rule != SHIFT) return k->undefined;
  int n = (k->count < 0 ? (int)(host_in.gpr[1] & 255) : k->count) & (k->width == 64 ? 63 : 31);
  if (!n) return 0;
  uint32_t flags = n == 1 ? 0 : LX_OF;
  if (k->shift == 'r') return flags;
  if (k->shift == 'd') return n > k->width ? ~0u : flags | LX_AF;
  return flags | LX_AF | (k->shift == 's' && n >= k->width ? LX_CF : 0);
}

static void prepare(const Case *k, int round) {
  uint8_t *window = end - WINDOW;
  int kind = (int)(next() % 7);
  memset(&host_in, 0, sizeof host_in);
  for (int i = 0; i < 16; i++) host_in.gpr[i] = integer();
  if (round % 4 == 1) host_in.gpr[2] = 0; /* a quotient that usually fits */
  if (round % 4 == 2) host_in.gpr[2] = (int64_t)host_in.gpr[0] < 0 ? ~0ull : 0;
  for (int i = 0; i < 16; i++) for (int j = 0; j < 32; j += 8) {
    uint64_t v = lanes(next() % 4 ? kind : (int)(next() % 7)); memcpy(host_in.ymm[i] + j, &v, 8);
  }
  for (int i = 0; i < WINDOW; i += 8) {
    uint64_t v = round % 2 && i < 960 ? (next() % 8 ? 0 : integer()) : lanes(kind);
    memcpy(window + i, &v, 8);
  }
  if (k->size == 10) { long double v = extended(); memcpy(end - 10, &v, 10); }
  host_in.gpr[4] = (uint64_t)(uintptr_t)(end - 512);
  host_in.gpr[5] = (uint64_t)(uintptr_t)(end - 448); /* `leave` */
  uint8_t *operand = end - (k->rule == BIT_STRING ? 512 : k->size);
  if (k->size || k->base == 4) host_in.gpr[k->base] = (uint64_t)(uintptr_t)(k->size ? operand : end - 512);
  if (round % 5 == 3 && k->size) { /* cmpxchg's equal case */
    memcpy(&host_in.gpr[0], operand, k->size < 8 ? k->size : 8);
    if (k->size == 16) memcpy(&host_in.gpr[2], operand + 8, 8);
    if (k->base == 0) host_in.gpr[0] = (uint64_t)(uintptr_t)operand;
  }
  if (k->rule == BIT_STRING) host_in.gpr[k->index] = (uint64_t)((int64_t)(next() % 2048) - 1024);
  if (k->rule == STRINGS) {
    host_in.gpr[6] = (uint64_t)(uintptr_t)(end - 400);
    host_in.gpr[7] = round % 4 ? (uint64_t)(uintptr_t)(end - 300) : host_in.gpr[6] + next() % 16;
    host_in.gpr[1] = next() % 6;
  }
  host_in.rflags = 0x202 | (next() & FLAGS); /* a program always sees IF set */
  if (k->rule == POPF) for (int i = 0; i < WINDOW; i += 8) {
    uint64_t v = (next() & FLAGS) | 2; memcpy(window + i, &v, 8);
  }
  /* Rounding in all four modes, the flush-to-zero setting games use, either half of it alone,
     and flags that are already set. */
  host_in.mxcsr = 0x1f80 | (round % 3 ? 0 : (uint32_t)(next() & 0x6000)) | (round % 5 == 4 ? 0x8040 : 0);
  if (round % 5 == 2) host_in.mxcsr |= (uint32_t)(next() & 0x807f);
  if (k->rule == MXCSR) { uint32_t v = 0x1f80 | (next() & 0xe07f); memcpy(end - 4, &v, 4); }
  uint16_t control = round % 3 ? 0x37f : (uint16_t)(0x37f | (next() & 0xc00)), status = 4 << 11;
  uint32_t fx_mxcsr = 0x1f80;
  memcpy(host_in.fx, &control, 2); memcpy(host_in.fx + 2, &status, 2);
  host_in.fx[4] = 0xf0; /* ST0..ST3, physical registers 4..7, are in use */
  memcpy(host_in.fx + 24, &fx_mxcsr, 4);
  if (k->rule == X87) for (int i = 0; i < 4; i++) {
    long double v = extended(); memcpy(host_in.fx + 32 + i * 16, &v, 10);
  }
}

static void load_lifted(Cpu *c) {
  memset(c, 0, sizeof *c);
  memcpy(c->gpr, host_in.gpr, sizeof c->gpr); memcpy(c->ymm, host_in.ymm, sizeof host_in.ymm);
  c->rflags = host_in.rflags; c->mxcsr = host_in.mxcsr;
  c->memory_size = (uint64_t)(uintptr_t)end;
  memcpy(&c->x87.control, host_in.fx, 2); memcpy(&c->x87.status, host_in.fx + 2, 2);
  c->x87.tag = 0x00ff;
  for (int i = 0; i < 8; i++) memcpy(&c->x87.registers[(4 + i) & 7], host_in.fx + 32 + i * 16, 10);
}

static int compare_x87(const Cpu *c, char *why, size_t n) {
  uint16_t status; memcpy(&status, host_out.fx + 2, 2);
  int top = status >> 11 & 7;
  if (top != (c->x87.status >> 11 & 7)) return hex(why, n, "x87 top", 0, c->x87.status, status);
  if ((c->x87.status ^ status) & 0x4500) return hex(why, n, "x87 C0 C2 C3", 0, c->x87.status, status);
  if (memcmp(&c->x87.control, host_out.fx, 2))
    return hex(why, n, "x87 control", 0, c->x87.control, host_out.fx[0] | host_out.fx[1] << 8);
  for (int slot = 0; slot < 8; slot++) {
    int used = host_out.fx[4] >> slot & 1, lifted_used = (c->x87.tag >> (slot * 2) & 3) != 3;
    if (used != lifted_used) return hex(why, n, "x87 tag", slot, lifted_used, used);
    if (!used) continue;
    const uint8_t *host = host_out.fx + 32 + ((slot - top) & 7) * 16;
    uint64_t a = c->x87.registers[slot].significand, b; memcpy(&b, host, 8);
    if (a != b) return hex(why, n, "x87 register", slot, a, b);
    uint16_t e; memcpy(&e, host + 8, 2);
    if (e != c->x87.registers[slot].exponent_sign)
      return hex(why, n, "x87 exponent", slot, c->x87.registers[slot].exponent_sign, e);
  }
  return 0;
}

static int run_round(const Case *k, int round, char *why, size_t n) {
  static uint8_t before[WINDOW], host_memory[WINDOW];
  static Cpu c;
  uint8_t *window = end - WINDOW;
  prepare(k, round);
  memcpy(before, window, WINDOW);
  memset(&fault, 0, sizeof fault);
  host_code = k->address;
  host_run();
  memcpy(host_memory, window, WINDOW);
  memcpy(window, before, WINDOW);
  load_lifted(&c);
  lifted_end = k->address + k->length;
  lx_guest_call(&c, k->lifted);
  if (fault.hit) {
    if (fault.rip != k->address) return hex(why, n, "host fault elsewhere", 0, 0, fault.rip);
    /* `pop [rsp]` moves rsp to the guard page first: the lifted code stops at its bad access. */
    if (fault.kind == EXCEPTION_ACCESS_VIOLATION && c.halted && c.unsupported_class == 5) return 0;
    if (!c.halted || c.unsupported_address != k->address || c.rip != k->address)
      return hex(why, n, "host fault, lifted ran on", 0, c.halted, fault.kind);
    for (int i = 0; i < 16; i++) if (c.gpr[i] != host_out.gpr[i])
      return hex(why, n, "at the fault r", i, c.gpr[i], host_out.gpr[i]);
    return 0;
  }
  if (c.halted) return hex(why, n, "lifted stopped, class ", (int)c.unsupported_class,
                           c.unsupported_address - (uint64_t)(uintptr_t)end, 0);
  uint32_t undefined = undefined_flags(k);
  if (undefined == ~0u) return 0;
  for (int i = 0; i < 16; i++) if (c.gpr[i] != host_out.gpr[i])
    return hex(why, n, "r", i, c.gpr[i], host_out.gpr[i]);
  uint64_t flags = FLAGS & ~(uint64_t)undefined;
  if ((c.rflags ^ host_out.rflags) & flags)
    return hex(why, n, "flags", 0, c.rflags & flags, host_out.rflags & flags);
  for (int i = 0; i < 16; i++) for (int j = 0; j < 32; j += 4) {
    uint32_t a, b; memcpy(&a, c.ymm[i].bytes + j, 4); memcpy(&b, host_out.ymm[i] + j, 4);
    /* The order a dot product adds in is the CPU's own, and so is which of its NaNs is left. */
    if (k->rule == DOT && (a & INT32_MAX) > 0x7f800000 && (b & INT32_MAX) > 0x7f800000) continue;
    if (a != b && !(i == k->skip_register && j < k->skip_bytes))
      return hex(why, n, "ymm", i * 100 + j / 4, a, b);
  }
  for (int i = 0; i < WINDOW; i += 4) if (memcmp(window + i, host_memory + i, 4)) {
    uint32_t a, b; memcpy(&a, window + i, 4); memcpy(&b, host_memory + i, 4);
    return hex(why, n, "memory at -", WINDOW - i, a, b);
  }
  if (k->rule == X87 && compare_x87(&c, why, n)) return 1;
  if ((c.mxcsr ^ host_out.mxcsr) & ~0x3fu) return hex(why, n, "mxcsr", 0, c.mxcsr, host_out.mxcsr);
  return c.mxcsr != host_out.mxcsr ? 2 * hex(why, n, "mxcsr flags", 0, c.mxcsr, host_out.mxcsr) : 0;
}
