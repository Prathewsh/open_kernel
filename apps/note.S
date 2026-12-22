.global _start
_start:
    # Read /disk/note into a buffer on this process's stack.
    sub $512, %rsp
    mov $3, %eax
    lea name(%rip), %rdi
    mov $4, %esi
    mov %rsp, %rdx
    mov $511, %r10d
    int $0x80
    test %rax, %rax
    js missing
    movb $10, (%rsp,%rax)
    lea 1(%rax), %rsi
    mov %rsp, %rdi
    jmp print
missing:
    lea hint(%rip), %rdi
    mov $(end-hint), %esi
print:
    mov $1, %eax
    int $0x80
    xor %edi, %edi
    xor %eax, %eax
    int $0x80
name: .ascii "note"
hint: .ascii "Try: write /disk/note hello\n"
end:
