use anyhow::{Result, bail};

use crate::winapi::{
    HandleWrapper, patch_executable_memory, read_process_memory_value, write_process_memory_value,
};

const TIMER_OFFSET: usize = 0x579C;
const TIMER_TICK_INCREMENT_OFFSET: usize = 0x2FF5;
const TIMER_START_INCREMENT_OFFSET: usize = 0x3830;
const TIMER_INCREMENT_ORIGINAL: [u8; 6] = [0xFF, 0x05, 0x9C, 0x57, 0x00, 0x01];
const TIMER_INCREMENT_PATCH: [u8; 6] = [0x90; 6];

pub fn freeze_timer(process: &HandleWrapper, base_address: usize) -> Result<()> {
    patch_timer_increment(process, base_address + TIMER_TICK_INCREMENT_OFFSET)?;
    patch_timer_increment(process, base_address + TIMER_START_INCREMENT_OFFSET)?;
    reset_timer(process, base_address)?;

    Ok(())
}

pub fn reset_timer(process: &HandleWrapper, base_address: usize) -> Result<()> {
    write_process_memory_value(process, base_address + TIMER_OFFSET, &0u32)
}

fn patch_timer_increment(process: &HandleWrapper, patch_address: usize) -> Result<()> {
    let current_bytes: [u8; TIMER_INCREMENT_ORIGINAL.len()] =
        read_process_memory_value(process, patch_address)?;

    if current_bytes == TIMER_INCREMENT_PATCH {
        return Ok(());
    }

    if current_bytes != TIMER_INCREMENT_ORIGINAL {
        bail!(
            "timer patch guard failed at 0x{patch_address:X}: found {:02X?}, expected {:02X?}",
            current_bytes,
            TIMER_INCREMENT_ORIGINAL
        );
    }

    patch_executable_memory(process, patch_address, &TIMER_INCREMENT_PATCH)?;

    Ok(())
}
