; flat binary loaded at 0x40000000
BITS 64
ORG 0x40000000
start:
    mov rax, 1          ; write
    mov rdi, 1
    lea rsi, [rel msg]
    mov rdx, msg_end - msg
    syscall

    mov rax, 0          ; exit
    xor rdi, rdi
    syscall

msg: db "Hello from flat userland!", 10
msg_end:
