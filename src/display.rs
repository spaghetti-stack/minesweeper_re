use ratatui::Frame;
use ratatui::layout::{Constraint, Direction, Layout};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph, Wrap};

use crate::board::{Board, Cell};

pub struct MonitorView {
    pub cursor_pos: (i32, i32),
    pub hovered_cell: Option<(usize, usize)>,
    pub client_size: (i32, i32),
    pub flag_counter: u8,
}

pub fn render(frame: &mut Frame, board: &Board, view: &MonitorView) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(4),
            Constraint::Length((board.height + 3) as u16),
            Constraint::Min(0),
        ])
        .split(frame.area());

    let status = vec![
        Line::from(format!("cursor pos: {:?}", view.cursor_pos)),
        Line::from(format!("hovered cell: {:?}", view.hovered_cell)),
        Line::from(format!(
            "client size: {:?}   flag count: {}",
            view.client_size, view.flag_counter
        )),
    ];
    frame.render_widget(
        Paragraph::new(status).block(Block::default().borders(Borders::BOTTOM)),
        chunks[0],
    );

    frame.render_widget(
        Paragraph::new(board_lines(board, view.hovered_cell)),
        chunks[1],
    );

    let raw = Paragraph::new(raw_lines(board))
        .block(
            Block::default()
                .title("raw cells: hex/binary")
                .borders(Borders::TOP),
        )
        .wrap(Wrap { trim: false });
    frame.render_widget(raw, chunks[2]);
}

fn board_lines(board: &Board, highlighted_cell: Option<(usize, usize)>) -> Vec<Line<'static>> {
    let mut lines = Vec::with_capacity(board.height + 2);

    let mut header = String::from("    ");
    for x in 0..board.width {
        header.push_str(&format!("{x:^3}"));
    }
    lines.push(Line::from(header));

    let mut rule = String::from("   +");
    for _ in 0..board.width {
        rule.push_str("---");
    }
    lines.push(Line::from(rule));

    for y in 0..board.height {
        let mut spans = vec![Span::raw(format!("{y:2} |"))];

        for (x, _, cell) in board.cells().filter(|(_, cell_y, _)| *cell_y == y) {
            let mut span = cell_span(cell);
            if highlighted_cell == Some((x, y)) {
                span = span.patch_style(Style::default().add_modifier(Modifier::REVERSED));
            }
            spans.push(span);
            spans.push(Span::raw(" "));
        }

        lines.push(Line::from(spans));
    }

    lines
}

fn raw_lines(board: &Board) -> Vec<Line<'static>> {
    let mut lines = Vec::with_capacity(board.height);

    for y in 0..board.height {
        let mut line = format!("{y:2} |");

        for (x, cell_y, _) in board.cells().filter(|(_, cell_y, _)| *cell_y == y) {
            let byte = board.visible_cell(x, cell_y).bits();
            line.push_str(&format!(" {byte:02X}/{byte:08b}"));
        }

        lines.push(Line::from(line));
    }

    lines
}

fn cell_span(cell: Cell) -> Span<'static> {
    if let Some(adjacent_mines) = cell.adjacent_mines() {
        match adjacent_mines {
            0 => Span::raw("  "),
            1 => Span::styled("1 ", Style::default().fg(Color::Blue)),
            2 => Span::styled("2 ", Style::default().fg(Color::Green)),
            3 => Span::styled("3 ", Style::default().fg(Color::Red)),
            4 => Span::styled("4 ", Style::default().fg(Color::Magenta)),
            5 => Span::styled("5 ", Style::default().fg(Color::LightRed)),
            6 => Span::styled("6 ", Style::default().fg(Color::Cyan)),
            7 => Span::styled("7 ", Style::default().fg(Color::Black)),
            8 => Span::styled("8 ", Style::default().fg(Color::DarkGray)),
            _ => Span::raw("? "),
        }
    } else if cell.is_flagged() {
        Span::raw("🚩")
    } else if cell.is_question() {
        Span::raw("❔")
    } else if cell.has_mine() {
        Span::raw("💣")
    } else {
        Span::raw("· ")
    }
}
