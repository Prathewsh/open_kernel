#![no_main]
#![no_std]

use bootloader_api::{
    BootInfo, FrameBufferInfo, ImageInfo, MemoryMap, MemoryRegion, MemoryRegionRange,
    MemoryRegionType, PixelFormat as BootPixelFormat,
};
use uefi::prelude::*;
use uefi::proto::console::gop::{GraphicsOutput, PixelFormat};
use uefi::proto::media::file::{File, FileAttribute, FileInfo, FileMode};
use uefi::proto::media::fs::SimpleFileSystem;
use uefi_services::println;

#[entry]
fn efi_main(handle: Handle, mut system_table: SystemTable<Boot>) -> Status {
    uefi_services::init(&mut system_table).unwrap();
    let (desktop, requested_resolution) = choose_mode(&mut system_table);
    println!("  Loading Open Os (open_kernel)...");

    // Get the boot services instance
    let boot_services = system_table.boot_services();

    // Open the simple file system protocol on the device the bootloader was loaded from
    let sfs_handle = boot_services
        .get_handle_for_protocol::<SimpleFileSystem>()
        .unwrap();

    let mut sfs = boot_services
        .open_protocol_exclusive::<SimpleFileSystem>(sfs_handle)
        .unwrap();

    // Open the root directory
    let mut root_dir = sfs.open_volume().unwrap();

    // Attempt to open the kernel file (assuming it's named 'kernel.elf' in the root)
    let file = match root_dir.open(
        cstr16!("kernel.elf"),
        FileMode::Read,
        FileAttribute::empty(),
    ) {
        Ok(f) => f,
        Err(_) => {
            println!("Failed to find kernel.elf. Ensure the kernel is present in the EFI partition root.");
            return Status::NOT_FOUND;
        }
    };

    let mut file = match file.into_type().unwrap() {
        uefi::proto::media::file::FileType::Regular(f) => f,
        _ => {
            println!("kernel.elf is not a regular file!");
            return Status::INVALID_PARAMETER;
        }
    };

    extern crate alloc;
    use alloc::vec;
    use core::slice;
    use uefi::table::boot::{AllocateType, MemoryType};

    let mut info_buf = vec![0; 1024];
    let info = file.get_info::<FileInfo>(&mut info_buf).unwrap();
    let file_size = info.file_size() as usize;

    let mut elf_buf = vec![0; file_size];
    let bytes_read = file.read(&mut elf_buf).unwrap();
    if bytes_read != file_size {
        println!(
            "Failed to read kernel.elf completely: expected {} bytes, got {}",
            file_size, bytes_read
        );
        return Status::DEVICE_ERROR;
    }

    let elf_file = xmas_elf::ElfFile::new(&elf_buf).expect("Failed to parse ELF");

    // First pass: find the total physical address range across all LOAD segments
    let mut load_min: u64 = u64::MAX;
    let mut load_max: u64 = 0;
    for ph in elf_file.program_iter() {
        if let xmas_elf::program::Type::Load = ph.get_type().unwrap() {
            let start = ph.physical_addr();
            let end = start + ph.mem_size();
            if start < load_min {
                load_min = start;
            }
            if end > load_max {
                load_max = end;
            }
        }
    }

    if load_min >= load_max {
        println!("No LOAD segments found!");
        return Status::NOT_FOUND;
    }

    // Page-align: round down start, round up end
    let alloc_start = load_min & !0xFFF;
    let alloc_end = (load_max + 0xFFF) & !0xFFF;
    let total_pages = ((alloc_end - alloc_start) / 0x1000) as usize;

    let alloc_addr = boot_services
        .allocate_pages(
            AllocateType::Address(alloc_start),
            MemoryType::LOADER_DATA,
            total_pages,
        )
        .expect("Failed to allocate pages for kernel");

    // Zero the entire allocated region
    unsafe {
        core::ptr::write_bytes(alloc_addr as *mut u8, 0, total_pages * 0x1000);
    }

    // Second pass: copy each LOAD segment's file data into the allocated region
    for ph in elf_file.program_iter() {
        if let xmas_elf::program::Type::Load = ph.get_type().unwrap() {
            let p_paddr = ph.physical_addr();
            let p_filesz = ph.file_size() as usize;
            let p_memsz = ph.mem_size();

            if p_memsz == 0 {
                continue;
            }

            let offset = ph.offset() as usize;
            let src = &elf_buf[offset..offset + p_filesz];
            unsafe {
                let dst = slice::from_raw_parts_mut(p_paddr as *mut u8, p_filesz);
                dst.copy_from_slice(src);
            }
        }
    }

    let entry_point = elf_file.header.pt2.entry_point();

    let wallpapers = [
        load_wallpaper(&mut root_dir, boot_services, cstr16!("light.wall")),
        load_wallpaper(&mut root_dir, boot_services, cstr16!("dark.wall")),
    ];
    // Drop file system handles to release the borrow on boot_services
    drop(file);
    drop(root_dir);
    drop(sfs);

    let gop_handle = boot_services
        .get_handle_for_protocol::<GraphicsOutput>()
        .expect("Graphics Output Protocol not found");
    let mut gop = boot_services
        .open_protocol_exclusive::<GraphicsOutput>(gop_handle)
        .expect("Failed to open Graphics Output Protocol");
    let requested = requested_resolution.unwrap_or((1920, 1080));
    let selected_mode = gop.modes().find(|mode| {
        mode.info().resolution() == requested
            && matches!(
                mode.info().pixel_format(),
                PixelFormat::Rgb | PixelFormat::Bgr
            )
    });
    if let Some(mode) = selected_mode {
        if gop.set_mode(&mode).is_err() {
            println!("Using firmware display resolution");
        }
    }
    let mode_info = gop.current_mode_info();
    let (width, height) = mode_info.resolution();
    let pixel_format = match mode_info.pixel_format() {
        PixelFormat::Rgb => BootPixelFormat::Rgb,
        PixelFormat::Bgr => BootPixelFormat::Bgr,
        other => panic!("Unsupported GOP pixel format: {:?}", other),
    };
    let framebuffer_info = {
        let mut framebuffer = gop.frame_buffer();
        FrameBufferInfo {
            back_buffer: boot_services
                .allocate_pages(
                    AllocateType::AnyPages,
                    MemoryType::LOADER_DATA,
                    (mode_info.stride() * height * 4 + 4095) / 4096,
                )
                .expect("desktop back buffer"),
            address: framebuffer.as_mut_ptr() as u64,
            byte_len: framebuffer.size(),
            width,
            height,
            stride: mode_info.stride(),
            pixel_format,
        }
    };
    drop(gop);

    let (_system_table, memory_map) = system_table.exit_boot_services();

    // Populate BootInfo
    static mut BOOT_INFO: BootInfo = BootInfo {
        memory_map: MemoryMap::new(),
        physical_memory_offset: 0, // In a real scenario, this is where we map all physical memory
        framebuffer: FrameBufferInfo::empty(),
        desktop: false,
        wallpapers: [ImageInfo::empty(); 2],
    };

    unsafe {
        let boot_info_ptr = core::ptr::addr_of_mut!(BOOT_INFO);
        let boot_info = &mut *boot_info_ptr;
        boot_info.framebuffer = framebuffer_info;
        boot_info.desktop = desktop;
        boot_info.wallpapers = wallpapers;

        for desc in memory_map.entries() {
            let region_type = match desc.ty {
                uefi::table::boot::MemoryType::CONVENTIONAL => MemoryRegionType::Usable,
                _ => MemoryRegionType::Reserved,
            };
            boot_info.memory_map.add_region(MemoryRegion {
                range: MemoryRegionRange {
                    start_addr: desc.phys_start,
                    end_addr: desc.phys_start + desc.page_count * 4096,
                },
                region_type,
            });
        }

        // Jump to the kernel entry point
        let kernel_entry: extern "sysv64" fn(&'static mut BootInfo) -> ! =
            core::mem::transmute(entry_point as usize);
        kernel_entry(boot_info);
    }
}

fn load_wallpaper(
    root: &mut uefi::proto::media::file::Directory,
    services: &uefi::table::boot::BootServices,
    path: &uefi::CStr16,
) -> ImageInfo {
    use uefi::table::boot::{AllocateType, MemoryType};
    let mut load = || -> Option<ImageInfo> {
        let mut file = match root
            .open(path, FileMode::Read, FileAttribute::empty())
            .ok()?
            .into_type()
            .ok()?
        {
            uefi::proto::media::file::FileType::Regular(file) => file,
            _ => return None,
        };
        let mut metadata = [0; 512];
        let size = file.get_info::<FileInfo>(&mut metadata).ok()?.file_size() as usize;
        let mut header = [0u8; 8];
        if file.read(&mut header).ok()? != 8 {
            return None;
        }
        let width = u32::from_le_bytes(header[..4].try_into().ok()?) as usize;
        let height = u32::from_le_bytes(header[4..].try_into().ok()?) as usize;
        if width == 0 || height == 0 || width > 8192 || height > 8192 {
            return None;
        }
        let bytes = width.checked_mul(height)?.checked_mul(3)?;
        if bytes > 64 * 1024 * 1024 || size != bytes + 8 {
            return None;
        }
        let pages = (bytes + 4095) / 4096;
        let address = services
            .allocate_pages(AllocateType::AnyPages, MemoryType::LOADER_DATA, pages)
            .ok()?;
        let pixels = unsafe { core::slice::from_raw_parts_mut(address as *mut u8, bytes) };
        let mut read = 0;
        while read < bytes {
            match file.read(&mut pixels[read..]) {
                Ok(n) if n > 0 => read += n,
                _ => {
                    let _ = services.free_pages(address, pages);
                    return None;
                }
            }
        }
        Some(ImageInfo {
            address,
            width,
            height,
        })
    };
    load().unwrap_or_else(|| {
        println!("Wallpaper fallback: {}", path);
        ImageInfo::empty()
    })
}

fn choose_mode(system: &mut SystemTable<Boot>) -> (bool, Option<(usize, usize)>) {
    use uefi::proto::console::text::Key;
    let _ = system.stdout().clear();
    println!("\n  Open Os   /   UEFI\n");
    println!("  [1]  Desktop");
    println!("  [2]  Terminal");
    println!("  [3]  Hardware display resolution\n");
    println!("  Starting Desktop in 3 seconds...\n");
    for _ in 0..60 {
        if let Ok(Some(Key::Printable(key))) = system.stdin().read_key() {
            match char::from(key) {
                '1' | '\r' => return (true, None),
                '2' => return (false, None),
                '3' => return (true, choose_resolution(system)),
                _ => {}
            }
        }
        system.boot_services().stall(50_000);
    }
    (true, None)
}

// Set actual hardware modes while UEFI boot services and GOP are available.
fn choose_resolution(system: &mut SystemTable<Boot>) -> Option<(usize, usize)> {
    use uefi::proto::console::text::Key;
    let mut available = [None; 8];
    let mut count = 0;
    {
        let services = system.boot_services();
        let handle = services.get_handle_for_protocol::<GraphicsOutput>().ok()?;
        let gop = services
            .open_protocol_exclusive::<GraphicsOutput>(handle)
            .ok()?;
        let current = gop.current_mode_info().resolution();
        for candidate in [
            (1920, 1080),
            (2560, 1440),
            (3840, 2160),
            (1600, 900),
            (1280, 720),
            (1024, 768),
            current,
        ] {
            if available[..count].contains(&Some(candidate)) {
                continue;
            }
            if gop.modes().any(|mode| {
                mode.info().resolution() == candidate
                    && matches!(
                        mode.info().pixel_format(),
                        PixelFormat::Rgb | PixelFormat::Bgr
                    )
            }) {
                available[count] = Some(candidate);
                count += 1;
            }
        }
    }
    println!("\nHardware display resolution (firmware-supported modes)");
    for (i, mode) in available[..count].iter().enumerate() {
        let (w, h) = mode.unwrap();
        println!("  [{}] {} x {}", i + 1, w, h);
    }
    println!("Choose a number, or Enter for the default 1920 x 1080.");
    loop {
        if let Ok(Some(Key::Printable(key))) = system.stdin().read_key() {
            let key = char::from(key);
            if key == '\r' {
                return None;
            }
            if ('1'..='8').contains(&key) {
                let index = key as usize - '1' as usize;
                if index < count {
                    return available[index];
                }
            }
        }
        system.boot_services().stall(50_000);
    }
}
