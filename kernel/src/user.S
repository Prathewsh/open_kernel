// Single foreground process. Save the kernel's SysV continuation before
// switching address spaces. All other kernel tasks remain on their own CR3.
.bss
.balign 8
saved_rsp: .quad 0
.text
.global enter_user
enter_user:
    push rbp
    push rbx
    push r12
    push r13
    push r14
    push r15
    mov rax, cr3
    push rax
    mov [rip + saved_rsp], rsp
    mov cr3, rdi
    push 0x1b
    push rdx
    push 0x202
    push 0x23
    push rsi
    mov ax, 0x1b
    mov ds, ax
    mov es, ax
    xor eax, eax
    xor ebx, ebx
    mov rdi, rcx
    xor ecx, ecx
    xor edx, edx
    xor esi, esi
    xor ebp, ebp
    xor r8d, r8d
    xor r9d, r9d
    xor r10d, r10d
    xor r11d, r11d
    xor r12d, r12d
    xor r13d, r13d
    xor r14d, r14d
    xor r15d, r15d
    iretq

.global syscall_gate
syscall_gate:
    cld
    test rax, rax
    jz leave_user
    // Hardware pushed five words on the aligned TSS stack. Save the
    // caller-saved registers and align RSP before calling Rust.
    push rcx
    push rdx
    push rdi
    push rsi
    push r8
    push r9
    push r10
    push r11
    push rax
    mov r8, r10
    mov rcx, rdx
    mov rdx, rsi
    mov rsi, rdi
    mov rdi, rax
    call user_service
    add rsp, 8
    pop r11
    pop r10
    pop r9
    pop r8
    pop rsi
    pop rdi
    pop rdx
    pop rcx
    iretq

.global leave_user
leave_user:
    cli
    cld
    mov rsp, [rip + saved_rsp]
    pop rax
    mov cr3, rax
    mov ax, 0x10
    mov ss, ax
    mov ds, ax
    mov es, ax
    mov rax, rdi
    pop r15
    pop r14
    pop r13
    pop r12
    pop rbx
    pop rbp
    ret
