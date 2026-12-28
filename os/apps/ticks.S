.global _start
_start:
    mov $2, %eax
    int $0x80
    mov %rsp, %rdi
    dec %rdi
    movb $10, (%rdi)
    mov $10, %ecx
1:
    xor %edx, %edx
    div %rcx
    add $48, %dl
    dec %rdi
    mov %dl, (%rdi)
    test %rax, %rax
    jne 1b
    mov %rsp, %rsi
    sub %rdi, %rsi
    mov $1, %eax
    int $0x80
    xor %edi, %edi
    xor %eax, %eax
    int $0x80
