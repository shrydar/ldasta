# Agent Guidelines

## 1. Do Not Commit or Check In Files
- Do not commit, check in, or push files on behalf of the user (e.g., do not run `git commit` or `git push`).
- Leave all version control commits and check-ins to the user.

## 2. Keep Documentation in Sync
- Whenever changes are made to the assembler (e.g., new features, syntax or opcode changes, directives, preprocessor logic, `asm!` macro, `Assembler`, `LayoutBuilder`, `SymbolTable`, `DataChunk`, or public API adjustments), update the documentation to stay in sync.
- Key documentation files to maintain include:
  - `docs/assembler-manual.md` (comprehensive user manual and reference)
  - `README.md` (project overview and quick start)
