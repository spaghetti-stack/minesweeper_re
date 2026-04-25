# Minesweeper RE Discoveries

## Fixed Target

- File: `winmine.exe`
- SHA-256: `bcff89311d792f6428468e813ac6929a346a979f907071c302f418d128eaaf41`
- Observed version family: classic XP-era Minesweeper
- The Rust tool checks this hash at runtime before applying patches.

## Stable Address Model

The useful addresses are stable as offsets from the loaded `winmine.exe` module base.

```text
absolute address = winmine.exe module base + offset
```

## Offsets

```text
0x5194  flag/mine counter
0x5334  board width
0x5338  board height
0x5360  board memory region, includes row sentinels
0x579C  timer value, dword
0x57A4  uncovered cell counter
```

Timer code patches:

```text
0x2FF5  normal timer tick increment
0x3830  game-start timer increment from 0 to 1
```

Both timer increment instructions are:

```text
FF 05 9C 57 00 01
```

The tool patches each to:

```text
90 90 90 90 90 90
```

## Board Layout

- Max visible width: 30
- Max height: 24
- Internal row stride: 32 bytes
- Rows include sentinel/border bytes.
- Visible cell `(x, y)` is read as:

```text
board_base + y * 32 + x + 1
```

## Cell Byte Model

Current interpretation:

```text
0x80  mine bit
0x40  revealed bit
low 4 bits are adjacent-mine count when revealed
covered low bits encode hidden/flag/question state
```

Observed examples:

```text
0x0F  covered safe
0x8F  covered mine
0x0E  flag-like covered state
0x0D  question-like covered state
```

## Behavioral Notes

- First-click safety exists: if the initial clicked cell is a mine, the game can regenerate/reposition mines before resolving the click.
- The board state before the first click may not be the final playable mine layout.
- The timer has at least two write paths: a normal tick and an initial start increment.
