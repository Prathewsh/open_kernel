.global _start
_start:
    mov $1, %eax
    lea message(%rip), %rdi
    mov $(end-message), %esi
    int $0x80
    xor %edi, %edi
    xor %eax, %eax
    int $0x80
message: .ascii "Hello from ring 3!\n"
end:
