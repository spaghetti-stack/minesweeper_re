use crate::board::Board;

const CLIENT_BOARD_LEFT: i32 = 12;
const CLIENT_BOARD_TOP: i32 = 55;
const CELL_SIZE: i32 = 16;

pub fn hovered_cell_from_cursor(
    (cursor_x, cursor_y): (i32, i32),
    board: &Board,
) -> Option<(usize, usize)> {
    let board_x = cursor_x - CLIENT_BOARD_LEFT;
    let board_y = cursor_y - CLIENT_BOARD_TOP;

    if board_x < 0 || board_y < 0 {
        return None;
    }

    let cell_x = board_x / CELL_SIZE;
    let cell_y = board_y / CELL_SIZE;

    if cell_x < 0 || cell_y < 0 {
        return None;
    }

    let cell_x = cell_x as usize;
    let cell_y = cell_y as usize;

    if cell_x < board.width && cell_y < board.height {
        Some((cell_x, cell_y))
    } else {
        None
    }
}
