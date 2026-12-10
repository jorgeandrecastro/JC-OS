## 📖 Project Description

JC-OS is a personal hobby kernel project focused on low-level system programming. It runs in a `no_std` environment and is bootstrapped via the Rust `bootloader` crate on x86_64 systems.

This project demonstrates the fundamentals of OS creation:
- Custom boot via UEFI/Legacy bootloader
- Hardware management without system abstraction
- Direct communication with CPU and peripherals
- VGA video memory manipulation
- Hardware interrupt handling
- Virtual memory with paging
- Dynamic memory allocation (heap)
- Hierarchical file system with directories and permissions
- Interactive shell with real-time clock display
- Async/await task scheduling with executor
- User management with UID system
- Automatic timezone support (Europe/France)
- PS/2 mouse driver (in development)

## ✨ Implemented Features

### Display
- **VGA text output** (80×25 characters)
- **16 foreground and background colors**
- **Automatic scrolling** when screen is full
- **Smart backspace** with line wrapping
- **Hardware cursor update** (ports 0x3D4/0x3D5)
- **Color-coded UI elements** with border boxes

### Input
- **PS/2 keyboard** with French AZERTY layout
- **Scancode Set 2** (IBM standard)
- **Complete alphanumeric key mapping**
- **Special keys**: Enter, Backspace, Escape
- **Command buffer** with 256 character capacity

### File System
- **Hierarchical RAM File System** - Multi-level directory structure
- **Inode-based design** with UID and permissions
- **Current Working Directory (CWD)** navigation
- **Directory operations**: ls, cd, mkdir, pwd
- **File operations**: touch, echo, cat, rm, edit (aliases: look/open/room/note/drop/read/type)
- **Path navigation**: absolute and relative paths (`/`, `..`)
- **Automatic home directory creation** for new users
- **BTreeMap-based organization** for efficient lookup
- **Statistics tracking**: file count and total size
- **Unicode support** via UTF-8 lossless conversion

### Interactive Shell
- **Command interpreter** with multiple built-in commands
- **File management commands**: ls, cd, mkdir, pwd, touch, echo, cat, rm, edit
- **System information**: stats, whoami, neofetch
- **Utility commands**: help, clear
- **AI Assistant**: `ia` command for interactive AI queries via local LLM
- **Secure login system** with authentication

### User Authentication & Management
- **Role-based access control** with Admin and Standard roles
- **User management** with login/logout functionality
- **Dynamic user creation** with `useradd` command (Admin only)
- **User deletion** with `userdel` command (Admin only)
- **UID system** for user identification
- **Session tracking** with current user identification
- **Password authentication** with credential validation
- **Automatic home directory creation** for new users
- **Default admin account**: username "andre", password "admin123"

### Real-Time Clock (RTC)
- **CMOS RTC access** via ports 0x70/0x71
- **BCD to decimal conversion** for accurate time reading
- **Time struct** with hours, minutes, seconds
- **Automatic timezone adjustment** for France (UTC+1/+2)
- **Daylight Saving Time (DST)** support with European rules
- **Non-volatile time keeping** independent of system power

### PS/2 Mouse Driver
- **PS/2 mouse interface** via ports 0x60/0x64
- **3-byte packet protocol** for movement and button data
- **Movement delta calculation** with sign extension
- **VGA cursor rendering** (cell inversion) with boundary clamping
- **Button state + click events** (press/release queue, left/right/middle)
- **Mouse state management** with phase-based packet decoding
- **Auxiliary port enablement** and IRQ12 handling

### Task Scheduling
- **Async/await support** with Rust futures
- **Task executor** with round-robin scheduling
- **Task queue** using VecDeque
- **Cooperative multitasking** via yield_now()
- **Task identification** with atomic TaskId
- **Pin-based future pinning** for safe async execution

### System Management
- **GDT** (Global Descriptor Table) - CPU segmentation
- **TSS** (Task State Segment) with Double Fault stack
- **IDT** (Interrupt Descriptor Table) - Interrupt vectors with exception handlers
- **PIC 8259** - Programmable Interrupt Controller
- **Double Fault Handler** with proper IST stack protection
- **Page Fault Handler** with detailed error reporting
- **General Protection Fault Handler** for CPU violations
- **Invalid Opcode Handler** for instruction errors
- **Timer Interrupt** - Hardware timer (IRQ0) for real-time clock display
- **Keyboard Interrupt** - PS/2 keyboard input handling
- **Mouse Interrupt** - PS/2 mouse input handling (IRQ12)

### User Mode & Syscalls (Ring 3)
- **Privilege Level Switching** - Kernel Ring 0 ↔ User Ring 3
- **Syscall Interface** - SYSCALL/SYSRET AMD64 mechanism
- **User Stack Isolation** - Separate stack for user programs
- **GS_BASE Register Setup** - Kernel data structure access from user mode
- **IA32_KERNEL_GS_BASE MSR** - Proper swapgs initialization
- **System Call Handler** - Kernel-side syscall entry point
- **Argument Marshalling** - System V AMD64 ABI compliance
- **Page Accessibility** - User-accessible kernel memory for syscall operations
- **User Program Support** - Ring 3 test programs with syscalls
- **SYS_PRINT** - Print to serial from user mode
- **SYS_EXIT** - Clean program termination from user mode

### Memory Management
- **x86_64 Paging** (4-level page tables)
- **Physical memory mapping** via bootloader info
- **Frame allocator** using UEFI memory map
- **Heap allocation** (100 KiB) with linked-list allocator
- **Virtual to physical address translation**
- **Page-level protection** (PRESENT, WRITABLE, USER_ACCESSIBLE flags)
- **Error handling** with Result type and alloc_error_handler
- **User-Accessible Memory** - Kernel structures marked for user mode access
- **Safe Page Table Traversal** - Presence checks prevent cascading page faults
- **Force User Access** - Hierarchical page table permission unlocking

### Debugging
- **COM1 serial output** via UART 16550
- **Complete boot logging**
- **Memory statistics** display (heap start, size, status)
- **Panic error display** via serial
- **Interrupt event logging**
