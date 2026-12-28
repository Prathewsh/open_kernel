.global _start
_start:
    # A user read of the kernel image must fault.
    mov 0x200000, %rax
    mov $1, %edi
    xor %eax, %eax
    int $0x80
