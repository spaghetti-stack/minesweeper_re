mod board;
mod cursor;
mod display;
mod patches;
mod target;
mod winapi;

use std::io;
use std::thread::sleep;
use std::time::Duration;

use anyhow::{Context, Result};
use board::Board;
use crossterm::event::{self, Event, KeyCode, KeyModifiers};
use crossterm::execute;
use crossterm::terminal::{
    EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode,
};
use cursor::hovered_cell_from_cursor;
use display::{MonitorView, render};
use patches::{freeze_timer, reset_timer};
use ratatui::Terminal;
use ratatui::backend::CrosstermBackend;
use target::confirm_expected_target;
use winapi::{
    find_main_window, find_module, find_process_id, get_client_cursor_pos, get_client_size,
    open_process, read_process_memory_value, wide_array_to_string,
};

use crate::{
    board::{MAX_HEIGHT, MAX_ROW_SIZE},
    winapi::read_process_memory_bytes,
};

const TARGET_EXE: &str = "winmine.exe";
const FLAG_COUNTER_OFFSET: usize = 0x5194;
const BOARD_ORIGIN_OFFSET: usize = 0x5360;
const BOARD_WIDTH_OFFSET: usize = 0x5334;
const BOARD_HEIGHT_OFFSET: usize = 0x5338;
const REFRESH_INTERVAL: Duration = Duration::from_millis(200);

fn parse_args() -> Result<bool> {
    let mut patch_timer = true;

    for arg in std::env::args().skip(1) {
        match arg.as_str() {
            "--no-patch" => patch_timer = false,
            "-h" | "--help" => {
                println!("Usage: minesweeper_re [--no-patch]");
                println!("  --no-patch  monitor only; do not patch timer");
                std::process::exit(0);
            }
            _ => anyhow::bail!("unknown argument: {arg}"),
        }
    }

    Ok(patch_timer)
}

fn main() -> Result<()> {
    let patch_timer = parse_args()?;

    loop {
        let pid = wait_for_process();

        match run_session(pid, patch_timer) {
            Ok(()) => return Ok(()),
            Err(error) => {
                let error_text = format!("{error:#}");
                if error_text.contains("target hash")
                    || error_text.contains("timer patch guard failed")
                {
                    return Err(error);
                }

                eprintln!("monitor session ended: {error:#}");
                eprintln!("waiting for {TARGET_EXE} to start again...");
                sleep(Duration::from_secs(1));
            }
        }
    }
}

fn wait_for_process() -> u32 {
    eprintln!("waiting for {TARGET_EXE}...");

    loop {
        if let Ok(pid) = find_process_id(TARGET_EXE) {
            return pid;
        }

        sleep(Duration::from_secs(1));
    }
}

fn run_session(pid: u32, patch_timer: bool) -> Result<()> {
    let process_handle = open_process(pid).context("failed to open process")?;

    println!("found {TARGET_EXE} with pid {pid}");
    println!("opened process handle");

    let hwnd = find_main_window(pid)?;
    println!("main window hwnd: 0x{:X}", hwnd as usize);

    let module_entry = find_module(TARGET_EXE, pid)?;
    let base_address = module_entry.modBaseAddr as usize;
    let module_path = wide_array_to_string(&module_entry.szExePath);
    println!(
        "module: {:?} base addr: {:?} path: {:?} size: {:?}",
        wide_array_to_string(&module_entry.szModule),
        base_address,
        module_path,
        module_entry.modBaseSize
    );

    if patch_timer {
        confirm_expected_target(&module_path)?;
        freeze_timer(&process_handle, base_address).context("failed to patch timer")?;
    }

    let mut terminal = setup_terminal()?;

    let result = run_monitor(
        &mut terminal,
        &process_handle,
        base_address,
        hwnd,
        patch_timer,
    );
    restore_terminal()?;

    result
}

fn run_monitor(
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    process_handle: &winapi::HandleWrapper,
    base_address: usize,
    hwnd: windows_sys::Win32::Foundation::HWND,
    patch_timer: bool,
) -> Result<()> {
    let mut previous_board: Option<Board> = None;

    loop {
        let flag_counter =
            read_process_memory_value::<u8>(&process_handle, base_address + FLAG_COUNTER_OFFSET)?;
        let board = read_board(&process_handle, base_address)?;
        if patch_timer && previous_board.as_ref() != Some(&board) {
            reset_timer(process_handle, base_address)?;
            previous_board = Some(board.clone());
        }

        let cursor_pos = get_client_cursor_pos(hwnd)?;
        let hovered_cell = hovered_cell_from_cursor(cursor_pos, &board);
        let client_size = get_client_size(hwnd)?;

        let view = MonitorView {
            cursor_pos,
            hovered_cell,
            client_size,
            flag_counter,
        };

        terminal.draw(|frame| render(frame, &board, &view))?;

        if should_quit()? {
            break;
        }

        sleep(REFRESH_INTERVAL);
    }

    Ok(())
}

fn should_quit() -> Result<bool> {
    if !event::poll(Duration::from_millis(0))? {
        return Ok(false);
    }

    if let Event::Key(key) = event::read()? {
        return Ok(key.code == KeyCode::Char('q')
            || (key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL)));
    }

    Ok(false)
}

fn setup_terminal() -> Result<Terminal<CrosstermBackend<io::Stdout>>> {
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let backend = CrosstermBackend::new(stdout);
    Ok(Terminal::new(backend)?)
}

fn restore_terminal() -> Result<()> {
    disable_raw_mode()?;
    execute!(io::stdout(), LeaveAlternateScreen)?;
    Ok(())
}

fn read_board(process_handle: &winapi::HandleWrapper, base_address: usize) -> Result<Board> {
    let board_height: u8 =
        read_process_memory_value(process_handle, base_address + BOARD_HEIGHT_OFFSET)?;
    let board_width: u8 =
        read_process_memory_value(process_handle, base_address + BOARD_WIDTH_OFFSET)?;

    let board_bytes = read_process_memory_bytes(
        process_handle,
        base_address + BOARD_ORIGIN_OFFSET,
        MAX_ROW_SIZE * MAX_HEIGHT,
    )?;

    Ok(Board {
        width: board_width as usize,
        height: board_height as usize,
        stride: MAX_ROW_SIZE,
        bytes: board_bytes,
    })
}
