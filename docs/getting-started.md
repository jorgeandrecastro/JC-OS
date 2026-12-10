## 🚀 Installation and Compilation

### Prerequisites

```bash
# Rust nightly with bare-metal target
rustup target add x86_64-unknown-none

# Bootable image creation tool
cargo install bootimage

# Required LLVM components
rustup component add llvm-tools-preview

# QEMU emulator
# Ubuntu/Debian: sudo apt install qemu-system-x86
# Arch: sudo pacman -S qemu
# macOS: brew install qemu
```

### Compilation and Execution

```bash
# Build bootable image (pinned toolchain)
rustup toolchain install nightly-2023-08-01 --component rust-src --component llvm-tools-preview
cargo install bootimage --version 0.10.3 --locked
cargo +nightly-2023-08-01 bootimage

# Run
qemu-system-x86_64 -drive format=raw,file=target/x86_64-jc-os/debug/bootimage-jc-os.bin -serial stdio
```

For binary upload over serial:
```bash
qemu-system-x86_64 -drive format=raw,file=target/x86_64-jc-os/debug/bootimage-jc-os.bin \
  -serial tcp:127.0.0.1:4444,server,nowait
```

Then in JC-OS: `loadbin demo_file.bin 152`, host: `python3 tools/loadbin.py userland/demo_file.bin --port 4444`, JC-OS: `run demo_file.bin`.

## 🔐 Login Credentials

By default, JC-OS v0.4 includes a secure login system:

```
Username: andre
Password: admin123
Role: Admin
UID: 0
```

**Note**: The first time you run JC-OS v0.4, you will be presented with a login screen. Use the default credentials above to access the shell. Administrators can create new users using the `useradd` command.


## 📦 Cargo Dependencies

| Crate | Version | Usage |
|-------|---------|-------|
| `bootloader` | 0.9.23 | Kernel bootstrapping + memory map |
| `x86_64` | 0.14 | x86_64 CPU structures + paging |
| `spin` | 0.9 | Lock-free synchronization |
| `pc-keyboard` | 0.7.0 | PS/2 scancode parsing |
| `pic8259` | 0.10.1 | 8259 PIC controller |
| `uart_16550` | 0.2.0 | COM1 serial port |
| `lazy_static` | 1.4.0 | Deferred static initialization |
| `volatile` | 0.2.6 | VGA volatile memory access |
| `linked_list_allocator` | 0.10 | Heap allocation algorithm |
| `crossbeam-queue` | 0.3.12 | Lock-free queue for task scheduling |
| `alloc` | - | Dynamic memory allocation |
