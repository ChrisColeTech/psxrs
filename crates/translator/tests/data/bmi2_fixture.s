# The code of `tests/executed_bmi2.rs`, assembled into `bmi2_fixture.bin` with llvm-mingw's
# clang (`clang -c -target x86_64-w64-mingw32 -mbmi2 -madx -mclzero -mclwb -mclflushopt
# -mprfchw`) and the `.text` bytes taken from `llvm-objdump -d`. rsi = the data base: rax, rbx,
# rdx, rcx are loaded from [rsi..rsi+0x20), a double sits at [rsi+0x20] and an integer at
# [rsi+0x28]; results are stored from [rsi+0x40] on. The harness runs the same bytes on the host.
.intel_syntax noprefix
mov rax,[rsi]
mov rbx,[rsi+8]
mov rdx,[rsi+0x10]
mov rcx,[rsi+0x18]
mulx r8,r9,rbx
mov [rsi+0x40],r8
mov [rsi+0x48],r9
mulx r8d,r9d,dword ptr [rsi+8]
mov [rsi+0x50],r8
mov [rsi+0x58],r9
mulx r10,r10,rax
mov [rsi+0x60],r10
rorx r8,rax,13
mov [rsi+0x68],r8
rorx r8d,dword ptr [rsi],0
mov [rsi+0x70],r8
rorx r8d,eax,31
mov [rsi+0x78],r8
shlx r8,rax,rcx
mov [rsi+0x80],r8
shrx r8,rax,rcx
mov [rsi+0x88],r8
sarx r8,rax,rcx
mov [rsi+0x90],r8
shlx r8d,eax,ecx
mov [rsi+0x98],r8
shrx r8d,dword ptr [rsi],ecx
mov [rsi+0xa0],r8
sarx r8d,eax,ecx
mov [rsi+0xa8],r8
bzhi r8,rax,rcx
mov [rsi+0xb0],r8
pushfq
pop r9
mov [rsi+0xb8],r9
bzhi r8d,eax,ecx
mov [rsi+0xc0],r8
pushfq
pop r9
mov [rsi+0xc8],r9
pext r8,rax,rbx
mov [rsi+0xd0],r8
pdep r8,rax,rbx
mov [rsi+0xd8],r8
pext r8d,eax,dword ptr [rsi+8]
mov [rsi+0xe0],r8
pdep r8d,eax,ebx
mov [rsi+0xe8],r8
mov r10,rax
add r10,rbx
mov r11,rdx
adcx r11,rbx
mov [rsi+0xf0],r11
adox r11,rax
mov [rsi+0xf8],r11
pushfq
pop r9
mov [rsi+0x100],r9
mov r11d,edx
adcx r11d,dword ptr [rsi+8]
mov [rsi+0x108],r11
adox r11d,eax
mov [rsi+0x110],r11
pushfq
pop r9
mov [rsi+0x118],r9
lea rax,[rsi+0x1a5]
clzero
prefetchw [rsi]
prefetcht1 [rsi]
clflush [rsi]
clwb [rsi]
fld qword ptr [rsi+0x20]
ficom dword ptr [rsi+0x28]
fnstsw ax
mov [rsi+0x120],rax
ficomp word ptr [rsi+0x28]
fnstsw ax
mov [rsi+0x128],rax
fld1
ffree st(0)
fnstenv [rsi+0x130]
ret
