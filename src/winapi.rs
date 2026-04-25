use std::ffi::c_void;
use std::mem::{MaybeUninit, size_of};

use anyhow::{Context, Result, anyhow, bail};
use windows_sys::Win32::Foundation::{
    CloseHandle, HANDLE, HWND, INVALID_HANDLE_VALUE, LPARAM, POINT, RECT,
};
use windows_sys::Win32::Graphics::Gdi::ScreenToClient;
use windows_sys::Win32::System::Diagnostics::Debug::{
    FlushInstructionCache, ReadProcessMemory, WriteProcessMemory,
};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, MODULEENTRY32W, Module32FirstW, Module32NextW, PROCESSENTRY32W,
    Process32FirstW, Process32NextW, TH32CS_SNAPMODULE, TH32CS_SNAPMODULE32, TH32CS_SNAPPROCESS,
};
use windows_sys::Win32::System::Memory::{PAGE_EXECUTE_READWRITE, VirtualProtectEx};
use windows_sys::Win32::System::Threading::{
    OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_VM_OPERATION, PROCESS_VM_READ,
    PROCESS_VM_WRITE,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetClientRect, GetCursorPos, GetWindowThreadProcessId, IsWindowVisible,
};

/// A wrapper around a Windows handle that closes the handle automatically when it goes out of scope.
pub struct HandleWrapper(pub HANDLE);

impl Drop for HandleWrapper {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.0);
        }
    }
}

/// Get a handle to a process given a pid
pub fn open_process(pid: u32) -> Result<HandleWrapper> {
    let access = PROCESS_QUERY_LIMITED_INFORMATION
        | PROCESS_VM_READ
        | PROCESS_VM_WRITE
        | PROCESS_VM_OPERATION;
    let handle = unsafe { OpenProcess(access, 0, pid) };

    if handle.is_null() {
        Err(std::io::Error::last_os_error()).context("OpenProcess returned NULL")
    } else {
        Ok(HandleWrapper(handle))
    }
}

pub fn find_module(module_name: &str, pid: u32) -> Result<MODULEENTRY32W> {
    let modules_snapshot = create_snapshot(TH32CS_SNAPMODULE | TH32CS_SNAPMODULE32, pid)
        .context("failed to create module snapshot")?;
    // The API pattern is: caller fills dwSize with the size of the struct it is using Windows reads dwSize, Windows knows how much memory it is allowed to write.
    // That lets Microsoft extend APIs without breaking older programs.
    let mut module_entry = MODULEENTRY32W {
        dwSize: size_of::<MODULEENTRY32W>() as u32,
        ..Default::default()
    };

    let mut return_code = unsafe { Module32FirstW(modules_snapshot.0, &mut module_entry) };

    while return_code != 0 {
        if wide_array_to_string(&module_entry.szModule).eq_ignore_ascii_case(module_name) {
            return Ok(module_entry);
        }

        return_code = unsafe { Module32NextW(modules_snapshot.0, &mut module_entry) };
    }

    bail!("Module not found");
}

/// Find a pid using process name
pub fn find_process_id(process_name: &str) -> Result<u32> {
    let snapshot =
        create_snapshot(TH32CS_SNAPPROCESS, 0).context("failed to create process snapshot")?;

    let mut entry = PROCESSENTRY32W {
        dwSize: size_of::<PROCESSENTRY32W>() as u32,
        ..Default::default()
    };

    let mut ok = unsafe { Process32FirstW(snapshot.0, &mut entry) };
    while ok != 0 {
        if wide_array_to_string(&entry.szExeFile).eq_ignore_ascii_case(process_name) {
            return Ok(entry.th32ProcessID);
        }

        ok = unsafe { Process32NextW(snapshot.0, &mut entry) };
    }

    Err(anyhow!(
        "Process with name '{:?}' not found. Is it running?",
        process_name
    ))
}

/// Find cursor position using WinAPI
pub fn get_client_cursor_pos(hwnd: HWND) -> Result<(i32, i32)> {
    let mut point = POINT { x: 0, y: 0 };

    if unsafe { GetCursorPos(&mut point) } == 0 {
        bail!("GetCursorPos failed: {}", std::io::Error::last_os_error());
    }

    if unsafe { ScreenToClient(hwnd, &mut point) } == 0 {
        bail!("ScreenToClient failed: {}", std::io::Error::last_os_error());
    }

    Ok((point.x, point.y))
}

pub fn get_client_size(hwnd: HWND) -> Result<(i32, i32)> {
    let mut rect = RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };

    if unsafe { GetClientRect(hwnd, &mut rect) } == 0 {
        bail!("GetClientRect failed: {}", std::io::Error::last_os_error());
    }

    Ok((rect.right - rect.left, rect.bottom - rect.top))
}

pub fn find_main_window(pid: u32) -> Result<HWND> {
    let mut state = WindowSearchState {
        pid,
        hwnd: 0 as HWND,
    };
    let state_ptr = &mut state as *mut WindowSearchState;

    unsafe {
        EnumWindows(Some(enum_window_proc), state_ptr as LPARAM);
    }

    if state.hwnd.is_null() {
        bail!("no visible top-level window found for pid {pid}");
    }

    Ok(state.hwnd)
}

struct WindowSearchState {
    pid: u32,
    hwnd: HWND,
}

unsafe extern "system" fn enum_window_proc(hwnd: HWND, lparam: LPARAM) -> i32 {
    let state = unsafe { &mut *(lparam as *mut WindowSearchState) };
    let mut window_pid = 0;

    unsafe {
        GetWindowThreadProcessId(hwnd, &mut window_pid);
    }

    if window_pid == state.pid && unsafe { IsWindowVisible(hwnd) } != 0 {
        state.hwnd = hwnd;
        0
    } else {
        1
    }
}

pub fn read_process_memory_value<T>(process_handle: &HandleWrapper, address: usize) -> Result<T>
where
    T: Copy,
{
    let mut buffer = MaybeUninit::<T>::uninit();
    let mut bytes_read = 0;

    let code = unsafe {
        ReadProcessMemory(
            process_handle.0,
            address as *const c_void,
            buffer.as_mut_ptr() as *mut c_void,
            size_of::<T>(),
            &mut bytes_read,
        )
    };

    if code == 0 {
        bail!(
            "ReadProcessMemory returned with non-zero exit code: {:}",
            code
        );
    }

    if bytes_read != size_of::<T>() {
        bail!(
            "ReadProcessMemory read {} bytes, expected {}",
            bytes_read,
            size_of::<T>()
        );
    }
    Ok(unsafe { buffer.assume_init() })
}

pub fn read_process_memory_bytes(
    process: &HandleWrapper,
    address: usize,
    len: usize,
) -> Result<Vec<u8>> {
    let mut buffer = vec![0u8; len];
    let mut bytes_read = 0;

    let code = unsafe {
        ReadProcessMemory(
            process.0,
            address as *const c_void,
            buffer.as_mut_ptr() as *mut c_void,
            buffer.len(),
            &mut bytes_read,
        )
    };

    if code == 0 {
        bail!(
            "ReadProcessMemory returned with non-zero exit code: {:}",
            code
        );
    }

    if bytes_read != buffer.len() {
        bail!("read {bytes_read} bytes, expected {}", buffer.len());
    }

    Ok(buffer)
}

pub fn write_process_memory_bytes(
    process: &HandleWrapper,
    address: usize,
    bytes: &[u8],
) -> Result<()> {
    let mut bytes_written = 0;

    let code = unsafe {
        WriteProcessMemory(
            process.0,
            address as *mut c_void,
            bytes.as_ptr() as *const c_void,
            bytes.len(),
            &mut bytes_written,
        )
    };

    if code == 0 {
        bail!(
            "WriteProcessMemory failed: {}",
            std::io::Error::last_os_error()
        );
    }

    if bytes_written != bytes.len() {
        bail!("wrote {bytes_written} bytes, expected {}", bytes.len());
    }

    Ok(())
}

pub fn write_process_memory_value<T>(
    process: &HandleWrapper,
    address: usize,
    value: &T,
) -> Result<()> {
    let bytes =
        unsafe { std::slice::from_raw_parts(value as *const T as *const u8, size_of::<T>()) };

    write_process_memory_bytes(process, address, bytes)
}

pub fn patch_executable_memory(
    process: &HandleWrapper,
    address: usize,
    patch_bytes: &[u8],
) -> Result<()> {
    let mut old_protect = 0;

    if unsafe {
        VirtualProtectEx(
            process.0,
            address as *const c_void,
            patch_bytes.len(),
            PAGE_EXECUTE_READWRITE,
            &mut old_protect,
        )
    } == 0
    {
        bail!(
            "VirtualProtectEx failed: {}",
            std::io::Error::last_os_error()
        );
    }

    let write_result = write_process_memory_bytes(process, address, patch_bytes);

    let mut ignored_protect = 0;
    let restore_code = unsafe {
        VirtualProtectEx(
            process.0,
            address as *const c_void,
            patch_bytes.len(),
            old_protect,
            &mut ignored_protect,
        )
    };

    if restore_code == 0 {
        bail!(
            "VirtualProtectEx restore failed: {}",
            std::io::Error::last_os_error()
        );
    }

    write_result?;

    if unsafe { FlushInstructionCache(process.0, address as *const c_void, patch_bytes.len()) } == 0
    {
        bail!(
            "FlushInstructionCache failed: {}",
            std::io::Error::last_os_error()
        );
    }

    Ok(())
}

fn create_snapshot(flags: u32, pid: u32) -> Result<HandleWrapper> {
    let handle = unsafe { CreateToolhelp32Snapshot(flags, pid) };

    if handle == INVALID_HANDLE_VALUE {
        bail!(
            "CreateToolhelp32Snapshot failed: {}",
            std::io::Error::last_os_error()
        );
    }

    Ok(HandleWrapper(handle))
}

/// Helper to convert char slice to string
pub fn wide_array_to_string(chars: &[u16]) -> String {
    let len = chars.iter().position(|&c| c == 0).unwrap_or(chars.len());
    String::from_utf16_lossy(&chars[..len])
}
