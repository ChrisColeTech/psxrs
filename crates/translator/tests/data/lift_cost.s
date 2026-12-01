# The guest workload of lift_cost.rs. Each function starts on the next multiple of 256 bytes, and
# int3 fills the rest. rdi is a 4 KiB buffer, rsi the number of rounds; a round walks the buffer.
# clang --target=x86_64-linux-gnu -c lift_cost.s -o lift_cost.o; llvm-objcopy -O binary -j .text lift_cost.o lift_cost.bin
.intel_syntax noprefix
.text
# integer: registers only
1:  mov eax, 1
    mov edx, 7
2:  lea rcx, [rax+rdx*4+3]
    imul rcx, rdx
    mov r8, rcx
    shr r8, 13
    xor rcx, r8
    sar rdx, 1
    add rdx, rcx
    adc rax, 5
    rol rax, 7
    cmp rax, rdx
    jl 3f
    sub rax, rdx
3:  test cl, 1
    cmovne rax, rcx
    dec rsi
    jne 2b
    ret
.balign 256, 0xcc
# memory: loads, stores, updates and the stack
1:  xor ecx, ecx
2:  mov rax, [rdi+rcx]
    add eax, [rdi+rcx+8]
    push rax
    mov [rdi+rcx+16], rax
    movzx edx, byte ptr [rdi+rcx+5]
    add word ptr [rdi+rcx+24], dx
    pop r8
    inc dword ptr [rdi+rcx+32]
    mov [rdi+rcx+40], r8b
    add rcx, 64
    cmp rcx, 3968
    jb 2b
    dec rsi
    jne 1b
    ret
.balign 256, 0xcc
# string: rep movsq and rep stosd
1:  mov r8, rdi
    mov r9, rsi
2:  cld
    mov rsi, r8
    lea rdi, [r8+2048]
    mov ecx, 128
    rep movsq
    lea rdi, [r8+1024]
    mov ecx, 64
    rep stosd
    dec r9
    jne 2b
    ret
.balign 256, 0xcc
# scalar floating point
1:  xor ecx, ecx
2:  movss xmm0, [rdi+rcx]
    mulss xmm0, [rdi+rcx+4]
    addss xmm0, [rdi+rcx+8]
    movss [rdi+rcx+12], xmm0
    cvtss2sd xmm1, xmm0
    addsd xmm1, [rdi+rcx+16]
    ucomisd xmm1, xmm2
    jbe 3f
    movsd [rdi+rcx+24], xmm1
3:  add rcx, 32
    cmp rcx, 4032
    jb 2b
    dec rsi
    jne 1b
    ret
.balign 256, 0xcc
# legacy vectors
1:  xor ecx, ecx
2:  movups xmm0, [rdi+rcx]
    movaps xmm1, [rdi+rcx+16]
    mulps xmm0, xmm1
    shufps xmm1, xmm0, 0x1b
    addps xmm0, xmm1
    movaps [rdi+rcx+32], xmm0
    paddd xmm1, [rdi+rcx+48]
    movdqu [rdi+rcx+48], xmm1
    add rcx, 64
    cmp rcx, 3968
    jb 2b
    dec rsi
    jne 1b
    ret
.balign 256, 0xcc
# 256-bit vectors and FMA
1:  xor ecx, ecx
2:  vmovups ymm0, [rdi+rcx]
    vmulps ymm1, ymm0, [rdi+rcx+32]
    vfmadd213ps ymm0, ymm1, [rdi+rcx+64]
    vfmadd231ss xmm2, xmm1, [rdi+rcx+96]
    vmovups [rdi+rcx+32], ymm0
    vbroadcastss ymm3, [rdi+rcx+4]
    vaddps ymm3, ymm3, ymm1
    vmovaps [rdi+rcx+64], ymm3
    add rcx, 128
    cmp rcx, 3840
    jb 2b
    dec rsi
    jne 1b
    ret
.balign 256, 0xcc
# x87
1:  xor ecx, ecx
2:  fld dword ptr [rdi+rcx]
    fmul dword ptr [rdi+rcx+4]
    fadd qword ptr [rdi+rcx+8]
    fstp qword ptr [rdi+rcx+16]
    add rcx, 64
    cmp rcx, 3968
    jb 2b
    dec rsi
    jne 1b
    ret
.balign 256, 0xcc
# locked updates
1:  mov ecx, 1
    lock inc dword ptr [rdi]
    lock xadd qword ptr [rdi+8], rcx
    mov eax, [rdi+16]
    lea edx, [rax+1]
    lock cmpxchg dword ptr [rdi+16], edx
    xchg [rdi+24], rcx
    dec rsi
    jne 1b
    ret
.balign 256, 0xcc
# calls: the next function
1:  call 1f
    dec rsi
    jne 1b
    ret
.balign 256, 0xcc
1:  push rbp
    mov rbp, rsp
    mov eax, [rdi]
    add eax, 3
    mov [rdi], eax
    pop rbp
    ret
