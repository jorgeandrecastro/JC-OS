## 🐛 Troubleshooting

### QEMU not found
```bash
# Check installation
which qemu-system-x86_64

# Install if needed
sudo apt install qemu-system-x86  # Debian/Ubuntu
```

### "target not found" compilation error
```bash
# Add x86_64-unknown-none target
rustup target add x86_64-unknown-none
```

### No VGA output
Verify VGA graphics mode is enabled in QEMU with `-vga std`.

### No serial output
Use `-serial stdio` parameter to redirect COM1 to the terminal.

### Heap allocation failed
Ensure enough physical memory is available (QEMU default: 128MiB).
Increase with: `-m 256M`

### Keyboard not responding
Check AZERTY layout mapping or try with US QWERTY layout.

### File system commands not working
Ensure RAMFS is initialized: check boot log for "[FS] RAM File System initialized"

### RTC time showing incorrect values
- Verify RTC is properly initialized in QEMU
- Check CMOS battery status (virtual in QEMU)
- Ensure BCD conversion is working correctly

### Authentication login fails
- Verify credentials: username "andre", password "admin123"
- Check that AUTH system initialized in boot log
- Ensure passwords are case-sensitive for username matching
- Try resetting credentials if persistent storage available

### Async tasks not running
Verify executor is initialized and run() is called in main loop

### Bootloader build fails: "Error loading target specification"
`cargo bootimage` fails with `trailing comma at line 22` (bootloader 0.9.35) or `Field target-pointer-width ... is required` (0.9.33) on `nightly-2023-08-01`. Pin the bootloader to the version declared in `Cargo.toml`:
```bash
cargo update -p bootloader --precise 0.9.23
cargo bootimage
```
The image is then created in `target/x86_64-jc-os/debug/bootimage-jc-os.bin` (debug build).

### Page fault when typing `run` (Ring 3)
`[EXCEPTION] PAGE FAULT ... PROTECTION_VIOLATION | USER_MODE | INSTRUCTION_FETCH` means a code page is not user-accessible. The `run` command (admin only) now unlocks 32 pages before and after the entry point (see `src/shell.rs`).

## � Bug Fixes & Critical Corrections

### Double Fault Prevention (v0.4.1)

**Issue**: CPU triggering double faults during exception handling

**Root Cause**: 
- Page table entry access without presence validation
- Missing exception handlers in IDT  
- Cascading page faults during exception handling

**Solutions Implemented**:
1. **Safe Page Table Access**: Added `PageTableFlags::PRESENT` checks before dereferencing frames
2. **Comprehensive Exception Handlers**:
   - Page Fault Handler - Logs faulting address with detailed error info
   - General Protection Fault Handler - CPU violation reporting
   - Invalid Opcode Handler - Instruction error capture
   - Breakpoint Handler - Debug support
3. **IST Stack for Double Faults** - Dedicated stack prevents recursive failures
4. **Graceful Error Handling** - Returns `false` instead of panicking on mapping failures

### Syscall Implementation & Argument Passing (v0.4.1)

**Issue**: Garbled arguments when transitioning to user mode syscalls

**Root Causes**:
1. Syscall entry point not rearranging arguments per System V AMD64 ABI
2. GS_BASE register not initialized for user-accessible kernel data
3. IA32_KERNEL_GS_BASE MSR pointing to undefined memory
4. Incorrect iretq stack frame order for Ring 3 transition

**Solutions Implemented**:
1. **Argument Remapping** (`src/syscalls.rs` lines 23-25):
   ```asm
   mov rdx, rsi          # arg2 (was in rsi)
   mov rsi, rdi          # arg1 (was in rdi)  
   mov rdi, rax          # ID (was in rax)
   ```

2. **Dual GS_BASE Initialization**:
   - GS_BASE → User mode kernel data access
   - IA32_KERNEL_GS_BASE MSR → Kernel mode mirror
   - Both point to KERNEL_DATA structure (16 bytes)

3. **User-Accessible Memory Marking**:
   - `make_gs_accessible_from_user()` calls `force_user_access()`
   - Ensures syscall handler can write to gs:[0x00] and gs:[0x08]
   - Called after memory initialization completes

4. **Corrected iretq Stack Frame**:
   - Proper ordering: SS → RSP → RFLAGS → CS → RIP
   - IF bit set to enable interrupts in user mode
   - Correct privilege level transition (Ring 0 → Ring 3)

### Memory Protection Fixes (v0.4.1)

**Issue**: User programs accessing unmapped kernel memory causing page faults

**Solutions**:
1. **Multi-Page Unlocking**: Unlock 64 pages (32 before and 32 after the entry point) for .text and .rodata. `sys_print`/`sys_exit` can be located *before* `user_test_program`; unlocking only the pages after it caused a `PROTECTION_VIOLATION | USER_MODE | INSTRUCTION_FETCH` page fault when running `run`.
2. **Stack Protection**: Unlock full 16KB user stack (4-5 pages)
3. **Bounds Checking**: Validate pages exist before attempting access
4. **Return Status**: `force_user_access()` returns `bool` for success/failure
5. **Graceful Degradation**: Continue on partial failures, report to shell

- [ ] **File Permissions** - Permission enforcement per UID
