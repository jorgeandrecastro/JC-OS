## 🔧 Detailed Components

### 1. GDT (`src/gdt.rs`)
**Role**: CPU memory segmentation configuration

```
• Kernel Code Segment (64-bit execution)
• TSS (Task State Segment) for:
  - Double Fault Handler stack
  - IST Index 0: 5 stack pages (20KB)
```

### 2. IDT (`src/interrupts.rs`)
**Role**: Routes interrupts to appropriate handlers

```
Configured Vectors:
• Double Fault (CPU Exception) → Isolated stack
• Timer (IRQ0)    → Basic handler (for future scheduling)
• Keyboard (IRQ1) → Keyboard driver

PIC Configuration:
• Master: Timer + Keyboard enabled (0xF8)
• Slave:  All disabled (0xFF)
```

### 3. Memory Management (`src/memory.rs`)
**Role**: Paging and physical memory allocation

```
Features:
• 4-Level Paging (PML4 → PDP → PD → PT)
• CR3 register read for active page table
• OffsetPageTable for higher-half mapping
• BootInfoFrameAllocator uses UEFI memory map

Memory Map Parsing:
• Iterates through bootloader memory regions
• Filters for Usable memory type
• Allocates 4KiB frames for page mapping
• Tracks next available frame index
```

**Memory Map Entry Example:**
```
Region types:
• Usable RAM          → Can be allocated
• Reserved            → Not available
• ACPI Reclaimable    → Can be used after ACPI
• EFI Runtime         → Reserved for firmware
```

### 4. Heap Allocator (`src/allocator.rs`)
**Role**: Dynamic memory allocation for kernel

```
Configuration:
• Heap Start:  0x4444_4444_0000 (virtual)
• Heap Size:   100 KiB
• Allocator:   linked_list_allocator::LockedHeap
• Page Flags:  PRESENT | WRITABLE

Initialization:
• Maps 25 pages (25 × 4KiB = 100 KiB)
• Initializes LockedHeap with start pointer
• Provides heap_start() and heap_size() queries
• Returns Result<(), ()> for error handling

Memory Statistics (displayed at boot):
• Heap Start : 0x444444440000
• Heap Size  : 100 KB
• Status     : DYNAMIC ALLOCATION OK
```

### 5. Hierarchical RAM File System (`src/fs.rs`)
**Role**: Hierarchical in-memory file storage with directories and permissions

```
Structure:
• Inode: uid, permissions, node_type (File/Directory)
• File: inode + data (Vec<u8>)
• Directory: inode + entries (BTreeMap<String, FsNode>)
• RamFileSystem: root Directory + cwd (current working directory)
• Global instance protected by Mutex

FsNode Enum:
• File(File) - Regular file with content
• Directory(Directory) - Container for other nodes

Features:
• Hierarchical Structure:
  - Root directory "/" as entry point
  - Current Working Directory (CWD) navigation
  - open(path) / cd - Navigate to directory
  - look() / ls - List current directory contents
  - room(name, uid) / mkdir - Create new directory

• File Operations:
  - write_file(name, content, uid) - Create/overwrite with UID tracking
  - read_file(name) - Read file as String (returns Option)
  - remove_file(name) - Delete file/directory (returns bool)
  - get_stats() - Returns (file_count, total_bytes)

• Path Navigation:
  - "/" - Return to root
  - ".." - Go up one level
  - name - Enter subdirectory

• Security:
  - UID tracking for file ownership
  - Permission flags (0o644 for files, 0o755 for directories)
  - Home directory auto-creation for new users

Storage:
• In-memory only (volatile)
• Unicode support via UTF-8 lossless conversion
• No persistence (data lost on reboot)
```

### 6. User Authentication & Management (`src/auth.rs`)
**Role**: User management, authentication, and access control

```
Structure:
• Role Enum: Admin, Standard
• User: username, password_hash, role, uid
• AuthManager: users Vec, current_user Option, next_uid u32

Features:
• login(username, password) -> bool
  - Authenticates user credentials
  - Case-insensitive username matching
  - Returns true on successful authentication
  - Sets current_user session

• logout()
  - Clears current user session
  - Sets current_user to None

• add_user(username, password) -> Result<u32, &str>
  - Creates new user with Standard role
  - Assigns unique UID (starting from 1000)
  - Prevents duplicate usernames
  - Returns new UID on success

• delete_user(username) -> Result<(), &str>
  - Removes user from system
  - Protects primary admin account
  - Prevents deleting current user
  - Returns error if user not found

• get_current_username() -> String
  - Returns current username or "Guest" if not logged in

• get_current_uid() -> u32
  - Returns current user's UID
  - Returns 1000 for Guest

• Role-based access control
  - Admin: Full system access, user management
  - Standard: Limited permissions

Default User:
• Username: "andre"
• Password: "admin123"
• Role: Admin
• UID: 0

Security Features:
• Password masking during input
• Session management
• Credential validation
• Case-insensitive username matching
• Admin-only user management operations

Lazy Static Initialization:
• AUTH: Mutex<AuthManager> for thread-safe access
• Automatically initialized at kernel startup
```

### 7. Real-Time Clock (`src/drivers/rtc.rs`)
**Role**: CMOS RTC access for time keeping with automatic timezone

```
Hardware Interface:
• Address Port: 0x70 (write register index)
• Data Port: 0x71 (read/write data)
• BCD Format: Binary Coded Decimal

RtcTime Structure:
• seconds: u8 (0-59)
• minutes: u8 (0-59)
• hours: u8 (0-23)

Functions:
• read_rtc_register(reg: u8) -> u8
  - Writes register index to port 0x70
  - Reads data from port 0x71
  - Returns raw BCD value

• get_time() -> RtcTime
  - Reads registers 0x00 (seconds), 0x02 (minutes), 0x04 (hours)
  - Reads date registers 0x07 (day), 0x08 (month), 0x09 (year)
  - Converts BCD to decimal
  - Applies timezone adjustment (France UTC+1/+2)
  - Returns RtcTime struct with corrected time

BCD Conversion:
• BCD = (value & 0x0F) + ((value / 16) * 10)
• Extracts low nibble and high nibble
• Combines for correct decimal value

Timezone Support:
• Automatic adjustment for France timezone
• Summer time (DST): UTC+2 (March-October)
• Winter time: UTC+1 (November-February)
• DST calculated using European rules (last Sunday of March/October)

Features:
• Battery-backed time keeping (independent of power)
• Standard CMOS RTC chip compatible
• 24-hour format support
• No interrupts required for reading
• Real-time clock display in shell (updated every second)
```

### 8. PS/2 Mouse Driver (`src/drivers/mouse.rs`)
**Role**: PS/2 mouse input handling for cursor tracking

```
Hardware Interface:
• Command Port: 0x64 (PS/2 controller)
• Data Port: 0x60 (keyboard/mouse data)
• Auxiliary Port: Enabled via command 0xA8

MouseState Structure:
• phase: u8 - Packet decoding phase (0-2)
• buffer: [u8; 3] - Raw packet data
• x, y: i32 - Current cursor position
• old_x, old_y: i32 - Previous position for rendering

Packet Protocol (3 bytes):
• Byte 0: Flags (bit 0=Left, 1=Right, 2=Middle, 3=Always 1, 4=X sign, 5=Y sign, 6=X overflow, 7=Y overflow)
• Byte 1: X movement delta (signed)
• Byte 2: Y movement delta (signed)

Functions:
• init() - Initialize mouse controller
  - Enables auxiliary port
  - Configures interrupt enable
  - Sets bit default mouse parameters
  - Enables data reporting

• add_mouse_data(data: u8) - Process incoming mouse data
  - Phase-based packet decoding
  - Movement delta calculation with sign extension
  - Position clamping to screen bounds (0-79 for X, 0-24 for Y)
  - Cursor rendering

• draw_cursor(x, y, old_x, old_y) - Render mouse cursor
  - Tracks cursor position changes
  - Prepares for visual cursor display

Features:
• 3-byte packet protocol standard
• Movement delta with sign extension
• Screen boundary clamping
• Button state tracking (left, right, middle)
• Real-time position updates
• Auxiliary port communication
• Data reporting enable/disable

Status:
• Driver initialized and functional
• Cursor position tracking implemented
• Visual cursor rendering prepared
```

### 9. Task Management (`src/task.rs`)
**Role**: Async task structures and cooperative multitasking

```
TaskId:
• Atomic u64 counter for unique identification
• Thread-safe ID generation
• Implements Debug, Clone, Copy, Eq, Ord

Task:
• id: TaskId - Unique task identifier
• future: Pin<Box<dyn Future<Output = ()>>>
  - Pinned future for safe async execution
  - Boxed for heap allocation
  - Sized for task queue storage

YieldNow Future:
• Cooperative multitasking primitive
• yielded: bool flag
• First poll returns Pending, second returns Ready
• Used for task yielding in async contexts

yield_now() Function:
• Creates YieldNow future
• Enables cooperative task switching
• Simple API for async code
```

### 9. Task Executor (`src/executor.rs`)
**Role**: Async task scheduler and runtime

```
Executor Structure:
• task_queue: VecDeque<Task>
  - Double-ended queue for efficient push/pop
  - FIFO ordering for round-robin scheduling
  - Dynamic task storage

Methods:
• new() -> Self
  - Creates empty executor instance
  - Initializes task queue

• spawn(&mut self, task: Task)
  - Adds task to end of queue
  - Task: Future wrapped in Task struct
  - Non-blocking operation

• run(&mut self) -> !
  - Main executor loop
  - Calls run_ready_tasks() repeatedly
  - Uses hlt() for power efficiency
  - Never returns (infinite loop)

• run_ready_tasks(&mut self)
  - Polls all ready tasks
  - Processes tasks in queue order
  - Maintains remaining_tasks counter
  - Re-queues pending tasks

Internal Functions:
• dummy_waker() -> Waker
  - Creates no-op waker for polling
  - RawWaker with minimal VTable
  - Required by Context::from_waker()

Waker Implementation:
• clone: Duplicates RawWaker
• no_op: Empty wake function
• VTable: Static RawWakerVTable
```

### 10. VGA Buffer (`src/vga_buffer.rs`)
**Role**: Text display on VGA screen

```
Specifications:
• Address: 0xB8000
• Size: 80 × 25 = 2000 characters
• Attributes: 1 color byte + 1 character byte

Features:
• 16 ANSI colors (Black → White)
• Automatic scroll with line preservation
• Smart backspace (wraps to previous line)
• Hardware cursor update
• Color-coded output support
```

### 11. PS/2 Keyboard (`src/drivers/keyboard.rs`)
**Role**: Translates scancodes to characters and shell command handling

```
Configuration:
• Layout: French AZERTY
• Scancode Set: 2 (IBM standard)
• Control: Ignore Ctrl (for testing)
• Command Buffer: 256 character capacity

Shell Commands (Linux-style, with legacy aliases):
• help     - Show available commands
• whoami   - Display current user
• echo     - Print text or write to file
• ls       - List files in RAMFS (alias: look)
• cd       - Change directory (alias: open)
• mkdir    - Create directory (alias: room)
• pwd      - Show current path (alias: where)
• touch    - Create empty file
• cat      - Read file content (alias: read)
• rm       - Delete file (alias: drop)
• edit     - Interactive file editor (alias: type)
• stats    - Show filesystem statistics
• neofetch - Display system info (ASCII art)
• clear    - Clear screen
• Esc      - Clear buffer + reset screen

Handled Keys:
• Letters a-z, A-Z (AZERTY layout)
• Digits 0-9
• French accented characters (è, é, ê, ë)
• Special characters (, ; : !)
• Enter, Backspace, Escape
```

### 12. Interactive Shell (`src/shell.rs`)
**Role**: Command interpreter with authentication

```
Shell Features:
• Secure login system on boot
• Password masking for sensitive input
• Command history and buffer management
• Multi-line command support
• Color-coded prompt with user info

Login System:
• Requires authentication before command access
• Username and password prompts
• Credential validation via AuthManager
• Session persistence until logout

Prompt Format:
• Shows current username and hostname
• Visual indicator of authentication status
• Example: "andre@jc-os:~$ "

Session Management:
• Automatic login requirement
• Session tracking with AuthManager
• User identification for commands
• Future: Multiple user sessions

Command Buffer:
• 256 character capacity
• Backspace with visual feedback
• Escape key to clear and reset
• Support for long commands with wrapping
```

### 13. Serial Port (`src/serial.rs`)
**Role**: Debugging via serial connection + AI Bridge communication

```
Configuration:
• Port: COM1 (0x3F8)
• UART: 16550 standard
• Output: stdout during QEMU debugging
• AI Bridge: Bidirectional communication on port 1234

Features:
• Boot log: "[JC-OS] Kernel starting..."
• System log: "[GDT] Loaded", "[IDT] Loaded"
• Memory stats: "Heap Allocator Ready"
• Panic display
• Serial print for debugging
• AI communication: read_line() for receiving LLM responses
• AI requests: serial_println!("AI_REQ:{}", query) for sending queries
```

### 14. AI Bridge (`tools/ai_bridge.py`)
**Role**: Local LLM integration for JC-OS AI assistant

```
Configuration:
• Script: tools/ai_bridge.py
• Model: SmolLM2-135M-Instruct-Q8_0.gguf
• Host: 127.0.0.1
• Port: 1234
• Protocol: TCP socket communication

Features:
• Socket server listening on port 1234
• Receives AI queries via serial from kernel
• Uses llama_cpp for local LLM inference
• Sends responses back via serial connection
• Text cleaning for VGA display (ASCII only)
• Temperature: 0.1 for stable responses

Communication Protocol:
1. Kernel sends: serial_println!("AI_REQ:{query}")
2. Bridge receives query and processes with LLM
3. Bridge sends response with trailing \n
4. Kernel reads response via serial::read_line()

Usage:
```bash
# Start the AI bridge before running JC-OS
python tools/ai_bridge.py

# In JC-OS shell:
ia what is a kernel?
[JC-AI]: A kernel is the core of an operating system...
```
```

### 15. Syscalls & User Mode (`src/syscalls.rs`, `src/user.rs`)
**Role**: User mode program execution with system call interface

```
Architecture:
• SYSCALL/SYSRET mechanism (AMD64)
• Privilege level switching (Ring 0 ↔ Ring 3)
• GS_BASE registers for kernel data access
• Separate user and kernel stacks

Kernel Setup:
• Initialization in kernel_main()
1. init_gs_base() - Set GS/IA32_KERNEL_GS_BASE MSR
2. syscalls::init() - EFER, LSTAR, STAR, SFMask configuration
3. make_gs_accessible_from_user() - Mark KERNEL_DATA readable
4. set_kernel_stack() - Initialize privilege stack

Syscall Entry Point (Assembly):
• swapgs - Swap user/kernel GS
• Stack swapping - Kernel stack activation
• Argument remapping - System V ABI compliance
  - User: rax=ID, rdi=arg1, rsi=arg2
  - Kernel: rdi=ID, rsi=arg1, rdx=arg2
• Call C function syscall_handler()
• Context restoration on sysret

System Calls:
• SYS_PRINT (ID=1): Print string to serial
  - Arguments: rdi=pointer, rsi=length
  - Output: "[RING 3] <message>"
• SYS_EXIT (ID=0): Terminate user program
  - Arguments: rdi=exit_code
  - Result: Kernel halt loop

User Mode Execution:
• jump_to_user() - iretq transition to Ring 3
• Stack frame: SS, RSP, RFLAGS, CS, RIP
• IF bit set in RFLAGS for user interrupts
• Code and stack pages marked USER_ACCESSIBLE

Memory Access:
• KERNEL_DATA (16 bytes) - Kernel stack pointers
  - Offset 0x00: kernel_stack (RSP during syscall)
  - Offset 0x08: user_stack (saved user RSP)
• Force unlocking 10 code pages for .text/.rodata
• Force unlocking 5 stack pages for user stack

Example User Program:
```rust
#[no_mangle]
pub extern "C" fn user_test_program() -> ! {
    sys_print("Hello from Ring 3!");
    sys_print("JC-OS user mode is working.");
    sys_exit(0);
}

fn sys_print(s: &str) {
    unsafe { asm!("syscall", in("rax") 1, in("rdi") s.as_ptr(), in("rsi") s.len()); }
}

fn sys_exit(code: u64) -> ! {
    unsafe { asm!("syscall", in("rax") 0, in("rdi") code, options(noreturn)); }
}
```

Testing:
```
JC-OS Shell:
andre@jc-os:/$ run
--- Preparing Ring 3 (Hierarchical Access) ---
[DEBUG] Code address: 0x2349e0
[DEBUG] Stack start:  0x284000
--- Jumping to Ring 3 ---
[SYSCALL] Handler: ID=1, ARG1=0xAAAA, ARG2=14
[RING 3] Hello from Ring 3!
[RING 3] JC-OS user mode is working.
[SYSCALL] SYS_EXIT (code=0)
[SYSTEM] User program exited with code 0
```
```
