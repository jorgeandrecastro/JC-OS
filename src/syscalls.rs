use x86_64::registers::model_specific::{LStar, SFMask, Efer, EferFlags, GsBase, Msr};
use x86_64::registers::rflags::RFlags;
use x86_64::VirtAddr;
use core::arch::global_asm;
use alloc::string::String;
use alloc::vec::Vec;
use spin::Mutex;

// Assembleur : Gestion de l'entrée et de la sortie du Ring 3
global_asm!(r#"
.global syscall_entry
.extern syscall_handler

syscall_entry:
    swapgs                  # Bascule GS du mode User vers le mode Kernel
    mov gs:[0x08], rsp      # Sauvegarde le RSP (pile) de l'utilisateur
    mov rsp, gs:[0x00]      # Charge le RSP (pile) du noyau

    # Sauvegarde des registres volatils pour le retour
    push r11                # Sauvegarde RFLAGS
    push rcx                # Sauvegarde RIP de retour (sysret utilise RCX)

    # Rearrange arguments for System V ABI calling convention
    # User: rax=ID, rdi=a1, rsi=a2, rdx=a3  =>  C: (rdi=ID, rsi=a1, rdx=a2, rcx=a3)
    mov rcx, rdx            # rcx = arg3
    mov rdx, rsi            # rdx = arg2
    mov rsi, rdi            # rsi = arg1
    mov rdi, rax            # rdi = syscall ID

    call syscall_handler

    # Restauration du contexte
    pop rcx                 # Restaure le RIP de retour
    pop r11                 # Restaure les RFLAGS
    
    mov rsp, gs:[0x08]      # Restaure la pile de l'utilisateur
    swapgs                  # Remet le GS utilisateur en place
    sysretq                 # Retour vers le Ring 3
"#);

static mut KERNEL_RETURN_RSP: u64 = 0;
static mut KERNEL_RETURN_RIP: u64 = 0;
static mut CURRENT_UID: u32 = 0;
static mut CURRENT_ARGS: [u8; 256] = [0; 256];
static mut CURRENT_ARGS_LEN: usize = 0;

const USER_BASE: u64 = 0x0000_4000_0000;
const USER_CODE_BASE: u64 = 0x0000_4000_0000;
const USER_DATA_BASE: u64 = 0x0000_4001_0000;
const USER_STACK_TOP: u64 = 0x0000_4002_0000;
const USER_STACK_PAGES: u64 = 4; // 16 KiB
const USER_MAX_PAGES: u64 = 16;  // 64 KiB program max
const USER_MAX_BYTES: usize = (USER_MAX_PAGES * 4096) as usize;

#[repr(C)]
struct KernelData {
    kernel_stack: u64, // Offset 0x00
    user_stack: u64,   // Offset 0x08
}

// Données statiques pour stocker les piles par CPU
static mut KERNEL_DATA: KernelData = KernelData { kernel_stack: 0, user_stack: 0 };

/// Initialise les mécanismes de Syscall du processeur
pub fn init() {
    let handler_addr = VirtAddr::new(syscall_entry as *const () as u64);
    unsafe {
        // 1. Activer les extensions syscall (EFER)
        Efer::write(Efer::read() | EferFlags::SYSTEM_CALL_EXTENSIONS);

        // 2. Définir l'adresse de l'entrée (LSTAR)
        LStar::write(handler_addr);

        // 3. Configurer les segments (STAR)
        // Format : [User Base Selector + 16] [Kernel Base Selector] [NULL] [NULL]
        let k_code = crate::gdt::get_kernel_code_selector().0 as u64;
        let u_code = (crate::gdt::get_user_code_selector().0 as u64 - 16) | 3;
        
        let mut star_msr = Msr::new(0xC000_0081);
        let val = (u_code << 48) | (k_code << 32);
        star_msr.write(val);

        // 4. Masque de drapeaux (SFMask) : On coupe les interruptions lors du syscall
        SFMask::write(RFlags::INTERRUPT_FLAG);

        // 5. Initialiser GS_BASE pour pointer sur notre structure de données
        init_gs_base();
        
        // 6. Charger la pile noyau par défaut
        set_kernel_stack(crate::gdt::get_tss_stack_ptr().as_u64());
    }
}

pub fn init_gs_base() {
    unsafe {
        let gs_base_addr = &raw const KERNEL_DATA as u64;
        
        // Set both GS_BASE (user mode) and IA32_KERNEL_GS_BASE (kernel mode)
        GsBase::write(VirtAddr::new(gs_base_addr));
        
        // Set IA32_KERNEL_GS_BASE MSR (0xC000_0102)
        let mut kernel_gs_msr = Msr::new(0xC000_0102);
        kernel_gs_msr.write(gs_base_addr);
    }
}

/// Make KERNEL_DATA (GS_BASE) accessible from user mode. 
/// MUST be called after memory::init_global()
pub fn make_gs_accessible_from_user() {
    unsafe {
        let gs_base_addr = VirtAddr::new(&raw const KERNEL_DATA as u64);
        
        if let Some(phys_offset) = *crate::memory::PHYS_MEM_OFFSET.lock() {
            let _ = crate::memory::force_user_access(phys_offset, gs_base_addr);
        }
    }
}

pub fn set_kernel_stack(stack_addr: u64) {
    unsafe {
        KERNEL_DATA.kernel_stack = stack_addr;
    }
}

#[derive(Clone, Copy)]
enum FdKind { Read, Write }

#[derive(Clone)]
struct FdEntry {
    name: String,
    data: Vec<u8>,
    pos: usize,
    kind: FdKind,
    append: bool,
}

fn err(e: u64) -> u64 { (!e).wrapping_add(1) } // -e as u64
const ENOENT: u64 = 2;
const EACCES: u64 = 13;
const EBADF: u64 = 9;
const EINVAL: u64 = 22;
const EISDIR: u64 = 21;
const ENOTDIR: u64 = 20;
const EFAULT: u64 = 14;
const ENOSYS: u64 = 38;
const EAGAIN: u64 = 11;

static mut LAST_EXIT_CODE: u64 = 0;
pub fn last_exit_code() -> u64 { unsafe { LAST_EXIT_CODE } }

fn map_fs_err(e: &str) -> u64 {
    match e {
        "Permission denied" => err(EACCES),
        "File not found" | "Not found" => err(ENOENT),
        "Is a directory" => err(EISDIR),
        "Not a directory" => err(ENOTDIR),
        "Invalid path" => err(EINVAL),
        _ => err(EINVAL),
    }
}

lazy_static::lazy_static! {
    static ref FD_TABLE: Mutex<Vec<Option<FdEntry>>> = Mutex::new(Vec::new());
}

fn user_slice(ptr: u64, len: u64) -> Option<&'static [u8]> {
    let len = len as usize;
    if len > 4096 { return None; }
    let start = ptr as usize;
    let end = start.checked_add(len)?;
    let user_end = (USER_STACK_TOP as usize).saturating_add(1);
    if start < USER_BASE as usize || end > user_end { return None; }
    Some(unsafe { core::slice::from_raw_parts(ptr as *const u8, len) })
}

fn user_slice_mut(ptr: u64, len: u64) -> Option<&'static mut [u8]> {
    let len = len as usize;
    if len > 4096 { return None; }
    let start = ptr as usize;
    let end = start.checked_add(len)?;
    let user_end = (USER_STACK_TOP as usize).saturating_add(1);
    if start < USER_BASE as usize || end > user_end { return None; }
    Some(unsafe { core::slice::from_raw_parts_mut(ptr as *mut u8, len) })
}

fn is_user_ptr(ptr: u64, len: u64) -> bool {
    if len == 0 { return true; }
    let Some(end) = ptr.checked_add(len - 1) else { return false; };
    let user_end = USER_STACK_TOP;
    ptr >= USER_BASE && end <= user_end
}

fn push_fd(entry: FdEntry) -> u64 {
    let mut t = FD_TABLE.lock();
    for (i, slot) in t.iter_mut().enumerate() {
        if slot.is_none() { *slot = Some(entry); return i as u64; }
    }
    t.push(Some(entry));
    (t.len() - 1) as u64
}

const O_READ: u64 = 0;
const O_WRITE: u64 = 1;
const O_CREATE: u64 = 2;
const O_TRUNC: u64 = 4;
const O_APPEND: u64 = 8;

const SEEK_SET: u64 = 0;
const SEEK_CUR: u64 = 1;
const SEEK_END: u64 = 2;

pub fn set_current_uid(uid: u32) { unsafe { CURRENT_UID = uid; } }
pub fn reset_fds() { FD_TABLE.lock().clear(); }
pub fn set_current_args(args: &str) {
    unsafe {
        let b = args.as_bytes();
        let n = core::cmp::min(b.len(), CURRENT_ARGS.len());
        CURRENT_ARGS[..n].copy_from_slice(&b[..n]);
        CURRENT_ARGS_LEN = n;
    }
}

fn do_exit(code: u64) -> ! {
    unsafe {
        LAST_EXIT_CODE = code;
        let rsp = KERNEL_RETURN_RSP;
        let rip = KERNEL_RETURN_RIP;
        if rsp == 0 || rip == 0 { loop { x86_64::instructions::hlt(); } }
        core::arch::asm!(
            "swapgs",
            "mov rsp, {rsp}",
            "sti",
            "jmp {rip}",
            rsp = in(reg) rsp,
            rip = in(reg) rip,
            options(noreturn)
        );
    }
}

fn map_user_range(start: u64, size: u64, writable: bool) -> Result<(), &'static str> {
    if size == 0 { return Ok(()); }
    let end = start.checked_add(size - 1).ok_or("Overflow")?;
    let first = start & !0xFFF;
    let last = end & !0xFFF;
    let mut addr = first;
    loop {
        unsafe { crate::memory::map_user_page_flags(VirtAddr::new(addr), writable)?; }
        unsafe { core::ptr::write_bytes(addr as *mut u8, 0, 4096); }
        if addr == last { break; }
        addr = addr.checked_add(4096).ok_or("Overflow")?;
    }
    Ok(())
}

fn setup_user_stack(prog: &str, args: &str) -> u64 {
    // Layout (top -> down): strings, padding, argv pointers, argc
    let mut sp = USER_STACK_TOP;
    let mut ptrs: [u64; 16] = [0; 16];
    let mut argc: usize = 0;

    let mut push_str = |s: &str, sp: &mut u64| -> u64 {
        let bytes = s.as_bytes();
        let n = bytes.len() + 1;
        *sp -= n as u64;
        unsafe {
            core::ptr::copy_nonoverlapping(bytes.as_ptr(), *sp as *mut u8, bytes.len());
            *((*sp as *mut u8).add(bytes.len())) = 0;
        }
        *sp
    };

    if !prog.is_empty() && argc < ptrs.len() { ptrs[argc] = push_str(prog, &mut sp); argc += 1; }
    for tok in args.split_whitespace() {
        if argc >= ptrs.len() { break; }
        ptrs[argc] = push_str(tok, &mut sp);
        argc += 1;
    }

    // align to 8, then 16 for ABI (rsp%16==8 at entry after call-like iret frame; we keep simple 16-align)
    sp &= !0xF;
    // argv NULL terminator
    sp -= 8; unsafe { *(sp as *mut u64) = 0; }
    for i in (0..argc).rev() {
        sp -= 8; unsafe { *(sp as *mut u64) = ptrs[i]; }
    }
    let argv_ptr = sp;
    // envp NULL
    sp -= 8; unsafe { *(sp as *mut u64) = 0; }
    // push argv, argc
    sp -= 8; unsafe { *(sp as *mut u64) = argv_ptr; }
    sp -= 8; unsafe { *(sp as *mut u64) = argc as u64; }
    // ensure 16-byte alignment
    if sp % 16 != 0 { sp -= 8; unsafe { *(sp as *mut u64) = 0; } }
    sp
}

/// Charge un binaire flat en mémoire user et l'exécute en Ring 3.
pub fn exec_flat_binary(bytes: &[u8], uid: u32) -> Result<(), &'static str> {
    exec_flat_binary_with_args(bytes, uid, "", "")
}

pub fn exec_flat_binary_with_args(bytes: &[u8], uid: u32, prog: &str, args: &str) -> Result<(), &'static str> {
    if bytes.is_empty() { return Err("Empty binary"); }
    if bytes.len() > USER_MAX_BYTES { return Err("Binary too large"); }

    map_user_range(USER_CODE_BASE, bytes.len() as u64, true)?;
    unsafe { core::ptr::copy_nonoverlapping(bytes.as_ptr(), USER_CODE_BASE as *mut u8, bytes.len()); }

    for i in 0..USER_STACK_PAGES {
        let addr = VirtAddr::new(USER_STACK_TOP - (i + 1) * 4096);
        unsafe { crate::memory::map_user_page_flags(addr, true)?; }
        unsafe { core::ptr::write_bytes(addr.as_mut_ptr::<u8>(), 0, 4096); }
    }

    reset_fds();
    set_current_uid(uid);
    set_current_args(args);
    let sp = setup_user_stack(prog, args);
    unsafe { jump_to_user(USER_CODE_BASE, sp); }
    Ok(())
}

fn rd_u16(b: &[u8], o: usize) -> Option<u16> { Some(u16::from_le_bytes(b.get(o..o+2)?.try_into().ok()?)) }
fn rd_u32(b: &[u8], o: usize) -> Option<u32> { Some(u32::from_le_bytes(b.get(o..o+4)?.try_into().ok()?)) }
fn rd_u64(b: &[u8], o: usize) -> Option<u64> { Some(u64::from_le_bytes(b.get(o..o+8)?.try_into().ok()?)) }

/// Charge un ELF64 little-endian x86_64 depuis le FS et l'exécute en Ring 3.
pub fn exec_elf_binary(bytes: &[u8], uid: u32) -> Result<(), &'static str> {
    if bytes.len() < 64 { return Err("ELF too small"); }
    if &bytes[0..4] != b"\x7FELF" { return Err("Not an ELF"); }
    if bytes[4] != 2 || bytes[5] != 1 { return Err("Not ELF64 LE"); }
    if rd_u16(bytes, 16) != Some(2) { return Err("Not executable ELF"); }
    if rd_u16(bytes, 18) != Some(0x3E) { return Err("Not x86_64 ELF"); }

    let entry = rd_u64(bytes, 24).ok_or("Bad ELF")?;
    let phoff = rd_u64(bytes, 32).ok_or("Bad ELF")? as usize;
    let phentsize = rd_u16(bytes, 54).ok_or("Bad ELF")? as usize;
    let phnum = rd_u16(bytes, 56).ok_or("Bad ELF")? as usize;
    if phentsize < 56 || phnum == 0 { return Err("Bad ELF phdr"); }

    let mut loaded = false;
    for i in 0..phnum {
        let off = phoff.checked_add(i.checked_mul(phentsize).ok_or("Overflow")?).ok_or("Overflow")?;
        let p_type = rd_u32(bytes, off).ok_or("Bad phdr")?;
        if p_type != 1 { continue; } // PT_LOAD
        let p_offset = rd_u64(bytes, off + 8).ok_or("Bad phdr")? as usize;
        let p_vaddr = rd_u64(bytes, off + 16).ok_or("Bad phdr")?;
        let p_filesz = rd_u64(bytes, off + 32).ok_or("Bad phdr")? as usize;
        let p_memsz = rd_u64(bytes, off + 40).ok_or("Bad phdr")? as usize;
        if p_memsz == 0 { continue; }
        if p_filesz > p_memsz { return Err("Bad segment sizes"); }
        if p_vaddr < USER_BASE || p_vaddr.checked_add(p_memsz as u64).ok_or("Overflow")? > USER_DATA_BASE {
            return Err("Segment outside user range");
        }
        let src_end = p_offset.checked_add(p_filesz).ok_or("Overflow")?;
        if src_end > bytes.len() { return Err("Segment out of file"); }
        let p_flags = rd_u32(bytes, off + 4).ok_or("Bad phdr")?;
        let writable = (p_flags & 0x2) != 0; // PF_W

        map_user_range(p_vaddr, p_memsz as u64, writable)?;
        unsafe {
            core::ptr::copy_nonoverlapping(bytes.as_ptr().add(p_offset), p_vaddr as *mut u8, p_filesz);
            if p_memsz > p_filesz {
                core::ptr::write_bytes((p_vaddr as *mut u8).add(p_filesz), 0, p_memsz - p_filesz);
            }
        }
        loaded = true;
    }

    if !loaded { return Err("No PT_LOAD segment"); }
    if entry < USER_BASE || entry >= USER_DATA_BASE { return Err("Bad entrypoint"); }

    for i in 0..USER_STACK_PAGES {
        let addr = VirtAddr::new(USER_STACK_TOP - (i + 1) * 4096);
        unsafe { crate::memory::map_user_page_flags(addr, true)?; }
        unsafe { core::ptr::write_bytes(addr.as_mut_ptr::<u8>(), 0, 4096); }
    }

    reset_fds();
    set_current_uid(uid);
    let sp = setup_user_stack("<elf>", "");
    unsafe { jump_to_user(entry, sp); }
    Ok(())
}

pub fn exec_elf_binary_with_args(bytes: &[u8], uid: u32, prog: &str, args: &str) -> Result<(), &'static str> {
    // reuse loader by setting args after load; simplest: inline by calling exec_elf_binary then override stack not possible.
    // so duplicate minimal: call exec_elf_binary core? easier: set args and call a specialized loader copy.
    // pragmatic: set args and use existing loader but patch stack after mapping by jumping via wrapper below.
    set_current_args(args);
    if bytes.len() < 64 { return Err("ELF too small"); }
    if &bytes[0..4] != b"\x7FELF" { return Err("Not an ELF"); }
    if bytes[4] != 2 || bytes[5] != 1 { return Err("Not ELF64 LE"); }
    if rd_u16(bytes, 16) != Some(2) { return Err("Not executable ELF"); }
    if rd_u16(bytes, 18) != Some(0x3E) { return Err("Not x86_64 ELF"); }
    let entry = rd_u64(bytes, 24).ok_or("Bad ELF")?;
    let phoff = rd_u64(bytes, 32).ok_or("Bad ELF")? as usize;
    let phentsize = rd_u16(bytes, 54).ok_or("Bad ELF")? as usize;
    let phnum = rd_u16(bytes, 56).ok_or("Bad ELF")? as usize;
    if phentsize < 56 || phnum == 0 { return Err("Bad ELF phdr"); }
    let mut loaded = false;
    for i in 0..phnum {
        let off = phoff.checked_add(i.checked_mul(phentsize).ok_or("Overflow")?).ok_or("Overflow")?;
        let p_type = rd_u32(bytes, off).ok_or("Bad phdr")?;
        if p_type != 1 { continue; }
        let p_offset = rd_u64(bytes, off + 8).ok_or("Bad phdr")? as usize;
        let p_vaddr = rd_u64(bytes, off + 16).ok_or("Bad phdr")?;
        let p_filesz = rd_u64(bytes, off + 32).ok_or("Bad phdr")? as usize;
        let p_memsz = rd_u64(bytes, off + 40).ok_or("Bad phdr")? as usize;
        if p_memsz == 0 { continue; }
        if p_filesz > p_memsz { return Err("Bad segment sizes"); }
        if p_vaddr < USER_BASE || p_vaddr.checked_add(p_memsz as u64).ok_or("Overflow")? > USER_DATA_BASE { return Err("Segment outside user range"); }
        let src_end = p_offset.checked_add(p_filesz).ok_or("Overflow")?;
        if src_end > bytes.len() { return Err("Segment out of file"); }
        let p_flags = rd_u32(bytes, off + 4).ok_or("Bad phdr")?;
        let writable = (p_flags & 0x2) != 0;
        map_user_range(p_vaddr, p_memsz as u64, writable)?;
        unsafe {
            core::ptr::copy_nonoverlapping(bytes.as_ptr().add(p_offset), p_vaddr as *mut u8, p_filesz);
            if p_memsz > p_filesz { core::ptr::write_bytes((p_vaddr as *mut u8).add(p_filesz), 0, p_memsz - p_filesz); }
        }
        loaded = true;
    }
    if !loaded { return Err("No PT_LOAD segment"); }
    if entry < USER_BASE || entry >= USER_DATA_BASE { return Err("Bad entrypoint"); }
    for i in 0..USER_STACK_PAGES {
        let addr = VirtAddr::new(USER_STACK_TOP - (i + 1) * 4096);
        unsafe { crate::memory::map_user_page_flags(addr, true)?; }
        unsafe { core::ptr::write_bytes(addr.as_mut_ptr::<u8>(), 0, 4096); }
    }
    reset_fds();
    set_current_uid(uid);
    let sp = setup_user_stack(prog, args);
    unsafe { jump_to_user(entry, sp); }
    Ok(())
}

pub fn exec_from_path_with_args(path: &str, args: &str, uid: u32) -> Result<(), &'static str> {
    let bytes = crate::fs::FS.lock().read_file_bytes(path, uid)?;
    if bytes.starts_with(b"\x7FELF") {
        exec_elf_binary_with_args(&bytes, uid, path, args)
    } else {
        exec_flat_binary_with_args(&bytes, uid, path, args)
    }
}

pub fn exec_from_path(path: &str, uid: u32) -> Result<(), &'static str> {
    exec_from_path_with_args(path, "", uid)
}

#[no_mangle]
pub extern "C" fn syscall_handler(syscall_id: u64, arg1: u64, arg2: u64, arg3: u64) -> u64 {
    match syscall_id {
        // SYS_EXIT(code)
        0 => do_exit(arg1),

        // SYS_WRITE(fd, ptr, len)
        1 => {
            let (fd, ptr, len) = if arg1 == 1 || arg1 == 2 { (arg1 as i64, arg2, arg3) } else { (-1, arg1, arg2) };
            let Some(bytes) = user_slice(ptr, len) else { return err(EFAULT); };
            if fd == 1 || fd == 2 || fd == -1 {
                if let Ok(s) = core::str::from_utf8(bytes) {
                    use crate::vga_buffer::WRITER;
                    WRITER.lock().write_string(s);
                } else {
                    use crate::vga_buffer::WRITER;
                    let mut w = WRITER.lock();
                    for &b in bytes { w.write_byte(if (0x20..=0x7e).contains(&b) || b == b'\n' { b } else { b'.' }); }
                }
                return bytes.len() as u64;
            }
            let mut t = FD_TABLE.lock();
            let Some(slot) = t.get_mut(fd as usize).and_then(|s| s.as_mut()) else { return err(EBADF); };
            if !matches!(slot.kind, FdKind::Write) { return err(EACCES); }
            if slot.append { slot.pos = slot.data.len(); }
            let end = slot.pos.saturating_add(bytes.len());
            if end > slot.data.len() { slot.data.resize(end, 0); }
            slot.data[slot.pos..end].copy_from_slice(bytes);
            slot.pos = end;
            bytes.len() as u64
        }

        // SYS_READ(fd, ptr, len) -> n
        2 => {
            let fd = arg1 as usize;
            let Some(buf) = user_slice_mut(arg2, arg3) else { return err(EFAULT); };
            let mut t = FD_TABLE.lock();
            let Some(slot) = t.get_mut(fd).and_then(|s| s.as_mut()) else { return err(EBADF); };
            if !matches!(slot.kind, FdKind::Read) { return err(EACCES); }
            let remaining = slot.data.len().saturating_sub(slot.pos);
            let n = core::cmp::min(remaining, buf.len());
            buf[..n].copy_from_slice(&slot.data[slot.pos..slot.pos + n]);
            slot.pos += n;
            n as u64
        }

        // SYS_OPEN(path_ptr, path_len, flags) -> fd
        3 => {
            let Some(bytes) = user_slice(arg1, arg2) else { return err(EFAULT); };
            let Ok(path) = core::str::from_utf8(bytes) else { return err(EINVAL); };
            let flags = arg3;
            let uid = unsafe { CURRENT_UID };
            let wants_write = flags & (O_WRITE|O_CREATE|O_TRUNC|O_APPEND) != 0;
            if wants_write {
                let initial = if flags & O_TRUNC != 0 { Vec::new() } else {
                    match crate::fs::FS.lock().read_file_bytes(path, uid) {
                        Ok(v) => v,
                        Err("File not found") | Err("Not found") => Vec::new(),
                        Err(e) => return map_fs_err(e),
                    }
                };
                if flags & O_CREATE != 0 || flags & O_TRUNC != 0 {
                    if let Err(e) = crate::fs::FS.lock().write_file_bytes(path, &initial, uid) { return map_fs_err(e); }
                } else if let Err(e) = crate::fs::FS.lock().read_file_bytes(path, uid) {
                    return map_fs_err(e);
                }
                let append = flags & O_APPEND != 0;
                let pos = if append { initial.len() } else { 0 };
                push_fd(FdEntry { name: String::from(path), data: initial, pos, kind: FdKind::Write, append })
            } else {
                match crate::fs::FS.lock().read_file_bytes(path, uid) {
                    Ok(data) => push_fd(FdEntry { name: String::from(path), data, pos: 0, kind: FdKind::Read, append: false }),
                    Err(e) => map_fs_err(e),
                }
            }
        }

        // SYS_CLOSE(fd)
        4 => {
            let fd = arg1 as usize;
            let mut t = FD_TABLE.lock();
            let Some(slot) = t.get_mut(fd).and_then(|s| s.take()) else { return err(EBADF); };
            if matches!(slot.kind, FdKind::Write) {
                let uid = unsafe { CURRENT_UID };
                if let Err(e) = crate::fs::FS.lock().write_file_bytes(&slot.name, &slot.data, uid) { return map_fs_err(e); }
            }
            0
        }

        // SYS_GETCWD(ptr,len) -> n
        5 => {
            let Some(buf) = user_slice_mut(arg1, arg2) else { return err(EFAULT); };
            let cwd = crate::fs::FS.lock().cwd_path();
            let bytes = cwd.as_bytes();
            let n = core::cmp::min(bytes.len(), buf.len());
            buf[..n].copy_from_slice(&bytes[..n]);
            n as u64
        }

        // SYS_UNLINK(path_ptr,len)
        6 => {
            let Some(bytes) = user_slice(arg1, arg2) else { return err(EFAULT); };
            let Ok(path) = core::str::from_utf8(bytes) else { return err(EINVAL); };
            let uid = unsafe { CURRENT_UID };
            match crate::fs::FS.lock().remove_file(path, uid) {
                Ok(()) => 0,
                Err(e) => map_fs_err(e),
            }
        }

        // SYS_MKDIR(path_ptr,len)
        7 => {
            let Some(bytes) = user_slice(arg1, arg2) else { return err(EFAULT); };
            let Ok(path) = core::str::from_utf8(bytes) else { return err(EINVAL); };
            let uid = unsafe { CURRENT_UID };
            match crate::fs::FS.lock().room(path, uid) {
                Ok(()) => 0,
                Err(e) => map_fs_err(e),
            }
        }

        // SYS_STAT(path_ptr,path_len,out_ptr,out_len) -> 0
        // out: u16 mode, u16 kind(1=file,2=dir), u32 uid, u64 size
        8 => {
            let Some(path_b) = user_slice(arg1, arg2) else { return err(EFAULT); };
            let Ok(path) = core::str::from_utf8(path_b) else { return err(EINVAL); };
            let Some(out) = user_slice_mut(arg3, 16) else { return err(EFAULT); };
            let uid = unsafe { CURRENT_UID };
            match crate::fs::FS.lock().stat(path, uid) {
                Ok((mode, owner, size, kind)) => {
                    out[0..2].copy_from_slice(&mode.to_le_bytes());
                    out[2..4].copy_from_slice(&(kind as u16).to_le_bytes());
                    out[4..8].copy_from_slice(&owner.to_le_bytes());
                    out[8..16].copy_from_slice(&size.to_le_bytes());
                    0
                }
                Err(e) => map_fs_err(e),
            }
        }

        // SYS_LSEEK(fd, offset, whence) -> new_pos
        9 => {
            let fd = arg1 as usize;
            let offset = arg2 as i64;
            let whence = arg3;
            let mut t = FD_TABLE.lock();
            let Some(slot) = t.get_mut(fd).and_then(|s| s.as_mut()) else { return err(EBADF); };
            let base: i64 = match whence {
                SEEK_SET => 0,
                SEEK_CUR => slot.pos as i64,
                SEEK_END => slot.data.len() as i64,
                _ => return err(EINVAL),
            };
            let Some(npos) = base.checked_add(offset) else { return err(EINVAL); };
            if npos < 0 { return err(EINVAL); }
            let npos = npos as usize;
            if npos > slot.data.len() && matches!(slot.kind, FdKind::Write) {
                slot.data.resize(npos, 0);
            }
            slot.pos = core::cmp::min(npos, slot.data.len());
            slot.pos as u64
        }

        // SYS_GETARGS(ptr,len) -> n
        10 => {
            let Some(buf) = user_slice_mut(arg1, arg2) else { return err(EFAULT); };
            let n = unsafe { core::cmp::min(CURRENT_ARGS_LEN, buf.len()) };
            unsafe { buf[..n].copy_from_slice(&CURRENT_ARGS[..n]); }
            n as u64
        }

        // SYS_TIME(ms_ptr, ticks_ptr) -> 0 (writes u64s if non-null)
        13 => {
            let ms = crate::interrupts::uptime_ms();
            let tk = crate::interrupts::ticks();
            if arg1 != 0 {
                if !is_user_ptr(arg1, 8) { return err(EFAULT); }
                unsafe { *(arg1 as *mut u64) = ms; }
            }
            if arg2 != 0 {
                if !is_user_ptr(arg2, 8) { return err(EFAULT); }
                unsafe { *(arg2 as *mut u64) = tk; }
            }
            0
        }

        // SYS_YIELD() -> 0 (cooperative hint; also returns to scheduler on timer preempt later)
        14 => { x86_64::instructions::hlt(); 0 }

        // SYS_IPC_PUB_SENSOR(val) -> 0/1
        15 => { if crate::ipc::publish_sensor((arg1 & 0xFFFF) as u16) { 0 } else { err(EAGAIN) } }

        // SYS_IPC_POP_ACTUATOR(ptr_u16) -> 0 or EAGAIN
        16 => {
            if !is_user_ptr(arg1, 2) { return err(EFAULT); }
            match crate::ipc::read_actuator() {
                Some(v) => { unsafe { *(arg1 as *mut u16) = v; } 0 }
                None => err(EAGAIN),
            }
        }

        // SYS_ML_INFER(sensor,setpoint) -> result (i32 as u64 bits)
        17 => {
            let r = crate::ml::infer(arg1 as i32, arg2 as i32);
            (r as i64 as u64)
        }

        // SYS_CHDIR(path_ptr,len)
        11 => {
            let Some(bytes) = user_slice(arg1, arg2) else { return err(EFAULT); };
            let Ok(path) = core::str::from_utf8(bytes) else { return err(EINVAL); };
            let uid = unsafe { CURRENT_UID };
            match crate::fs::FS.lock().open(path, uid) { Ok(()) => 0, Err(e) => map_fs_err(e) }
        }

        // SYS_RENAME(ptr,len) buffer "old\0new"
        12 => {
            let Some(bytes) = user_slice(arg1, arg2) else { return err(EFAULT); };
            let mut it = bytes.splitn(2, |&b| b == 0);
            let old = core::str::from_utf8(it.next().unwrap_or(&[])).unwrap_or("");
            let newn = core::str::from_utf8(it.next().unwrap_or(&[])).unwrap_or("");
            if old.is_empty() || newn.is_empty() { return err(EINVAL); }
            let uid = unsafe { CURRENT_UID };
            match crate::fs::FS.lock().rename_path(old, newn, uid) { Ok(()) => 0, Err(e) => map_fs_err(e) }
        }

        _ => err(ENOSYS),
    }
}

/// Saute dans l'espace utilisateur et revient au shell quand SYS_EXIT est appelé.
pub unsafe fn jump_to_user(code_ptr: u64, stack_ptr: u64) {
    let code_sel = (crate::gdt::get_user_code_selector().0 | 0x3) as u64;
    let data_sel = (crate::gdt::get_user_data_selector().0 | 0x3) as u64;

    core::arch::asm!(
        r#"
        lea rax, [rip + 2f]
        mov [rip + {ret_rip}], rax
        mov [rip + {ret_rsp}], rsp
        cli
        push {data_sel}
        push {stack_ptr}
        pushfq
        pop rax
        or rax, 0x200
        push rax
        push {code_sel}
        push {code_ptr}
        iretq
        2:
        sti
        "#,
        data_sel = in(reg) data_sel,
        stack_ptr = in(reg) stack_ptr,
        code_sel = in(reg) code_sel,
        code_ptr = in(reg) code_ptr,
        ret_rip = sym KERNEL_RETURN_RIP,
        ret_rsp = sym KERNEL_RETURN_RSP,
        out("rax") _,
        clobber_abi("sysv64"),
    );
}

extern "C" {
    fn syscall_entry();
}