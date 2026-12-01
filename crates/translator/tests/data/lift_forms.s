# One instruction a loop, for lift_cost.rs: the lowerings W-LIFT3 and W-LIFT4 changed. Built and
# laid out like lift_cost.s. lift_forms.c names the functions in this order.
.intel_syntax noprefix
.text
# The integer result goes back into the sources, so the work cannot leave the loop.
.macro integer instruction:vararg
9:  \instruction
    add rcx, rax
    dec rsi
    jne 9b
    ret
    .balign 256, 0xcc
.endm
.macro plain instruction:vararg
9:  \instruction
    dec rsi
    jne 9b
    ret
    .balign 256, 0xcc
.endm
integer sar rax, cl
integer shl eax, 3
integer shr ax, cl
integer rol eax, 5
integer shld rax, rcx, 7
integer adc rax, rcx
integer sbb eax, ecx
integer neg rax
integer tzcnt eax, ecx
integer lzcnt rax, rcx
integer popcnt eax, ecx
integer andn eax, ecx, eax
integer bextr eax, ecx, edx
plain bts dword ptr [rdi], ecx
integer cvttss2si eax, dword ptr [rdi]
integer pextrd eax, xmm1, 2
plain cvtsi2ss xmm1, dword ptr [rdi]
plain cvtdq2ps xmm1, xmmword ptr [rdi]
plain vcvtph2ps xmm1, qword ptr [rdi]
plain ucomiss xmm1, dword ptr [rdi]
plain roundss xmm1, dword ptr [rdi], 1
plain roundps xmm1, xmmword ptr [rdi], 3
plain rcpss xmm1, dword ptr [rdi]
plain shufpd xmm1, xmmword ptr [rdi], 1
plain pinsrd xmm1, dword ptr [rdi], 1
plain pshufd xmm1, xmm1, 0x1b
plain haddps xmm1, xmmword ptr [rdi]
plain dpps xmm1, xmmword ptr [rdi], 0x7f
plain blendps xmm1, xmmword ptr [rdi], 5
plain psubusb xmm1, xmmword ptr [rdi]
plain vextractf128 xmm1, ymm1, 1
plain vinsertf128 ymm1, ymm1, xmmword ptr [rdi], 1
plain vbroadcastsd ymm1, qword ptr [rdi]
plain vpmaskmovd ymmword ptr [rdi], ymm1, ymm0
plain vpmaskmovd ymm1, ymm0, ymmword ptr [rdi]
plain vfmadd213ss xmm1, xmm0, dword ptr [rdi]
plain vfmadd231ps ymm1, ymm0, ymmword ptr [rdi]
plain fxch st(1)
plain frndint
plain fsqrt
plain fadd st(0), st(1)
plain fadd dword ptr [rdi]
plain fst dword ptr [rdi]
plain fist dword ptr [rdi]
plain lock inc dword ptr [rdi]
plain lock xadd dword ptr [rdi], eax
plain lock cmpxchg qword ptr [rdi], rcx
plain xchg dword ptr [rdi], eax
plain lock cmpxchg16b xmmword ptr [rdi]
plain pause
