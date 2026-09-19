# ldasta

A 6502 toolkit built primarily to support ChristopherJam's Commodore 64 tool development.

### Features
* A basic 6502 assembler.
* A lightning-fast cycle-exact CPU emulator, with full support for unintended opcodes, which passes the entire Lorenz test suite.
* Small utilities for tasks like `.prg` loading and data chunk manipulation.

### Project Status & Contributions
This project is shared freely as open source under the MIT/Apache-2.0 license, but it is strictly a personal toolchain.
* **Issues/PRs**: Pull Requests and Feature Requests are unlikely to be reviewed or accepted.
* **Support**: No active development support, feature extensions, or backward-compatibility guarantees are provided.
* In particular, the APIs for assembly symbols and emulator stepping are quite unstable at the moment.
* Forks are welcome.

### Credits & Attributions
* **Instruction Validation**: The CPU emulator's operation compliance is verified using the comprehensive 6502 test suite originally developed by **Wolfgang Lorenz**.
* The original test suite remains the property of its author and is used strictly for non-commercial conformance testing purposes.
* Cycle-by-cycle memory access patterns derived from 64doc v1.8, by John West and Marko Mäkelä.
