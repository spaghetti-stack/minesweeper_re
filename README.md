# Minesweeper RE

### External Rust monitor/patcher for classic `winmine.exe`, built as a reverse-engineering exercise.

![Demo](./example.gif)

## What It Does

- Finds the running `winmine.exe` process.
- Finds the loaded `winmine.exe` module base.
- Reads board dimensions and board memory externally.
- Displays the board in a terminal UI.
- Tracks mouse position relative to the Minesweeper window and highlights the approximate hovered cell.
- Patches the timer increment code in memory and keeps the timer at `0`.

## Target

This project expects the XP-era `winmine.exe` with SHA-256:

```text
bcff89311d792f6428468e813ac6929a346a979f907071c302f418d128eaaf41
```

At startup, the tool hashes the loaded module path. If the hash does not match, it asks for terminal confirmation.

## Run

Start Minesweeper first, then run:

```powershell
cargo run
```

By default the tool patches/freezes the timer. To run read-only:

```powershell
cargo run -- --no-patch
```

Stop with `q` or `Ctrl+C`.

## Notes

This is intentionally target-specific. Offsets and byte meanings are documented in [discoveries.md](discoveries.md).
It is an external Rust monitor/patcher for classic `winmine.exe`, built as a reverse-engineering exercise.
