.intel_syntax noprefix
.global _start
.section .text
_start:
    # write(1, msg, len)
    mov rax, 1
    mov rdi, 1
    lea rsi, [rip + msg]
    mov rdx, msg_end - msg
    syscall

    # exit(0)
    mov rax, 0
    xor rdi, rdi
    syscall

.section .rodata
msg:
    .ascii "Hello from ELF userland!\n"
msg_end:
