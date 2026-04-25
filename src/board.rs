pub const MAX_HEIGHT: usize = 24;
pub const MAX_ROW_SIZE: usize = 32;
pub const MAX_WIDTH: usize = MAX_ROW_SIZE - 2; // two sentinel bytes

#[derive(Clone, PartialEq, Eq)]
pub struct Board {
    pub width: usize,
    pub height: usize,
    pub stride: usize,
    pub bytes: Vec<u8>,
}

bitflags::bitflags! {
    pub struct Cell: u8 {
        const MINE = 0x80;
        const REVEALED = 0x40;
        const FLAG = 0b1;
        const QUESTION_MARK = 0b10;
        const SENTINEL = 0x10;
    }
}

impl Cell {
    pub fn has_mine(&self) -> bool {
        self.contains(Cell::MINE)
    }

    pub fn is_revealed(&self) -> bool {
        self.contains(Cell::REVEALED)
    }

    pub fn is_flagged(&self) -> bool {
        !self.is_revealed() && !self.contains(Cell::FLAG)
    }

    pub fn is_question(&self) -> bool {
        !self.is_revealed() && !self.contains(Cell::QUESTION_MARK)
    }

    pub fn adjacent_mines(&self) -> Option<u8> {
        self.is_revealed().then_some(self.bits() & 0x0F)
    }
}

impl Board {
    pub fn visible_cell(&self, x: usize, y: usize) -> Cell {
        debug_assert!(
            x < self.width && y < self.height,
            "{}",
            format!("exceeds max current board size: ({:}, {:?})", x, y)
        );
        debug_assert!(
            x < MAX_WIDTH && y < MAX_HEIGHT,
            "{}",
            format!("exceeds max board dimensions: ({:}, {:?})", x, y)
        );
        Cell::from_bits_retain(self.bytes[y * self.stride + x + 1])
    }

    pub fn cells(&self) -> impl Iterator<Item = (usize, usize, Cell)> + '_ {
        (0..self.height)
            .flat_map(move |y| (0..self.width).map(move |x| (x, y, self.visible_cell(x, y))))
    }
}
