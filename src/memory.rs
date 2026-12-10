use x86_64::{
    structures::paging::{PageTable, OffsetPageTable, PhysFrame, Size4KiB, FrameAllocator, PageTableFlags, Page, Mapper, mapper::MapToError},
    VirtAddr, PhysAddr,
};
use bootloader::bootinfo::{MemoryMap, MemoryRegionType};
use spin::Mutex;
use crate::serial_println;

// Stockage global pour le shell et les drivers
pub static MAPPER: Mutex<Option<OffsetPageTable<'static>>> = Mutex::new(None);
pub static PHYS_MEM_OFFSET: Mutex<Option<VirtAddr>> = Mutex::new(None);
pub static FRAME_ALLOCATOR: Mutex<Option<BootInfoFrameAllocator>> = Mutex::new(None);

/// Initialise le système de mémoire global.
pub unsafe fn init_global(physical_memory_offset: VirtAddr) {
    let level_4_table = active_level_4_table(physical_memory_offset);
    
    // On initialise le mapper
    let mapper = OffsetPageTable::new(level_4_table, physical_memory_offset);
    *MAPPER.lock() = Some(mapper);
    
    // On sauvegarde l'offset pour force_user_access plus tard
    *PHYS_MEM_OFFSET.lock() = Some(physical_memory_offset);
}

/// Mappe une page user. Si déjà mappée, force les flags demandés.
pub unsafe fn map_user_page_flags(addr: VirtAddr, writable: bool) -> Result<(), &'static str> {
    let mut mapper_lock = MAPPER.lock();
    let mapper = mapper_lock.as_mut().ok_or("Mapper not initialized")?;
    let mut fa_lock = FRAME_ALLOCATOR.lock();
    let frame_allocator = fa_lock.as_mut().ok_or("Frame allocator not initialized")?;
    let page: Page<Size4KiB> = Page::containing_address(addr);
    let mut flags = PageTableFlags::PRESENT | PageTableFlags::USER_ACCESSIBLE;
    if writable { flags |= PageTableFlags::WRITABLE; }

    if mapper.translate_page(page).is_ok() {
        let phys_off = PHYS_MEM_OFFSET.lock().ok_or("No phys offset")?;
        let _ = force_user_access_flags(phys_off, addr, writable);
        return Ok(());
    }

    let frame = frame_allocator.allocate_frame().ok_or("No free frame")?;
    match mapper.map_to(page, frame, flags, frame_allocator) {
        Ok(flush) => { flush.flush(); Ok(()) }
        Err(MapToError::PageAlreadyMapped(_)) => {
            let phys_off = PHYS_MEM_OFFSET.lock().ok_or("No phys offset")?;
            let _ = force_user_access_flags(phys_off, addr, writable);
            Ok(())
        }
        Err(MapToError::FrameAllocationFailed) => Err("Frame allocation failed"),
        Err(MapToError::ParentEntryHugePage) => Err("Huge page in path"),
    }
}

pub unsafe fn map_user_page(addr: VirtAddr) -> Result<(), &'static str> {
    map_user_page_flags(addr, true)
}

/// Récupère la table de niveau 4 active.
unsafe fn active_level_4_table(physical_memory_offset: VirtAddr) -> &'static mut PageTable {
    use x86_64::registers::control::Cr3;
    let (level_4_table_frame, _) = Cr3::read();
    let phys = level_4_table_frame.start_address();
    let virt = physical_memory_offset + phys.as_u64();
    let page_table_ptr: *mut PageTable = virt.as_mut_ptr();
    &mut *page_table_ptr
}

/// Force l'accès User Mode en parcourant toute la hiérarchie (P4 -> P1).
pub unsafe fn force_user_access_flags(physical_memory_offset: VirtAddr, addr: VirtAddr, writable: bool) -> bool {
    let mut table = active_level_4_table(physical_memory_offset);

    let indexes = [addr.p4_index(), addr.p3_index(), addr.p2_index(), addr.p1_index()];

    for (level, &index) in indexes.iter().enumerate() {
        let entry = &mut table[index];
        if !entry.flags().contains(PageTableFlags::PRESENT) {
            serial_println!("[MEMORY] Warning: Page table entry at level {} not present for addr {:#x}", level, addr);
            return false;
        }
        let mut flags = entry.flags();
        flags |= PageTableFlags::USER_ACCESSIBLE;
        // Keep upper levels writable for table walk; apply requested W on leaf.
        if level < 3 || writable { flags |= PageTableFlags::WRITABLE; }
        else { flags.remove(PageTableFlags::WRITABLE); }
        entry.set_flags(flags);

        if level < 3 {
            match entry.frame() {
                Ok(frame) => {
                    let next_table_virt = physical_memory_offset + frame.start_address().as_u64();
                    table = &mut *(next_table_virt.as_mut_ptr::<PageTable>());
                }
                Err(_) => {
                    serial_println!("[MEMORY] Error: Could not get frame at level {}", level);
                    return false;
                }
            }
        }
    }
    use x86_64::instructions::tlb;
    tlb::flush(addr);
    true
}

pub unsafe fn force_user_access(physical_memory_offset: VirtAddr, addr: VirtAddr) -> bool {
    force_user_access_flags(physical_memory_offset, addr, true)
}

// --- ALLOCATEUR DE FRAMES ---

pub struct BootInfoFrameAllocator {
    memory_map: &'static MemoryMap,
    next: usize,
}

impl BootInfoFrameAllocator {
    pub unsafe fn init(memory_map: &'static MemoryMap) -> Self {
        BootInfoFrameAllocator { memory_map, next: 0 }
    }

    fn usable_frames(&self) -> impl Iterator<Item = PhysFrame> {
        let regions = self.memory_map.iter();
        let usable_regions = regions.filter(|r| r.region_type == MemoryRegionType::Usable);
        let addr_ranges = usable_regions.map(|r| r.range.start_addr()..r.range.end_addr());
        let frame_addresses = addr_ranges.flat_map(|r| r.step_by(4096));
        frame_addresses.map(|addr| PhysFrame::containing_address(PhysAddr::new(addr)))
    }
}

unsafe impl FrameAllocator<Size4KiB> for BootInfoFrameAllocator {
    fn allocate_frame(&mut self) -> Option<PhysFrame> {
        let frame = self.usable_frames().nth(self.next);
        self.next += 1;
        frame
    }
}