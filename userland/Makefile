all:
	nasm -f bin hello_flat.asm -o hello.bin
	# ELF64 build (requires gcc/ld cross or host gcc -nostdlib -static):
	# gcc -nostdlib -static -Wl,-T,link.ld -o hello.elf hello.S
clean:
	rm -f hello.bin hello.elf
