## 🏗️ System Architecture

```
┌─────────────────────────────────────────────────┐
│              JC-OS Kernel v0.4                   │
│              Andre Edition                       │
├─────────────────────────────────────────────────┤
│  Entry Point: kernel_main()                     │
├─────────────────────────────────────────────────┤
│  ┌───────────────────────────────────────────┐  │
│  │           Initialization Order            │  │
│  ├───────────────────────────────────────────┤  │
│  │  1. GDT + TSS     (CPU segmentation)      │  │
│  │  2. IDT           (interrupt table)       │  │
│  │  3. PIC           (interrupt controller)  │  │
│  │  4. PS/2 Controller (keyboard+mouse)     │  │
│  │  5. Keyboard Driver (AZERTY Set2)        │  │
│  │  6. Paging Setup  (4-level page tables)  │  │
│  │  7. Frame Allocator (memory map parsing) │  │
│  │  8. Heap Init      (100 KiB allocator)   │  │
│  │  9. File System    (Hierarchical RAMFS)  │  │
│  │  10. Auth System    (user management)    │  │
│  │  11. RTC Driver     (time+timezone)     │  │
│  │  12. Mouse Driver   (PS/2 input)        │  │
│  │  13. Task System    (Executor init)     │  │
│  │  14. Interrupts enabled                  │  │
│  │  15. UI Launch     (shell prompt)        │  │
│  └───────────────────────────────────────────┘  │
├─────────────────────────────────────────────────┤
│  Memory Layout (Virtual Address Space)          │
│  ┌───────────────────────────────────────────┐  │
│  │  0x0000_0000_0000 - Kernel Code           │  │
│  │  ...                                      │  │
│  │  0x4444_4444_0000 - HEAP START (100 KiB)  │  │
│  │  0x4444_4444_19000 - HEAP END             │  │
│  │  ...                                      │  │
│  │  Higher half kernel (identity mapped)     │  │
│  └───────────────────────────────────────────┘  │
├─────────────────────────────────────────────────┤
│  Task Scheduling Architecture                    │
│  ┌───────────────────────────────────────────┐  │
│  │  Executor                                  │  │
│  │  ├── Task Queue: VecDeque<Task>           │  │
│  │  ├── spawn(task) → push_back              │  │
│  │  └── run() → poll futures in loop         │  │
│  │                                            │  │
│  │  Task                                      │  │
│  │  ├── id: TaskId (atomic u64)              │  │
│  │  └── future: Pin<Box<dyn Future>>         │  │
│  │                                            │  │
│  │  YieldNow Future                          │  │
│  │  ├── yielded: bool                        │  │
│  │  └── poll() → Pending/Ready               │  │
│  └───────────────────────────────────────────┘  │
├─────────────────────────────────────────────────┤
│  Authentication & User Management               │
│  ┌───────────────────────────────────────────┐  │
│  │  AuthManager                               │  │
│  │  ├── users: Vec<User>                     │  │
│  │  ├── current_user: Option<User>           │  │
│  │  ├── next_uid: u32                        │  │
│  │  ├── login(username, password) -> bool   │  │
│  │  ├── logout()                             │  │
│  │  ├── add_user(username, pass) -> uid      │  │
│  │  ├── delete_user(username) -> Result      │  │
│  │  └── get_current_uid() -> u32             │  │
│  │                                            │  │
│  │  User                                      │  │
│  │  ├── username: String                     │  │
│  │  ├── password_hash: String                │  │
│  │  ├── role: Role (Admin/Standard)          │  │
│  │  └── uid: u32                             │  │
│  │                                            │  │
│  │  Role Enum                                │  │
│  │  ├── Admin     - Full system access       │  │
│  │  └── Standard  - Limited access           │  │
│  └───────────────────────────────────────────┘  │
├─────────────────────────────────────────────────┤
│  Hierarchical File System Architecture          │
│  ┌───────────────────────────────────────────┐  │
│  │  RamFileSystem                            │  │
│  │  ├── root: Directory                      │  │
│  │  ├── cwd: Vec<String>                     │  │
│  │  ├── look() -> Vec<(name, type)>         │  │
│  │  ├── open(path) -> Result                 │  │
│  │  ├── room(name, uid) -> Result            │  │
│  │  ├── write_file(name, content, uid)       │  │
│  │  └── read_file(name) -> Option<String>    │  │
│  │                                            │  │
│  │  Directory                                 │  │
│  │  ├── inode: Inode                         │  │
│  │  └── entries: BTreeMap<String, FsNode>    │  │
│  │                                            │  │
│  │  Inode                                     │  │
│  │  ├── uid: u32                             │  │
│  │  ├── permissions: u16                      │  │
│  │  └── node_type: File/Directory            │  │
│  │                                            │  │
│  │  FsNode Variants                          │  │
│  │  ├── File(File)                           │  │
│  │  └── Directory(Directory)                 │  │
│  └───────────────────────────────────────────┘  │
├─────────────────────────────────────────────────┤
│  Managed Peripherals:                           │
│  • VGA 0xB8000  - Text screen                  │
│  • COM1 0x3F8   - Serial port                  │
│  • PIC 0x20/0xA0 - Interrupt controller        │
│  • PS/2 0x60/0x64 - Keyboard + Mouse           │
│  • PIT 0x40     - Programmable Interval Timer  │
│  • RTC 0x70/0x71 - Real Time Clock (CMOS)      │
└─────────────────────────────────────────────────┘
```

## 📁 Project Structure

```
jc-os/
├── Cargo.toml                    # Rust project configuration
├── Readme.md                     # This file
├── x86_64-jc-os.json             # Custom target spec
├── tools/
│   └── ai_bridge.py              # AI Bridge server (LLM integration)
├── src/
│   ├── main.rs                   # Entry point + initialization
│   ├── gdt.rs                    # GDT + TSS (segmentation)
│   ├── interrupts.rs             # IDT + PIC handling + handlers
│   ├── vga_buffer.rs             # Color VGA text driver
│   ├── serial.rs                 # COM1 serial output (UART 16550)
│   ├── memory.rs                 # Paging + frame allocator
│   ├── allocator.rs              # Heap allocator (linked-list)
│   ├── fs.rs                     # RAM File System (RAMFS)
│   ├── auth.rs                   # User authentication system
│   ├── task.rs                   # Task structures + async support
│   ├── executor.rs               # Task executor + scheduler
│   ├── shell.rs                  # Interactive shell with login
│   └── drivers/
│       ├── mod.rs                # Drivers module (export)
│       ├── keyboard.rs           # PS/2 AZERTY keyboard driver + shell
│       ├── mouse.rs              # PS/2 mouse driver (in development)
│       └── rtc.rs                # Real Time Clock driver
└── target/
    └── x86_64-jc-os/             # Compiled binaries
```
