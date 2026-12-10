## ⌨️ Shell Commands

### Authentication

| Command | Description |
|---------|-------------|
| (Login) | Enter username and password at startup |
| whoami  | Display current authenticated user |
| logout  | End current session |
| useradd | Create new user (Admin only) |
| userdel | Delete user (Admin only) |

### File Management

| Command | Description | Usage |
|---------|-------------|-------|
| `ls` | List directory contents (`look` alias) | `ls` |
| `cd` | Change directory (`open` alias) | `cd <directory>` |
| `mkdir` | Create directory (`room` alias) | `mkdir <name>` |
| `pwd` | Show current path (`where` alias) | `pwd` |
| `touch` | Create empty file | `touch <filename>` |
| `echo` | Print text or write to file | `echo hello > file.txt` |
| `cat` | Read file content (`read` alias) | `cat <filename>` |
| `rm` | Delete file/directory (`drop` alias) | `rm <filename>` |
| `edit` | Interactive file editor (`type` alias) | `edit <filename>` |
| `note` | Create file with content (legacy) | `note <filename> <content>` |
| `loadbin` | Load binary from serial (`raw`/`hex`, ESC cancels) | `loadbin <name> <size> [raw\|hex]` |
| `run` | Run Ring3 builtin/demo/FS binary (admin) | `run`, `run demo`, `run <path> [args]` |
| `mv` | Rename file/dir (same dir) | `mv <old> <new>` |
| `chmod` | Change mode (octal) | `chmod 644 <path>` |
| `chown` | Change owner UID (root) | `chown 1000 <path>` |

### Navigation

| Command | Description |
|---------|-------------|
| `/` | Go to root directory |
| `..` | Go up one directory level |
| `directory_name` | Enter subdirectory |

### System Information

| Command | Description | Output Example |
|---------|-------------|----------------|
| `info` | Display system info | JC-OS v0.4 - Andre Edition |
| `whoami` | Display current user | andre |
| `date` | Display current time (timezone adjusted) | Time: 14:30:45 |
| `stats` | Show filesystem/heap/timing stats | Files, heap, tick_hz/uptime |
| `neofetch` | ASCII system info | Art + system details |

### Utilities

| Command | Description |
|---------|-------------|
| `help` | Show available commands |
| `echo` | Print text to screen |
| `clear` | Clear the screen |
| `Enter` | Execute command |
| `Backspace` | Delete previous character |
| `Esc` | Clear buffer + reset screen |
| `Tab` | Auto-complete command/path |
| `Up/Down` | Command history |
| `ia` | Ask AI assistant (requires AI bridge) |
| `inject <0-200>` | Publish sensor value to IPC topic |
| `act` | Pop/read actuator command from IPC topic |
| `ml [status\|load <path>\|reset]` | TinyML int8 model (13-byte format) |
| `mouse` | Show mouse position/buttons and drain click events |
| `rt` | Show real-time tick info |
| `control [ms\|start <ms>\|status\|stop] [uart\|ipc]` | Deterministic control loop demo/task (sensor->tinyML->PID), UART or IPC sensor |

### Editor Shortcuts (edit command)

| Shortcut | Description |
|----------|-------------|
| Ctrl+S | Save file |
| Ctrl+Q | Quit editor |

## 🔍 Example Session

```
qemu-system-x86_64 -drive format=raw,file=target/x86_64-jc-os/debug/bootimage-jc-os.bin -serial stdio

[JC-OS] Kernel starting...
[GDT] Loaded
[IDT] Interrupt Descriptor Table loaded
[PIC] Initialized - Timer and Keyboard enabled
[PS/2] Keyboard controller initialized
[KEYBOARD] Driver initialized (AZERTY layout, Set2)
[PAGING] 4-Level page tables initialized
[FRAMES] Boot info frame allocator ready
[SYSTEM] Heap Allocator Ready
[FS] RAM File System initialized (Hierarchical)
[AUTH] Authentication system initialized
[RTC] Real Time Clock initialized (Timezone: Europe/Paris)
[MOUSE] PS/2 Mouse driver initialized
[EXECUTOR] Task scheduler ready

 JC-OS - BARE METAL KERNEL v0.4 - RUST EDITION

--- LOGIN REQUIRED ---
Username: andre
Password: ********
Welcome back, andre!

Digital Sovereignty System
File System: READY (Hierarchical RAMFS) | Try: ls, cd, mkdir, pwd
Task Scheduling: READY | Async/Await supported
Authentication: ENABLED | Session active

andre@jc-os:/$ help
Commands: help, whoami, clear, stats, neofetch, run, loadbin, ia, mouse
FS: ls, cd, mkdir, pwd, touch, echo > file, cat, rm, edit

andre@jc-os:/$ ia what is JC-OS?
[JC-AI]: JC-OS is a minimalist bare-metal operating system kernel written in Rust.

andre@jc-os:/$ mkdir home
Directory 'home' created.

andre@jc-os:/$ cd home
andre@jc-os:/home$

andre@jc-os:/home$ mkdir andre
Directory 'andre' created.

andre@jc-os:/home$ echo "Welcome to JC-OS!" > welcome.txt
File 'welcome.txt' created.

andre@jc-os:/home$ ls
andre/
welcome.txt

andre@jc-os:/home$ pwd
/home

andre@jc-os:/home$ cd andre
andre@jc-os:/home/andre$

andre@jc-os:/home/andre$ edit test.txt
[EDIT: test.txt] (Ctrl+S to save, Ctrl+Q to exit)
Hello from interactive editor!

andre@jc-os:/home/andre$ cat test.txt
Hello from interactive editor!

andre@jc-os:/home/andre$ rm test.txt
File 'test.txt' removed.

andre@jc-os:/home/andre$ stats
--- SYSTEM STATS ---
Files/Folders : 2
Used Space    : 25 bytes

andre@jc-os:/home/andre$ neofetch
  _/_/   JC-OS v0.4 - Rust Edition
 _/      User : andre
_/_/_/    FS   : Hierarchical RAMFS
           Time : 14:30:45

andre@jc-os:/home/andre$ pwd
/home/andre

andre@jc-os:/home/andre$ logout

--- LOGIN REQUIRED ---
Username: andre
Password: ********
```

## Load a binary (serial) and run it

1. Boot QEMU with serial as TCP:
```bash
qemu-system-x86_64 -drive format=raw,file=target/x86_64-jc-os/debug/bootimage-jc-os.bin \
  -serial tcp:127.0.0.1:4444,server,nowait
```
2. In JC-OS (admin): `loadbin hello 56`
3. On host: `python3 tools/loadbin.py userland/hello.bin --port 4444`
4. In JC-OS: `run hello` (or `run demo` without upload)

FS demo (open/write/close from Ring 3):
```text
loadbin demo_file.bin 152
run demo_file.bin
cat hello.txt
```

Notes: FS commands accept paths (`/home/andre/file`, `..`). `run <path>` also accepts a path.

## Userland syscalls (Ring 3)

| RAX | Name | Args | Notes |
|---|---|---|---|
| 0 | exit | (code) | returns to kernel shell |
| 1 | write | (fd, ptr, len) | fd 1/2 = console; file fd writes buffer (flushed on close) |
| 2 | read | (fd, ptr, len) | reads opened file |
| 3 | open | (path_ptr, path_len, flags) | flags: `1=WRITE 2=CREATE 4=TRUNC 8=APPEND` (0=read) |
| 4 | close | (fd) | commits writable file to FS |
| 5 | getcwd | (ptr, len) | writes current path, returns bytes written |
| 6 | unlink | (path_ptr, len) | removes file |
| 7 | mkdir | (path_ptr, len) | creates directory (path-aware) |
| 8 | stat | (path_ptr, path_len, out_ptr, 16) | out: u16 mode,u16 kind(1=file/2=dir),u32 uid,u64 size |
| 9 | lseek | (fd, offset, whence) | whence: 0=SET 1=CUR 2=END |
| 10 | getargs | (ptr, len) | copies program args string passed to `run <path> <args>` |
| 11 | chdir | (path_ptr, len) | change process CWD |
| 12 | rename | (ptr, len) | buffer format: `old\0new` (same dir) |
| 13 | time | (ms_ptr, ticks_ptr) | écrit uptime ms / ticks (u64) si pointeurs non nuls |
| 14 | yield | () | hint coopératif (hlt) |
| 15 | ipc_pub_sensor | (value) | publie un capteur (0..65535) sur topic IPC |
| 16 | ipc_pop_actuator | (ptr_u16) | lit une commande actuateur depuis topic IPC |
| 17 | ml_infer | (sensor, setpoint) | inférence tinyML int8 (retour i32) |

Example: `run demo` (console) or load `userland/demo_file.bin` and `run demo_file.bin` (creates `hello.txt`).
