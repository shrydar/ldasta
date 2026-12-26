# ldasta

A 6502 toolkit built primarily to support ChristopherJam's Commodore 64 tool development.

### Features
* A basic 6502 assembler.
* A lightning-fast cycle-exact CPU emulator, with full support for unintended opcodes (subject to the caveats below), which passes the entire Lorenz test suite.
* Small utilities for tasks like `.prg` loading and data chunk manipulation.

### Emulator Compatibility Notes

* `Emu` does not yet model `RDY`-stun cycle stalling or the high-byte `(H + 1) & reg` address/value masking behavior of the unstable NMOS store instructions (`SHA`, `SHX`, `SHY`, `TAS`) and `LAS` `$bb` bus-noise behavior.
* Support for `RDY` pin inputs and cycle-accurate VIC-II `BA`/`AEC` bus-stunning is planned for a future release.

### Project Status & Contributions
This project is shared freely as open source under the MIT/Apache-2.0 license, but it is strictly a personal toolchain.
* **Issues/PRs**: Pull Requests and Feature Requests are unlikely to be reviewed or accepted.
* **Support**: No active development support, feature extensions, or backward-compatibility guarantees are provided.
* In particular, the assembler features and emulator stepping APIs are quite unstable at the moment.
* Forks are welcome.

### Credits & Attributions
* **Instruction Validation**: The CPU emulator's operation compliance is verified using the comprehensive 6502 test suite originally developed by **Wolfgang Lorenz**.
* The original test suite remains the property of its author and is used strictly for non-commercial conformance testing purposes.
* Cycle-by-cycle memory access patterns derived from 64doc v1.8, by John West and Marko Mäkelä.
