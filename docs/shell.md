## ⌨️ Shell Commands

### Authentication

| Command | Description |
|---------|-------------|
| (Login) | Enter username and password at startup |
| whoami  | Display current authenticated user |
| logout  | End current session |
| useradd | Create new user (Admin only) |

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
| `stats` | Show filesystem stats | Files: 3, Memory: 256 bytes |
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
| `ia` | Ask AI assistant (requires AI bridge) |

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
Commands: help, info, whoami, clear, stats, neofetch, run, ia
FS: ls, cd <dir>, mkdir <name>, pwd, touch <file>, echo <text> > <file>, cat <file>, rm <file>, edit <file>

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
