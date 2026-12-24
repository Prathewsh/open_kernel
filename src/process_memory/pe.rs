// Interpret an import-free PE32+ entry point. Guest bytes never become native code.
fn entry(image: &[u8]) -> Option<&[u8]> {
    let short = |i| Some(u16::from_le_bytes(image.get(i..i + 2)?.try_into().ok()?) as usize);
    let word = |i| Some(u32::from_le_bytes(image.get(i..i + 4)?.try_into().ok()?) as usize);
    let pe = word(60)?;
    let opt = pe + 24;
    let size = short(pe + 20)?;
    if word(pe)? != 0x4550
        || short(pe + 4)? != 0x8664
        || short(pe + 22)? & 0x2002 != 2
        || short(opt)? != 0x20b
        || size < 112
    {
        return None;
    }
    let dirs = word(opt + 108)?;
    if dirs > (size - 112) / 8 || (dirs >= 2 && word(opt + 120)? != 0) {
        return None;
    }
    let start = word(opt + 16)?;
    for i in 0..short(pe + 6)? {
        let s = opt + size + 40 * i;
        let base = word(s + 12)?;
        if start >= base && start - base < word(s + 8)? && word(s + 36)? & 0x20000000 != 0 {
            let offset = word(s + 20)?;
            return image
                .get(offset..offset + word(s + 16)?)?
                .get(start - base..);
        }
    }
    None
}

pub(super) fn run(image: &[u8]) -> Result<i64, &'static str> {
    let code = entry(image).ok_or("requires import-free x64 PE (no Windows APIs)")?;
    let mut regs = [0u32; 8];
    let mut pc = 0usize;
    let mut zero = false;
    const BAD: &str = "unsupported or truncated x64 instruction";
    for _ in 0..100_000 {
        let op = *code.get(pc).ok_or(BAD)?;
        pc += 1;
        match op {
            0x90 => (),
            0xc3 => return Ok(regs[0] as i64),
            0xb8..=0xbf | 0x05 | 0x2d | 0x3d => {
                let imm = u32::from_le_bytes(code.get(pc..pc + 4).ok_or(BAD)?.try_into().unwrap());
                pc += 4;
                if op >= 0xb8 {
                    regs[(op - 0xb8) as usize] = imm;
                } else {
                    let value = if op == 5 {
                        regs[0].wrapping_add(imm)
                    } else {
                        regs[0].wrapping_sub(imm)
                    };
                    zero = value == 0;
                    if op != 0x3d {
                        regs[0] = value;
                    }
                }
            }
            0x31 | 0x01 | 0x29 | 0x89 | 0x39 | 0x83 => {
                let mode = *code.get(pc).ok_or(BAD)?;
                pc += 1;
                if mode < 192 {
                    return Err(BAD);
                }
                let dst = (mode & 7) as usize;
                let src = ((mode >> 3) & 7) as usize;
                let (op, b) = if op == 0x83 {
                    let imm = *code.get(pc).ok_or(BAD)? as i8 as u32;
                    pc += 1;
                    (
                        match src {
                            0 => 1,
                            5 => 0x29,
                            7 => 0x39,
                            _ => return Err(BAD),
                        },
                        imm,
                    )
                } else {
                    (op, regs[src])
                };
                let a = regs[dst];
                let value = match op {
                    0x31 => a ^ b,
                    1 => a.wrapping_add(b),
                    0x89 => b,
                    _ => a.wrapping_sub(b),
                };
                if op != 0x89 {
                    zero = value == 0;
                }
                if op != 0x39 {
                    regs[dst] = value;
                }
            }
            0x74 | 0x75 | 0xeb => {
                let displacement = *code.get(pc).ok_or(BAD)? as i8;
                pc += 1;
                if op == 0xeb || (op == 0x74) == zero {
                    pc = pc.checked_add_signed(displacement as isize).ok_or(BAD)?;
                }
            }
            _ => return Err(BAD),
        }
    }
    Err("EXE instruction limit reached")
}
