use std::{env, path::PathBuf, process::Command};

// Store each printable ASCII glyph as an advance followed by its coverage
// mask. Rasterization and all floating point work happen on the build host.
fn font_atlas(bytes: &'static [u8], cell: usize, mono: bool) -> Vec<u8> {
    use ab_glyph::{point, Font, FontRef, ScaleFont};
    let face = FontRef::try_from_slice(bytes).unwrap();
    let height = if mono {
        8.0 / face.as_scaled(1.0).h_advance(face.glyph_id('M'))
    } else {
        cell as f32
    };
    let font = face.as_scaled(height);
    let width = if mono { 8 } else { cell };
    let baseline = (font.ascent() + (cell as f32 - font.height()) / 2.0).round();
    let mut atlas = Vec::new();
    for c in ' '..='~' {
        let mut glyph = font.scaled_glyph(c);
        glyph.position = point(0.0, baseline);
        let advance = font.h_advance(glyph.id);
        atlas.push(if mono { 8 } else { advance.round() as u8 });
        let offset = atlas.len();
        atlas.resize(offset + width * cell, 0);
        if let Some(outline) = font.outline_glyph(glyph) {
            let bounds = outline.px_bounds();
            outline.draw(|x, y, coverage| {
                let x = (bounds.min.x as i32 + x as i32) as usize;
                let y = (bounds.min.y as i32 + y as i32) as usize;
                if x < width && y < cell {
                    // A little extra weight keeps small strokes readable.
                    let weight = if mono { 1.13 } else { 1.38 };
                    atlas[offset + y * width + x] = (coverage * weight * 255.0).round() as u8;
                }
            });
        }
    }
    atlas
}

fn main() {
    println!("cargo:rerun-if-changed=apps");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    use epaint_default_fonts::{HACK_REGULAR, UBUNTU_LIGHT};
    for (file, data) in [
        ("mono", font_atlas(HACK_REGULAR, 16, true)),
        ("ui", font_atlas(UBUNTU_LIGHT, 16, false)),
        ("title", font_atlas(UBUNTU_LIGHT, 32, false)),
    ] {
        std::fs::write(out.join(file), data).unwrap();
    }
    println!("cargo:rerun-if-changed=assets");
    for (source, name) in [
        ("assets/default_dark.png", "dark.rgb"),
        ("assets/default_light.png.png", "light.rgb"),
    ] {
        let wallpaper = image::open(source).unwrap().into_rgb8();
        // Keep the kernel within the contiguous low-memory UEFI load region.
        let wallpaper =
            image::imageops::resize(&wallpaper, 960, 540, image::imageops::FilterType::Triangle);
        std::fs::write(out.join(name), wallpaper.as_raw()).unwrap();
    }
    let mut cursor = image::open("assets/cursor.ico").unwrap().into_rgba8();
    // Premultiply alpha before filtering the transparent padding and edges.
    for p in cursor.pixels_mut() {
        let alpha = p[3] as u16;
        for c in &mut p.0[..3] {
            *c = ((*c as u16 * alpha + 127) / 255) as u8;
        }
    }
    // Expand the silhouette before downsampling for a smooth 1.5 px white rim.
    let mut outlined = cursor.clone();
    for (x, y, pixel) in outlined.enumerate_pixels_mut() {
        let mut coverage = pixel[3];
        for dy in -3i32..=3 {
            for dx in -3i32..=3 {
                if dx * dx + dy * dy <= 9 {
                    if let Some(neighbor) = cursor
                        .get_pixel_checked(x.wrapping_add_signed(dx), y.wrapping_add_signed(dy))
                    {
                        coverage = coverage.max(neighbor[3]);
                    }
                }
            }
        }
        // Only the added coverage is white. Keep the icon premultiplied.
        let white = coverage - pixel[3];
        for channel in &mut pixel.0[..3] {
            *channel += white;
        }
        pixel[3] = coverage;
    }
    let sprite = image::imageops::resize(&outlined, 38, 38, image::imageops::FilterType::Triangle);
    std::fs::write(out.join("cursor.rgba"), sprite.as_raw()).unwrap();
    let sysroot = Command::new(env::var_os("RUSTC").unwrap())
        .args(["--print", "sysroot"])
        .output()
        .unwrap();
    let linker = PathBuf::from(String::from_utf8(sysroot.stdout).unwrap().trim())
        .join("lib/rustlib")
        .join(env::var("HOST").unwrap())
        .join("bin/rust-lld");
    for name in ["hello", "ticks", "fault", "note", "desktop"] {
        let ext = if name == "desktop" { "c" } else { "S" };
        let obj = out.join(format!("{name}.o"));
        assert!(Command::new("clang")
            .args([
                "--target=x86_64-none-elf",
                "-ffreestanding",
                "-fno-stack-protector",
                "-mno-red-zone",
                "-mgeneral-regs-only",
                "-mcmodel=large",
                "-Os",
                "-c"
            ])
            .arg(format!("apps/{name}.{ext}"))
            .arg("-o")
            .arg(&obj)
            .status()
            .expect("install clang to assemble user applications")
            .success());
        assert!(Command::new(&linker)
            .args(["-flavor", "gnu", "-T", "apps/user.ld"])
            .arg(obj)
            .arg("-o")
            .arg(out.join(name))
            .status()
            .unwrap()
            .success());
    }
}
