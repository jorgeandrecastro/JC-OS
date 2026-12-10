use crate::{print, println, vga_buffer};
use alloc::string::{String, ToString};
use pc_keyboard::{DecodedKey, KeyCode};
use crate::drivers::keyboard::KEY_QUEUE;
use crate::fs::NodeType; 
use alloc::format;
use crate::serial_println;
use x86_64::VirtAddr;

fn print_prompt() {
    let auth = crate::auth::AUTH.lock();
    let fs = crate::fs::FS.lock();
    let username = auth.get_current_username();
    
    let path = if fs.cwd.is_empty() {
        "/".to_string()
    } else {
        format!("/{}", fs.cwd.join("/"))
    };

    print!("{}@jc-os:{}$ ", username, path);
}

fn clear_input_shown(buf: &str) {
    for _ in buf.chars() { vga_buffer::backspace(); }
}

fn replace_input(command_buffer: &mut String, new: String) {
    clear_input_shown(command_buffer);
    command_buffer.clear();
    command_buffer.push_str(&new);
    print!("{}", command_buffer);
}

fn complete_buffer(buf: &mut String, uid: u32) {
    let cmds = ["help","whoami","clear","stats","neofetch","run","loadbin","ia","mouse","ls","cd","mkdir","pwd","touch","echo","cat","rm","mv","edit","note","chmod","chown","useradd","userdel","logout","rt","control","inject","act","ml"];
    let parts: alloc::vec::Vec<&str> = buf.split_whitespace().collect();
    if parts.len() <= 1 && !buf.ends_with(' ') {
        let prefix = parts.get(0).copied().unwrap_or("");
        let mut matches: alloc::vec::Vec<&str> = cmds.iter().copied().filter(|c| c.starts_with(prefix)).collect();
        if matches.len() == 1 {
            let new = format!("{} ", matches[0]);
            replace_input(buf, new);
        } else if matches.len() > 1 {
            println!("");
            for m in matches.drain(..) { print!("{}  ", m); }
            println!("");
            print_prompt();
            print!("{}", buf);
        }
        return;
    }
    // path completion for last token
    let last = parts.last().copied().unwrap_or("");
    let (dir_path, prefix) = if let Some(pos) = last.rfind('/') {
        (&last[..=pos], &last[pos+1..])
    } else { ("", last) };
    let list_path = if dir_path.is_empty() { "." } else { dir_path };
    if let Ok(entries) = crate::fs::FS.lock().look_at(list_path, uid) {
        let mut matches: alloc::vec::Vec<String> = entries.into_iter()
            .filter(|(n,_)| n.starts_with(prefix))
            .map(|(n,t)| if matches!(t, NodeType::Directory) { format!("{}/", n) } else { n })
            .collect();
        if matches.len() == 1 {
            let mut new = String::new();
            // rebuild command keeping previous tokens
            let mut toks: alloc::vec::Vec<&str> = buf.split_whitespace().collect();
            if toks.is_empty() { toks.push(""); }
            let last_idx = toks.len()-1;
            for (i,t) in toks.iter().enumerate() {
                if i>0 { new.push(' '); }
                if i == last_idx { new.push_str(dir_path); new.push_str(&matches[0]); }
                else { new.push_str(t); }
            }
            replace_input(buf, new);
        } else if matches.len() > 1 {
            println!("");
            for m in matches { print!("{}  ", m); }
            println!("");
            print_prompt();
            print!("{}", buf);
        }
    }
}

pub async fn run_shell() {
    vga_buffer::clear_screen();
    println!(" JC-OS - BARE METAL KERNEL v0.4 - RUST EDITION ");

    let mut command_buffer = String::with_capacity(256);
    let mut history: alloc::vec::Vec<String> = alloc::vec::Vec::new();
    let mut hist_pos: usize = 0;
    let mut saved_line = String::new();

    loop {
        let is_logged_in = crate::auth::AUTH.lock().current_user.is_some();

        if !is_logged_in {
            let mut user = String::new();
            let mut pass = String::new();
            while let Some(_) = KEY_QUEUE.pop() {}

            println!("\n--- LOGIN REQUIRED ---");
            print!("Username: ");
            read_line(&mut user, false).await; // ASYNC READ
            println!(""); //
            
            print!("Password: ");
            read_line(&mut pass, true).await;  // ASYNC READ

            if crate::auth::AUTH.lock().login(user.trim(), pass.trim()) {
                println!("\nWelcome back, {}!", user.trim());
                while let Some(_) = KEY_QUEUE.pop() {}
                command_buffer.clear();
                history.clear(); hist_pos = 0;
                print_prompt();
            } else {
                println!("\n[ERROR] Invalid credentials.");
            }
            continue; 
        }

        if let Some(key) = KEY_QUEUE.pop() {
            match key {
                DecodedKey::Unicode(ch) => {
                    match ch {
                        '\n' | '\r' => {
                            println!("");
                            let cmd = command_buffer.clone();
                            if !cmd.trim().is_empty() { history.push(cmd.clone()); }
                            hist_pos = history.len();
                            saved_line.clear();
                            interpret_command(&cmd).await; // AJOUT DU .AWAIT ICI
                            command_buffer.clear();
                            
                            if crate::auth::AUTH.lock().current_user.is_some() {
                                print_prompt();
                            }
                        }
                        '\t' => {
                            let uid = crate::auth::AUTH.lock().get_current_uid();
                            complete_buffer(&mut command_buffer, uid);
                        }
                        '\u{8}' | '\u{7f}' => {
                            if !command_buffer.is_empty() {
                                command_buffer.pop();
                                vga_buffer::backspace();
                            }
                        }
                        c if c >= ' ' => {
                            command_buffer.push(c);
                            print!("{}", c);
                        }
                        _ => {}
                    }
                }
                DecodedKey::RawKey(code) => {
                    match code {
                        KeyCode::Backspace => {
                            if !command_buffer.is_empty() {
                                command_buffer.pop();
                                vga_buffer::backspace();
                            }
                        }
                        KeyCode::ArrowUp => {
                            if !history.is_empty() && hist_pos > 0 {
                                if hist_pos == history.len() { saved_line = command_buffer.clone(); }
                                hist_pos -= 1;
                                let new = history[hist_pos].clone();
                                replace_input(&mut command_buffer, new);
                            }
                        }
                        KeyCode::ArrowDown => {
                            if hist_pos < history.len() {
                                hist_pos += 1;
                                let new = if hist_pos == history.len() { saved_line.clone() } else { history[hist_pos].clone() };
                                replace_input(&mut command_buffer, new);
                            }
                        }
                        KeyCode::Escape => {
                            command_buffer.clear();
                            vga_buffer::clear_screen();
                            print_prompt();
                        }
                        _ => {} 
                    }
                }
            }
        }
        crate::task::yield_now().await;
    }
}

pub async fn interpret_command(command: &str) {
    let command = command.trim();
    if command.is_empty() { return; }

    let mut parts = command.splitn(2, ' ');
    let cmd = parts.next().unwrap_or("");
    let args = parts.next().unwrap_or("");

    let current_uid = crate::auth::AUTH.lock().get_current_uid();

    match cmd {
        "help" => {
            println!("Commands: help, whoami, clear, stats, neofetch, run, loadbin, ia, mouse");
            println!("FS: ls, cd, mkdir, pwd, touch, echo > file, cat, rm, mv, edit, chmod, chown");
            println!("RT/AI: stats, rt, control [ms|start|status|stop] [uart|ipc], inject <0-200>, act, ml [status|load <path>|reset]");
            println!("Admin: useradd, userdel");
        },

        "edit" | "type" => {
            let file_name = args.trim();
            if file_name.is_empty() {
                println!("Usage: edit <filename>");
            } else {
                let old_state = crate::vga_buffer::WRITER.lock().save_screen();
                crate::vga_buffer::clear_screen();
                
                {
                    let mut writer = crate::vga_buffer::WRITER.lock();
                    writer.set_color_code(crate::vga_buffer::ColorCode::new(
                        crate::vga_buffer::Color::DarkGray, 
                        crate::vga_buffer::Color::Black
                    ));
                    
                    let header = format!(" EDIT : {}  (Ctrl+S to save, Ctrl+Q to exit)", file_name);
                    writer.write_string_at(&header, 0, 0);
                    
                    writer.set_color_code(crate::vga_buffer::ColorCode::new(
                        crate::vga_buffer::Color::White, 
                        crate::vga_buffer::Color::Black
                    ));
                    writer.row_position = 2;
                    writer.column_position = 0;
                    writer.update_cursor();
                }

                let mut content = match crate::fs::FS.lock().read_file(file_name, current_uid) {
                    Ok(c) => c,
                    Err("File not found") => String::new(),
                    Err(e) => {
                        crate::vga_buffer::WRITER.lock().restore_screen(&old_state);
                        println!("Error: {}", e);
                        return;
                    }
                };
                print!("{}", content);

                loop {
                    if let Some(key) = crate::drivers::keyboard::KEY_QUEUE.pop() {
                        match key {
                            pc_keyboard::DecodedKey::Unicode('\u{0011}') => { // Ctrl+Q
                                crate::vga_buffer::WRITER.lock().restore_screen(&old_state);
                                break; 
                            }
                            pc_keyboard::DecodedKey::Unicode('\u{0013}') => { // Ctrl+S
                                let uid = crate::auth::AUTH.lock().get_current_uid();
                                let mut fs = crate::fs::FS.lock();
                                match fs.write_file(file_name, &content, uid) {
                                    Ok(_) => {}
                                    Err(e) => { println!("\n[ERROR] {}", e); }
                                }
                            }
                            pc_keyboard::DecodedKey::Unicode('\u{08}') | pc_keyboard::DecodedKey::Unicode('\u{7f}') => {
                                if !content.is_empty() {
                                    content.pop();
                                    crate::vga_buffer::backspace();
                                }
                            }
                            pc_keyboard::DecodedKey::Unicode(c) => {
                                print!("{}", c);
                                content.push(c);
                            }
                            _ => {}
                        }
                    }
                    crate::task::yield_now().await;
                }
            }
        },

        "useradd" => {
            let is_admin = {
                let auth = crate::auth::AUTH.lock();
                auth.current_user.as_ref().map(|u| u.role == crate::auth::Role::Admin).unwrap_or(false)
            };

            if !is_admin {
                println!("[PERMISSION DENIED] Only administrators can add users.");
            } else {
                let mut arg_parts = args.splitn(2, ' ');
                let new_username = arg_parts.next().unwrap_or("");
                let new_password = arg_parts.next().unwrap_or("").trim();

                if new_username.is_empty() || new_password.is_empty() {
                    println!("Usage: useradd <username> <password>");
                } else {
                    let mut auth = crate::auth::AUTH.lock();
                    match auth.add_user(new_username, new_password) {
                        Ok(new_uid) => {
                            println!("[AUTH] User '{}' created with UID {}.", new_username, new_uid);
                            let mut fs = crate::fs::FS.lock();
                            let _ = fs.room("/home", 0); 
                            let old_cwd = fs.cwd.clone();
                            if fs.open("/home", 0).is_ok() {
                                let _ = fs.room(new_username, new_uid);
                            }
                            fs.cwd = old_cwd;
                        },
                        Err(e) => println!("[ERROR] {}", e),
                    }
                }
            }
        },

        "userdel" => {
            let is_admin = {
                let auth = crate::auth::AUTH.lock();
                auth.current_user.as_ref().map(|u| u.role == crate::auth::Role::Admin).unwrap_or(false)
            };
            if !is_admin {
                println!("[PERMISSION DENIED] Only administrators can delete users.");
            } else {
                let name = args.trim();
                if name.is_empty() { println!("Usage: userdel <username>"); }
                else {
                    match crate::auth::AUTH.lock().delete_user(name) {
                        Ok(()) => println!("[AUTH] User '{}' deleted.", name),
                        Err(e) => println!("[ERROR] {}", e),
                    }
                }
            }
        },

        "logout" => {
            crate::auth::AUTH.lock().logout();
            println!("Logged out.");
            return; 
        },

        "pwd" | "where" => {
            let fs = crate::fs::FS.lock();
            println!("/{}", fs.cwd.join("/"));
        },

        "ls" | "look" => {
            let fs = crate::fs::FS.lock();
            match fs.look(current_uid) {
                Ok(entries) if entries.is_empty() => println!("Empty directory."),
                Ok(entries) => {
                    for (name, node_type) in entries {
                        match node_type {
                            NodeType::Directory => println!("{}/", name),
                            NodeType::File => println!("{}", name),
                        }
                    }
                }
                Err(e) => println!("Error: {}", e),
            }
        },

        "cd" | "open" => {
            if args.is_empty() {
                println!("Usage: cd <directory>");
            } else if let Err(e) = crate::fs::FS.lock().open(args, current_uid) {
                println!("Error: {}", e);
            }
        },

        "mkdir" | "room" => {
            if args.is_empty() {
                println!("Usage: mkdir <name>");
            } else if let Err(e) = crate::fs::FS.lock().room(args, current_uid) {
                println!("Error: {}", e);
            }
        },

        "touch" => {
            let name = args.trim();
            if name.is_empty() {
                println!("Usage: touch <filename>");
            } else if let Err(e) = crate::fs::FS.lock().write_file(name, "", current_uid) {
                println!("Error: {}", e);
            } else {
                println!("File '{}' created.", name);
            }
        },

        "echo" => {
            // Supports: echo hello > file.txt  and  echo hello
            if let Some((left, file_name)) = args.split_once('>') {
                let content = left.trim();
                let file_name = file_name.trim();
                if file_name.is_empty() {
                    println!("Usage: echo <text> > <filename>");
                } else if let Err(e) = crate::fs::FS.lock().write_file(file_name, content, current_uid) {
                    println!("Error: {}", e);
                } else {
                    println!("File '{}' created.", file_name);
                }
            } else {
                println!("{}", args);
            }
        },

        "note" => {
            let mut arg_parts = args.splitn(2, ' ');
            let name = arg_parts.next().unwrap_or("");
            let content = arg_parts.next().unwrap_or("");
            if name.is_empty() {
                println!("Usage: note <filename> <content>");
            } else if let Err(e) = crate::fs::FS.lock().write_file(name, content, current_uid) {
                println!("Error: {}", e);
            } else {
                println!("File '{}' created.", name);
            }
        },

        "rm" | "drop" => {
            let filename = args.trim();
            if filename.is_empty() {
                println!("Usage: rm <filename>");
            } else {
                let mut fs = crate::fs::FS.lock();
                match fs.remove_file(filename, current_uid) {
                    Ok(()) => println!("File '{}' removed.", filename),
                    Err(e) => println!("Error: {}", e),
                }
            }
        },

        "cat" | "read" => {
            let filename = args.trim();
            match crate::fs::FS.lock().read_file(filename, current_uid) {
                Ok(content) => println!("{}", content),
                Err(e) => println!("Error: {}", e),
            }
        },
        "run" => {
            let (is_admin, uid) = {
                let auth = crate::auth::AUTH.lock();
                let is_admin = auth.current_user.as_ref().map(|u| u.role == crate::auth::Role::Admin).unwrap_or(false);
                (is_admin, auth.get_current_uid())
            };

            if !is_admin {
                println!("[PERMISSION DENIED] Admin only.");
            } else {
                let arg = args.trim();
                if arg.is_empty() {
                    // Built-in Ring 3 test program (in-kernel)
                    let phys_offset = *crate::memory::PHYS_MEM_OFFSET.lock();
                    if let Some(offset) = phys_offset {
                        println!("--- Preparing Ring 3 (builtin test) ---");
                        let code_addr = VirtAddr::new(crate::user::user_test_program as *const () as u64);
                        let stack_start = VirtAddr::from_ptr(unsafe { &raw const crate::USER_STACK.data });
                        let mut all_pages_ok = true;
                        unsafe {
                            let first_page = (code_addr.as_u64() / 4096).saturating_sub(32) * 4096;
                            for i in 0..64u64 {
                                let _ = crate::memory::force_user_access(offset, VirtAddr::new(first_page + (i * 4096u64)));
                            }
                            for i in 0..5u64 {
                                let page_addr = stack_start + (i * 4096u64);
                                if !crate::memory::force_user_access(offset, page_addr) { all_pages_ok = false; break; }
                            }
                        }
                        if all_pages_ok {
                            println!("--- Jumping to Ring 3 ---");
                            let stack_top = stack_start.as_u64() + 16384;
                            unsafe { crate::syscalls::jump_to_user(code_addr.as_u64(), stack_top); }
                            println!("[USER] exit code: {}", crate::syscalls::last_exit_code());
                        } else {
                            println!("[ERROR] Failed to unlock stack pages");
                        }
                    } else {
                        println!("[ERROR] Physical Memory Offset unknown! Check memory.rs.");
                    }
                } else if arg == "demo" {
                    // Embedded flat userland demo (base 0x40000000): write + exit
                    static DEMO: &[u8] = &[
                        0xB8,0x01,0x00,0x00,0x00,       // mov eax,1 (SYS_WRITE)
                        0xBF,0x01,0x00,0x00,0x00,       // mov edi,1 (fd=stdout)
                        0x48,0x8D,0x35,0x0D,0x00,0x00,0x00, // lea rsi,[rip+0x0d] -> msg
                        0xBA,0x1A,0x00,0x00,0x00,       // mov edx,26
                        0x0F,0x05,                      // syscall
                        0x31,0xFF,                      // xor edi,edi (code=0)
                        0x31,0xC0,                      // xor eax,eax (SYS_EXIT)
                        0x0F,0x05,                      // syscall
                        b'H',b'e',b'l',b'l',b'o',b' ',b'f',b'r',b'o',b'm',b' ',b'f',b'l',b'a',b't',b' ',b'u',b's',b'e',b'r',b'l',b'a',b'n',b'd',b'!',b'\n',
                    ];
                    match crate::syscalls::exec_flat_binary(DEMO, uid) {
                        Ok(()) => println!("[USER] exit code: {}", crate::syscalls::last_exit_code()),
                        Err(e) => println!("[RUN ERROR] {}", e),
                    }
                } else {
                    // Execute binary from FS (flat or ELF64). args passed to SYS_GETARGS.
                    let mut it = arg.splitn(2, ' ');
                    let path = it.next().unwrap_or("");
                    let prog_args = it.next().unwrap_or("");
                    match crate::syscalls::exec_from_path_with_args(path, prog_args, uid) {
                        Ok(()) => println!("[USER] exit code: {}", crate::syscalls::last_exit_code()),
                        Err(e) => println!("[RUN ERROR] {}", e),
                    }
                }
            }
        },

        "loadbin" => {
            // Usage: loadbin <name> <size> [hex]
            let mut p = args.split_whitespace();
            let name = p.next().unwrap_or("");
            let size_s = p.next().unwrap_or("");
            let mode = p.next().unwrap_or("raw");
            if name.is_empty() || size_s.is_empty() {
                println!("Usage: loadbin <name> <size_bytes> [raw|hex]");
                println!("raw: send <size> raw bytes; hex: send 2*size hex chars");
                println!("ESC cancels while waiting.");
            } else {
                let size: usize = size_s.parse().unwrap_or(0);
                if size == 0 || size > 65536 {
                    println!("Error: invalid size (1..65536)");
                } else {
                    let hex_mode = mode == "hex";
                    println!("[LOADBIN] Ready ({}). Send {} bytes. ESC to cancel.", if hex_mode { "hex" } else { "raw" }, size);
                    if hex_mode { serial_println!("LOADBIN_READY_HEX:{}:{}", name, size); }
                    else { serial_println!("LOADBIN_READY:{}:{}", name, size); }

                    let mut data = alloc::vec::Vec::with_capacity(size);
                    let mut nibble: Option<u8> = None;
                    let mut cancelled = false;
                    let mut idle: u32 = 0;
                    let mut checksum: u32 = 0;
                    while data.len() < size {
                        if let Some(key) = crate::drivers::keyboard::KEY_QUEUE.pop() {
                            if matches!(key, pc_keyboard::DecodedKey::RawKey(pc_keyboard::KeyCode::Escape)) {
                                cancelled = true;
                                break;
                            }
                        }

                        let mut progressed = false;
                        while data.len() < size {
                            let Some(b) = crate::serial::try_read_byte() else { break; };
                            progressed = true;
                            idle = 0;
                            if hex_mode {
                                let v = match b {
                                    b'0'..=b'9' => Some(b - b'0'),
                                    b'a'..=b'f' => Some(b - b'a' + 10),
                                    b'A'..=b'F' => Some(b - b'A' + 10),
                                    _ => None,
                                };
                                if let Some(n) = v {
                                    if let Some(h) = nibble { let byte = (h << 4) | n; checksum = checksum.wrapping_add(byte as u32); data.push(byte); nibble = None; }
                                    else { nibble = Some(n); }
                                }
                            } else {
                                checksum = checksum.wrapping_add(b as u32);
                                data.push(b);
                            }
                        }

                        if !progressed {
                            idle = idle.saturating_add(1);
                            if idle > 8_000_000 {
                                println!("[LOADBIN] Timeout waiting for data.");
                                cancelled = true;
                                break;
                            }
                            crate::task::yield_now().await;
                        }
                    }

                    if cancelled {
                        println!("[LOADBIN] Cancelled ({} / {} bytes).", data.len(), size);
                    } else {
                        match crate::fs::FS.lock().write_file_bytes(name, &data, current_uid) {
                            Ok(()) => {
                                println!("[LOADBIN] '{}' loaded ({} bytes, sum={}).", name, size, checksum);
                                serial_println!("LOADBIN_OK:{}:{}:{}", name, size, checksum);
                            }
                            Err(e) => println!("[LOADBIN] Error: {}", e),
                        }
                    }
                }
            }
        },
        "whoami" => println!("{}", crate::auth::AUTH.lock().get_current_username()),
        "clear" => vga_buffer::clear_screen(),
        "chmod" => {
            let mut p = args.split_whitespace();
            let mode_s = p.next().unwrap_or("");
            let path = p.next().unwrap_or("");
            if mode_s.is_empty() || path.is_empty() { println!("Usage: chmod <octal> <path>"); }
            else {
                let mode = u16::from_str_radix(mode_s, 8).unwrap_or(0xFFFF);
                if mode > 0o777 { println!("Error: invalid mode"); }
                else {
                    match crate::fs::FS.lock().chmod(path, mode, current_uid) {
                        Ok(()) => println!("Mode updated."),
                        Err(e) => println!("Error: {}", e),
                    }
                }
            }
        },

        "mv" => {
            let mut p = args.split_whitespace();
            let old = p.next().unwrap_or("");
            let newn = p.next().unwrap_or("");
            if old.is_empty() || newn.is_empty() { println!("Usage: mv <old> <new> (same dir)"); }
            else {
                match crate::fs::FS.lock().rename_path(old, newn, current_uid) {
                    Ok(()) => println!("Renamed."),
                    Err(e) => println!("Error: {}", e),
                }
            }
        },

        "chown" => {
            let mut p = args.split_whitespace();
            let uid_s = p.next().unwrap_or("");
            let path = p.next().unwrap_or("");
            if uid_s.is_empty() || path.is_empty() { println!("Usage: chown <uid> <path> (root)"); }
            else {
                let new_uid: u32 = uid_s.parse().unwrap_or(u32::MAX);
                match crate::fs::FS.lock().chown(path, new_uid, current_uid) {
                    Ok(()) => println!("Owner updated."),
                    Err(e) => println!("Error: {}", e),
                }
            }
        },

        "stats" => {
            let (file_count, total_bytes) = crate::fs::FS.lock().get_stats();
            println!("Items: {} | Usage: {} bytes", file_count, total_bytes);
            crate::allocator::print_stats();
            let hz = crate::interrupts::TIMER_HZ.load(core::sync::atomic::Ordering::Relaxed);
            let tk = crate::interrupts::ticks();
            let ms = crate::interrupts::uptime_ms();
            println!("tick_hz: {}  ticks: {}  uptime: {} ms", hz, tk, ms);
        },

        "rt" => {
            let hz = crate::interrupts::TIMER_HZ.load(core::sync::atomic::Ordering::Relaxed);
            let tk = crate::interrupts::ticks();
            let ms = crate::interrupts::uptime_ms();
            let tsc = crate::drivers::tsc::hz();
            let us = crate::drivers::tsc::micros();
            println!("RT: hz={} ticks={} uptime_ms={}", hz, tk, ms);
            println!("TSC: {} Hz ({} MHz) now={} us", tsc, tsc/1_000_000, us);
            println!("UART: rx_buf={} overruns={}", crate::drivers::uart::buffered_len(), crate::drivers::uart::overruns());
        },

        "control" => {
            let mut parts = args.split_whitespace();
            let sub = parts.next().unwrap_or("1000");
            let parse_mode = |s: &str| match s { "uart" => 1u8, "ipc" => 2u8, _ => 0u8 };
            match sub {
                "start" => {
                    let ms: u64 = parts.next().unwrap_or("1000").parse().unwrap_or(1000);
                    let mode = parse_mode(parts.next().unwrap_or(""));
                    if crate::robotics::start_background_mode(ms, mode) {
                        println!("[RT] background control started ({} ms) mode={}", ms, mode);
                    } else {
                        println!("[RT] already running (use: control status / control stop)");
                    }
                }
                "stop" => { crate::robotics::stop_background(); println!("[RT] stop requested"); }
                "status" => {
                    let st = crate::robotics::snapshot();
                    println!("running={} safe_stop={} mode={} heartbeat_age_ms={}", crate::robotics::is_running(), crate::robotics::is_safe_stop(), crate::robotics::mode(), crate::robotics::heartbeat_age_ms());
                    println!("ticks={} target_us={} overruns={}", st.ticks, st.target_us, st.overruns);
                    println!("jitter_us min/avg/max = {}/{}/{}", st.min_jitter_us, st.avg_jitter_us, st.max_jitter_us);
                    println!("loop_us   min/avg/max = {}/{}/{}", st.loop_us_min, st.loop_us_avg, st.loop_us_max);
                    println!("sensor={} actuator={} ipc(sensor/act drops)={}/{} {}/{}", crate::robotics::last_sensor(), crate::robotics::last_actuator(), crate::ipc::sensor_len(), crate::ipc::sensor_drops(), crate::ipc::actuator_len(), crate::ipc::actuator_drops());
                }
                _ => {
                    let ms: u64 = sub.parse().unwrap_or(1000);
                    let mode = parse_mode(parts.next().unwrap_or(""));
                    println!("[RT] control loop demo: {} ms (sensor->tinyML->PID->act) mode={}", ms, mode);
                    let st = crate::robotics::run_control_demo_mode(ms, mode);
                    println!("ticks={} target_us={} overruns={}", st.ticks, st.target_us, st.overruns);
                    println!("jitter_us min/avg/max = {}/{}/{}", st.min_jitter_us, st.avg_jitter_us, st.max_jitter_us);
                    println!("loop_us   min/avg/max = {}/{}/{}", st.loop_us_min, st.loop_us_avg, st.loop_us_max);
                    println!("infer_ops={} (int8 fixed-point)", st.infer_ops);
                }
            }
        },

        "inject" => {
            let v: u16 = args.trim().parse().unwrap_or(0);
            let ok = crate::ipc::publish_sensor(v.min(200));
            println!("inject sensor={} ok={}", v.min(200), ok);
        },

        "act" => {
            match crate::ipc::read_actuator() {
                Some(v) => println!("actuator={}", v),
                None => println!("actuator=<empty>"),
            }
        },

        "ml" => {
            let mut parts = args.split_whitespace();
            match parts.next().unwrap_or("status") {
                "load" => {
                    let path = parts.next().unwrap_or("");
                    if path.is_empty() { println!("Usage: ml load <path>"); }
                    else {
                        let uid = { crate::auth::AUTH.lock().get_current_uid() };
                        match crate::ml::load_from_fs(path, uid) {
                            Ok(m) => println!("Model loaded: {} (w={:?} b={:?} scale={})", crate::ml::name_str(&m), m.w, m.b, m.out_scale),
                            Err(e) => println!("Error: {}", e),
                        }
                    }
                }
                "reset" => { crate::ml::set_default(); println!("Model reset to builtin."); }
                "status" | _ => {
                    let m = crate::ml::get();
                    println!("model={} loaded={} w={:?} b={:?} scale={}", crate::ml::name_str(&m), m.loaded, m.w, m.b, m.out_scale);
                }
            }
        },

        "ia" => {
            if args.is_empty() {
                println!("Usage: ia <question>");
            } else {
                print!("Interrogating JC-AI...");
                serial_println!("AI_REQ:{}", args); 
                let response = crate::serial::read_line(); // Note: Devrait idéalement être async aussi
                println!("\r"); 
                if response.contains("[[CLEAR]]") {
                    vga_buffer::clear_screen(); 
                    println!("[JC-AI]: Ecran nettoye, Andre !");
                } else {
                    println!("[JC-AI]: {}", response);
                }
            }
        },

        "neofetch" => {
            let time = crate::drivers::rtc::get_time();
            println!("   _/_/    JC-OS v0.4 - Rust Edition");
            println!("  _/       User : {}", crate::auth::AUTH.lock().get_current_username());
            println!(" _/_/_/    CPU  : x86_64 Bare Metal");
            println!("           Time : {:02}:{:02}:{:02}", time.hours, time.minutes, time.seconds);
        },

        "mouse" => {
            let (x, y) = crate::drivers::mouse::position();
            let b = crate::drivers::mouse::buttons();
            println!("Mouse: x={} y={} left={} right={} middle={}", x, y, b.left, b.right, b.middle);
            println!("Click events (drained):");
            let mut n = 0;
            while let Some(ev) = crate::drivers::mouse::poll_event() {
                let btn = match ev.button {
                    crate::drivers::mouse::MouseButton::Left => "left",
                    crate::drivers::mouse::MouseButton::Right => "right",
                    crate::drivers::mouse::MouseButton::Middle => "middle",
                };
                let action = if ev.pressed { "down" } else { "up" };
                println!(" - {} {} @ ({},{})", btn, action, ev.x, ev.y);
                n += 1;
                if n >= 16 { break; }
            }
            if n == 0 { println!(" (none)"); }
        },

        _ => println!("Unknown command: {}", cmd),
    }
}

// FONCTION INDISPENSABLE POUR LE LOGIN ASYNC
async fn read_line(target: &mut String, mask: bool) {
    loop {
        if let Some(key) = KEY_QUEUE.pop() {
            match key {
                DecodedKey::Unicode(ch) => {
                    match ch {
                        '\n' | '\r' => break,
                        '\u{8}' | '\u{7f}' => {
                            if !target.is_empty() {
                                target.pop();
                                vga_buffer::backspace();
                            }
                        }
                        c if c >= ' ' => {
                            target.push(c);
                            if mask { print!("*"); } else { print!("{}", c); }
                        }
                        _ => {}
                    }
                }
                _ => {}
            }
        }
        crate::task::yield_now().await;
    }
}