# `ldasta` Assembler User Manual

`ldasta` is a Rust toolkit for 6502/6510 development (primarily targeting the Commodore 64). Its assembler is designed to be embedded directly inside Rust programs—build scripts, asset packers, code generators, and emulator-driven test suites—giving you full programmatic control over symbols, binary data, and memory layout.

## Table of Contents

1. [Getting Started](#1-getting-started)
2. [Assembling Code: `asm!`, `CodeBuilder`, and `Assembler`](#2-assembling-code-asm-codebuilder-and-assembler)
   - [Inline Assembly with the `asm!` Macro](#inline-assembly-with-the-asm-macro)
   - [Parsing Assembly with the `parse_asm!` Macro](#parsing-assembly-with-the-parse_asm-macro)
   - [Programmatic Construction with `CodeBuilder`, `Expression`, and AST Nodes](#programmatic-construction-with-codebuilder-expression-and-ast-nodes)
   - [Source Files with `preprocess_and_parse` and `Assembler`](#source-files-with-preprocess_and_parse-and-assembler)
3. [Assembly Language Reference](#3-assembly-language-reference)
   - [Syntax and Line Format](#syntax-and-line-format)
   - [Opcodes and Addressing Modes](#opcodes-and-addressing-modes)
   - [Width Hints (`.z` and `.w`)](#width-hints-z-and-w)
   - [Literals and Expressions](#literals-and-expressions)
   - [Labels and Constant Assignments](#labels-and-constant-assignments)
   - [Assembler Directives](#assembler-directives)
   - [Preprocessor Directives](#preprocessor-directives)
4. [Local Labels and Lexical Scopes](#4-local-labels-and-lexical-scopes)
5. [Working with Symbol Tables](#5-working-with-symbol-tables)
6. [DataChunks and Binary Utilities](#6-datachunks-and-binary-utilities)
7. [The Layout Manager (`LayoutBuilder`)](#7-the-layout-manager-layoutbuilder)
   - [Core Concepts](#core-concepts)
   - [Simple Examples](#simple-examples)
8. [Binary Inclusions and `.org`](#8-binary-inclusions-and-org)
9. [Error Reference (`LdastaError`)](#9-error-reference-ldastaerror)

---

## 1. Getting Started

Add `ldasta` to your `Cargo.toml`, then assemble code in one of three ways depending on complexity:

| Approach | Best For |
| --- | --- |
| `asm!` macro | Short inline snippets, quick tests, small parameterized stubs |
| `preprocess_and_parse` + `Assembler` | Single-section programs, `.org`-based layouts, binary `.include_table` |
| `LayoutBuilder` | Multi-section programs, separate load/run addresses, zero-page & BSS allocation, overlays/phases, collision checking |

Here is a minimal program that assembles a short 6502 routine, prepends a C64 BASIC `SYS` stub, and writes a ready-to-run `.prg` file:

```rust,no_run
use ldasta::{asm, sysline, DataChunk};
use ldasta::utils::write_prg;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Assemble a routine starting at $080d (2061)
    let code = asm!(
        0x080d,
        r#"
            lda #$00
            sta $d020    ; black border
            sta $d021    ; black background
            rts
        "#,
    )?;

    // Build a C64 BASIC "SYS 2061" header at $0801 and combine with the code
    let prg = DataChunk::concatenate(&sysline(code.addr), &code);
    write_prg("hello.prg", &prg)?;
    Ok(())
}
```

---

## 2. Assembling Code: `asm!`, `CodeBuilder`, and `Assembler`

### Inline Assembly with the `asm!` Macro

The `asm!` macro (exported at the crate root as `ldasta::asm`) lets you assemble a source string inline in a single expression. It returns `Result<DataChunk, LdastaError>`.

#### Forms

```rust,ignore
// 1. Static source, no external symbols
asm!(address, src)

// 2. Static source with named runtime values injected into the SymbolTable
asm!(address, src, name1 = expr1, name2 = expr2, ...)
```

Trailing commas are allowed in both forms.

#### Basic Example

```rust
use ldasta::asm;

let chunk = asm!(0x080d, "lda #$42\n rts").unwrap();
assert_eq!(chunk.addr, 0x080d);
assert_eq!(chunk.data, vec![0xa9, 0x42, 0x60]);
```

#### Injecting Runtime Values

Every trailing `name = value` argument is cast with `value as usize` and inserted into a fresh `SymbolTable` under `"name"`. That symbol table is passed to **both** `preprocess_and_parse` and `Assembler::with_values`, which means injected values work in:

- instruction operands and expressions (`lda #val`, `lda #<target`, `sta dest,x`)
- directives (`.byt`, `.res`, `.align`, `.assert`)
- preprocessor conditionals (`#ifdef`, `#ifndef`, and `#if`)

```rust
use ldasta::asm;

let target_addr = 0xabcd;
let chunk = asm!(
    0x0800,
    r#"
        lda #<target
        ldx #>target
        #if DEBUG
            inc $d020
        #endif
        rts
    "#,
    target = target_addr,
    DEBUG = 1,
).unwrap();

// lda #$cd, ldx #$ab, inc $d020, rts
assert_eq!(
    chunk.data,
    vec![0xa9, 0xcd, 0xa2, 0xab, 0xee, 0x20, 0xd0, 0x60]
);
```

Because `asm!` always creates a fresh `SymbolTable` internally, step up to `preprocess_and_parse` + `Assembler` when your assembly lives in separate `.s` files or when you need to pass a pre-built `SymbolTable` or `Inclusions` table.

### Parsing Assembly with the `parse_asm!` Macro

The `parse_asm!` macro (exported at the crate root as `ldasta::parse_asm`) is a convenient shorthand for `preprocess_and_parse_with_origin(concat!(file!(), ":", line!()), src, &SymbolTable::new())`. It unwraps and returns `Vec<AsmNode>` directly (panicking with location context on syntax or preprocessor errors), which makes it ideal when building sections for `LayoutBuilder` or assembling multiple passes with `Assembler` without needing preprocessor defines. For fallible callers, `try_parse_asm!` has the same forms and returns `Result<Vec<AsmNode>, LdastaError>`.

#### Forms

```rust,ignore
// 1. Format a string literal with `format!` (supports inline `{var}` captures and explicit args), then parse it
parse_asm!(fmt)
parse_asm!(fmt, arg1, arg2, ...)

// 2. Parse a non-literal `&str` expression (e.g., a variable or `include_str!(...)`) directly
parse_asm!(src)
```

#### Example

```rust
use ldasta::{Assembler, LayoutBuilder, parse_asm};

// Parse a static snippet into reusable `Vec<AsmNode>`
let items = parse_asm!(
    r#"
    loop:
        dex
        bne loop
        rts
    "#
);
let chunk = Assembler::new().assemble(0x080d, &items).unwrap();
assert_eq!(chunk.data, vec![0xca, 0xd0, 0xfd, 0x60]);

// Format dynamic values into a string literal (explicit or inline `{var}` args)
let color = 0x00;
let border_reg = 0xd020;
let init = parse_asm!("lda #${color:02x}\n sta ${:04x}\n rts", border_reg);

let layout = LayoutBuilder::new()
    .section_asm("init", init)
    .run_fixed(0x080d)
    .build()
    .unwrap();
assert_eq!(
    layout.chunks()[0].data,
    vec![0xa9, 0x00, 0x8d, 0x20, 0xd0, 0x60]
);
```

Because `parse_asm!` passes an empty `SymbolTable` to the preprocessor, `#if` / `#ifdef` / `#ifndef` conditionals cannot see external defines; use `preprocess_and_parse(src, &defines)` (or `preprocess_and_parse_with_origin(origin, src, &defines)`) when you need conditional preprocessing.

#### Fallible parsing with `try_parse_asm!`

`try_parse_asm!` has the same source forms as `parse_asm!`, but returns `Result<Vec<AsmNode>, LdastaError>` instead of panicking. It always preprocesses with an empty `SymbolTable`, and attaches the macro call site's file and line as the source origin:

```rust,ignore
try_parse_asm!("lda #$42\n rts")?;
try_parse_asm!("lda #${:02x}\n rts", value)?;
try_parse_asm!(source_string)?;
```

Use this macro when the source is known at the call site and parse failures should be propagated. For external preprocessor symbols or a caller-supplied origin, use `preprocess_and_parse` or `preprocess_and_parse_with_origin` directly.

### Source Files with `preprocess_and_parse` and `Assembler`

For anything larger than an inline snippet, the standard workflow is to keep your 6502 code in separate `.s` files, embed them at compile time with Rust's `include_str!`, and run the two-step pipeline:

1. `preprocess_and_parse(src, &defines)` (or `preprocess_and_parse_with_origin(origin, src, &defines)`) — evaluates `#if` / `#ifdef` / `#ifndef` / `#else` / `#endif` directives against `defines` and parses the active lines into `Result<Vec<AsmNode>, LdastaError>`.
2. `Assembler::new().with_values(conf).assemble(addr, &items)` — resolves labels and expressions against `conf` and returns `Result<DataChunk, LdastaError>`.

Keeping preprocessor flags (`defines`) separate from shared addresses and constants (`conf`) lets you compile the same `.s` file with different feature combinations, though you can also pass the same `SymbolTable` to both.

#### Basic Pattern (`include_str!`)

```rust,ignore
use ldasta::{Address, Assembler, DataChunk, LdastaError, SymbolTable, preprocess_and_parse};

fn assemble_routine(
    conf: &SymbolTable,
    start_addr: Address,
    do_cli: bool,
) -> Result<DataChunk, LdastaError> {
    // Embed the assembly file at compile time (no runtime file I/O)
    let src = include_str!("../asm/routine.s");

    // Boolean flags convert to 0 or 1 via .into() for `#if` conditionals
    let mut defines = SymbolTable::new();
    defines.set_label("DOCLI", do_cli.into());

    let items = preprocess_and_parse(src, &defines)?;
    let mut a = Assembler::new().with_values(conf);
    a.assemble(start_addr, &items)
}
```

#### Measuring and Placing Against an End Address

Because `preprocess_and_parse` produces reusable `Vec<AsmNode>`, you can assemble once at a dummy address to measure the routine's length, compute a start address flush against an upper boundary, and assemble again at the final address:

```rust,ignore
let items = preprocess_and_parse(src, &defines)?;
let mut a = Assembler::new().with_values(conf);

let pass1 = a.assemble(0x8000, &items)?;
let sa = butt_against - pass1.len();
let pass2 = a.assemble(sa, &items)?;

assert!(pass2.end_addr() <= butt_against);
```

When a project grows to multiple interacting sections, load/run relocation, or zero-page/BSS allocation, see [`LayoutBuilder`](#7-the-layout-manager-layoutbuilder).

### Programmatic Construction with `CodeBuilder`, `Expression`, and AST Nodes

For Rust code generators, macro-like helpers, and downstream extension traits that mix inline assembly with programmatic AST nodes, `ldasta` exports `CodeBuilder`, `Expression`, `Operation`, `Instruction`, `Operand`, `AsmNode`, `AsmKind`, and `SourceLoc` at the crate root.

#### `AsmNode`, `AsmKind`, and `SourceLoc`

- `AsmNode { kind: AsmKind, loc: Option<SourceLoc> }` represents a single parsed or programmatically constructed assembly item with optional provenance.
- `AsmKind` is the AST enum covering `Instruction`, `Label`, `Assignment`, `Byte`, `Dsw`, `Res`, `Org`, `Align`, `Assert`, `DataTable`, `BeginScope`, `EndScope`, and `Comment`.
- `SourceLoc { origin: Arc<str>, line: u32, snippet: Arc<str> }` records the file/origin, 1-based line number, and source snippet attached to nodes and surfaced in `LdastaError` diagnostics.

#### `Expression` Conversions & Helpers

`Expression` implements `From` for common Rust types so builders can accept `impl Into<Expression>`:

- `u8`, `u16`, `usize` → `Expression::literal(...)`
- `i32` → 16-bit modular `Expression::literal((v as isize as usize) & 0xffff)` (e.g., `-1` becomes `$ffff`)
- `&str`, `String`, `&String` → trims whitespace; if `"*"` or a valid bare/scoped identifier (`@*[A-Za-z_][A-Za-z0-9_]*`), constructs `Expression::identifier(...)` directly; otherwise parses full expressions via `parse_expr` (panicking on invalid syntax or trailing characters)
- `Expression::lo_byte(expr)` / `Expression::hi_byte(expr)` construct `<expr` and `>expr` AST nodes.

#### `CodeBuilder`

`CodeBuilder` accumulates `Vec<AsmNode>` and a `SymbolTable`, automatically stamping `#[track_caller]` `SourceLoc` provenance on every emitted node:

```rust
use ldasta::CodeBuilder;

let mut cb = CodeBuilder::new();
cb.set_label("BORDER", 0xd020);
cb.poke("BORDER", 0x00u8);      // LDA #$00, STA BORDER
cb.doke(0x0400u16, "done");     // LDA #<done, STA $0400, LDA #>done, STA $0401
cb.assert_same_page("* + 4");   // .assert >(* + 4) == >*
cb.asm("rts");
cb.label("done");

let chunk = cb.assemble(0x080d).unwrap();
assert_eq!(chunk.symbols.get("done"), Some(&0x081d));
```

Key methods:
- `symbols()`, `symbols_mut()`, `set_label(name, value)`, `items()`
- `asm(code)` / `try_asm(code)` — parses multi-line assembly with `caller_file:caller_line` origin and 1-based inner line numbers
- `push(node)`, `push_kind(kind)`, `extend(iter)`
- `label(name)`, `align(boundary)`, `poke(addr, val)`, `doke(addr, val)`, `assert_same_page(target)`
- `into_parts() -> (Vec<AsmNode>, SymbolTable)`, `assemble(start_addr)`

---

## 3. Assembly Language Reference

### Syntax and Line Format

- **Comments** start with `;` and extend to the end of the line.
- **Line structure**: each line may contain **up to two** assembly items (for example, a label followed by an instruction or directive) plus an optional trailing comment:
  ```asm
  loop:   dex             ; label + instruction on one line
          bne loop
  data:   .byt $01, $02   ; label + directive on one line
  ```
- **Case sensitivity**:
  - Instruction mnemonics and width hints (`.z`/`.Z`, `.w`/`.W`) are **case-insensitive** (`lda`, `LDA`, `LDA.W`).
  - Directives (`.byt`, `.dsw`, `.res`, `.org`, `.align`, `.assert`, `.include_table`), preprocessor directives (`#ifdef`, `#ifndef`, `#if`, `#else`, `#endif`), index registers (`,x`, `,y`), and symbol names are **case-sensitive** (write directives and `,x`/`,y` in lowercase).
- Whitespace between a mnemonic and `#` is optional (`lda #23` and `lda#23` are both valid).

### Opcodes and Addressing Modes

`ldasta` supports all standard 6502 instructions as well as unintended NMOS 6502/6510 opcodes (`alr`, `anc`, `arr`, `dcp`, `isc`, `kil`, `las`, `lax`, `rla`, `rra`, `sax`, `sbx`, `sha`, `shx`, `shy`, `slo`, `sre`, `tas`, `xaa`).

| Addressing Mode | Syntax | Notes |
| --- | --- | --- |
| Implied / Accumulator | `rts`, `inx`, `asl`, `lsr`, `rol`, `ror` | Accumulator shifts/rotates take **no** `a` operand (`asl`, not `asl a`). |
| Immediate | `lda #$10`, `lda #val` | 8-bit immediate value. |
| Zero Page / Absolute | `lda $02`, `lda $1234`, `lda label` | Automatically selects zero-page when the resolved value `< 256` and the opcode supports it. |
| Indexed X | `lda $10,x`, `lda table,x` | Must use lowercase `,x` with no space before `x`. Auto-selects ZP,X vs ABS,X. |
| Indexed Y | `ldx $10,y`, `lda table,y` | Must use lowercase `,y` with no space before `y`. Auto-selects ZP,Y vs ABS,Y. |
| Indirect | `jmp ($fffc)` | Supported for `jmp` only. |
| Indexed Indirect (X) | `lda ($20,x)` | Lowercase `,x)`. |
| Indirect Indexed (Y) | `lda ($20),y` | Lowercase `),y`. |
| Relative | `bne loop`, `beq target` | Branch range is `-128..=127` bytes; out-of-range branches return `BranchOutOfRange`. |

### Width Hints (`.z` and `.w`)

By default, the assembler chooses between zero-page (2-byte) and absolute (3-byte) encodings automatically based on the resolved operand value. You can override this with a suffix on the mnemonic:

- **`.w` / `.W` (Word / 16-bit absolute)**: forces a 3-byte absolute instruction even when the operand is `< 256`. This is essential for **self-modifying code** placeholders and cycle-exact timing:
  ```asm
  patch_addr:
      lda.w $0000      ; emits AD 00 00 (3 bytes) instead of A5 00 (2 bytes)
      sta.w $00,x      ; emits 9D 00 00 (ABS,X) instead of 95 00 (ZP,X)
  ```
- **`.z` / `.Z` (Zero Page / 8-bit)**: forces a 2-byte zero-page instruction, stabilizing instruction sizing for forward-referenced zero-page symbols and guaranteeing an error (`ByteOutOfRange`) if the resolved address exceeds `$ff`:
  ```asm
      lda.z fwd_zp     ; always 2 bytes (A5 42); errors if fwd_zp > $ff
      rts
  fwd_zp = $42
  ```

Width hints are only valid on `Absolute`, `Absolute,x`, and `Absolute,y` operands whose instruction has the requested mode. Using `.z` or `.w` on implied, immediate, relative branch, or indirect instructions—or on an opcode lacking that mode (e.g., `jmp.z`, `stx.w $10,y`, `sta.z $10,y`)—returns `LdastaError::InvalidAddressingMode`.

### Literals and Expressions

#### Number Literals

| Format | Examples | Notes |
| --- | --- | --- |
| Decimal | `0`, `42`, `2061` | Base 10 |
| Hexadecimal | `$0f`, `$d020`, `$12_34` | Prefix `$`; `_` separators allowed after first hex digit |
| Binary | `%10100101`, `%1100_1010` | Prefix `%`; `_` separators allowed after first bit |

#### Program Counter (`*`)

`*` evaluates to the current program counter (`pc`) at the start of the current instruction or directive item (and updates per element inside `.byt` and `.dsw`):

```asm
    jmp * + 4          ; jump 4 bytes past start of this jmp
    .res $0810 - *, $ea ; pad with NOPs up to $0810
```

#### Operators & Precedence

All expression arithmetic is **16-bit unsigned modular** (masked with `& 0xffff`). Operators are listed from highest precedence to lowest:

| Precedence | Operators | Description |
| --- | --- | --- |
| 1 (highest) | `( expr )`, literals, identifiers, `*` | Primary expressions |
| 2 (unary) | `<`, `>`, `-`, `~` | Low byte (`e & $ff`), High byte (`(e >> 8) & $ff`), Negation (`0 - e`), Bitwise NOT (`!e`) |
| 3 | `*`, `/`, `%` | Multiply, integer divide, modulo (`/` and `%` by zero return `DivisionByZero`) |
| 4 | `+`, `-` | Add, subtract |
| 5 | `<<`, `>>` | Logical left/right shift (shift count `>= 16` yields `0`) |
| 6 | `&` | Bitwise AND |
| 7 | `^` | Bitwise XOR |
| 8 (lowest) | `\|` | Bitwise OR |

`*` and `%` are disambiguated by position: primary `*` is the current PC while binary `*` is multiplication; primary `%1010` is a binary literal while binary `%` is modulo (`lda #(%1010 % 3)` evaluates to `1`).

Parenthesized subexpressions can be used in any expression, including instruction operands (`lda (1 + 2) * 3`, `lda (base + 1),x`, `jmp (vec + 2)`). A bare `( expr )` or `( expr ),y` / `( expr,x )` operand is parsed as indirect addressing (`jmp ($fffc)`, `lda ($20),y`, `lda ($20,x)`), whereas `( expr )` followed by an operator or `,x` is parsed as an absolute or indexed expression.

### Labels and Constant Assignments

- **Labels** (`name:`) bind `name` to the current program counter (`pc`). Defining the same label twice in the same scope fails with `LdastaError::DuplicateLabel`.
- **Constant assignments** (`name = expr`) bind `name` to the evaluated expression. Constants **may** be reassigned in the same scope:
  ```asm
  c = 1
      lda #c    ; emits A9 01
  c = 2
      lda #c    ; emits A9 02
  ```
- **Forward references & multi-pass convergence**: both `Assembler` and `LayoutBuilder` run an iterative convergence loop (up to 16 passes) before the final emission pass. Forward-referenced labels, chained assignments (`a = b + 1` before `b = c + 1`), forward zero-page shrinking, and `.align`/`.res` calculations all converge automatically without spurious pass-0 errors.

### Assembler Directives

| Directive | Syntax | Behavior |
| --- | --- | --- |
| Byte data | `.byt expr [, expr ...]` | Emits one or more 8-bit values. Fails with `ByteOutOfRange` if any value `> 255`. |
| 16-bit words | `.dsw expr [, expr ...]` | Emits one or more 16-bit little-endian words (low byte first). |
| Reserve bytes | `.res count [, fill]` | Emits `count` copies of `fill` (default `$00`; `fill` must be `0..=255`). |
| Origin | `.org addr` | Standalone `Assembler` only. Before any bytes are emitted (when `pc == sa`), sets the output chunk's start address without padding. Mid-stream, zero-pads forward to `addr`, or fails with `OriginBackwards` if `addr < pc`. **Disallowed inside `LayoutBuilder` sections** (`OrgNotAllowedInSection`). |
| Alignment | `.align boundary [, fill]` | Pads forward to the next multiple of `boundary` using `fill` (default `$00`). Fails with `InvalidAlignment` if `boundary == 0`, or `ByteOutOfRange` if `fill > 255`. |
| Assertion | `.assert lhs <op> rhs [, "msg"]` | Evaluated on the final pass. Supports `==`, `!=`, `<`, `<=`, `>`, `>=` and an optional double-quoted error message. Fails with `AssertionFailed`. |
| Binary table | `.include_table name` | Inserts raw bytes registered under `name` in `Inclusions` (via `.with_data(&inclusions)`). |
| Lexical scope | `.(` and `.)` | Opens and closes a local scope (see [Section 4](#4-local-labels-and-lexical-scopes)). |

Example using directives together:

```asm
start:
    .assert >* == >end, "routine must not cross a page boundary"
    ldx #0
loop:
    lda table,x
    sta $0400,x
    inx
    cpx #table_end - table
    bne loop
    rts
end:

    .align 16, $ea
table:
    .byt $01, $02, <start, >start
table_end:
    .dsw start, table
```

### Preprocessor Directives

`preprocess_and_parse(src, &defines)` performs conditional line filtering before parsing, using the `SymbolTable` passed as `defines`:

| Directive | Active When |
| --- | --- |
| `#ifdef SYMBOL` | `defines.labels.contains_key("SYMBOL")` is `true` (even if its value is `0`) |
| `#ifndef SYMBOL` | `!defines.labels.contains_key("SYMBOL")` |
| `#if SYMBOL` | `defines.get("SYMBOL")` exists and its value is `> 0` |
| `#else` | Inverts the active state of the innermost `#ifdef` / `#ifndef` / `#if` block |
| `#endif` | Closes the innermost conditional block |

> **Important:** Preprocessor directives only inspect the `defines: &SymbolTable` passed into `preprocess_and_parse`. They do **not** see labels or `name = expr` assignments declared inside the assembly source itself.

---

## 4. Local Labels and Lexical Scopes

`ldasta` provides `xa`-style lexical scopes using `.(` to open a scope and `.)` to close it. Scopes let you reuse short, descriptive names like `loop:`, `done:`, `skip:`, or `tmp:` in every routine without colliding.

### Basic & Nested Scopes

Sibling scopes and nested scopes are completely isolated from one another:

```asm
.(
    lda bar        ; resolves to s0::bar ($11)
    .(
        lda bar    ; resolves to s0::s1::bar ($22)
        rts
    bar:
        .byt $22
    .)
bar:
    .byt $11
.)

.(
    lda bar        ; resolves to s2::bar ($33)
    rts
bar:
    .byt $33
.)
```

An inner-only symbol cannot be referenced after its closing `.)`—attempting to do so returns `LdastaError::LabelNotFound`.

### Unqualified Lookup & Shadowing

When resolving an unqualified identifier (no leading `@`):

1. The assembler searches from the **innermost (current) scope outward** toward the root scope.
2. It stops at the **first scope that declares the symbol** (via a label, assignment, or pre-populated `SymbolTable`).
3. Because the assembler pre-scans all items before pass 0, a forward-referenced label or constant defined later in the current scope **cleanly shadows** any outer symbol of the same name—even on pass 0:

```asm
bar = $1234        ; outer root symbol

.(
    lda bar        ; resolves to INNER bar ($0804), never leaks $1234
    rts
bar:
    inx
.)

    lda bar        ; outside the scope: resolves to OUTER bar ($1234)
```

### Parent-Scope Access & Exporting with `@`

Prepending one or more `@` characters targets an enclosing scope **exactly `k` levels up** from the current scope depth (`@` = parent, `@@` = grandparent, etc.).

#### 1. Exporting Labels & Constants Outward

A common pattern is wrapping an entire subroutine in `.( ... .)` and using `@` on its public entry point or exported constants so only the intended API is visible to the outer scope:

```asm
    jsr clear_screen     ; calls the exported label
    lda #screen_chars    ; reads the exported constant
    rts

.(
@screen_chars = 40
@clear_screen:           ; defined in the parent (root) scope
    ldx #screen_chars
loop:                    ; private to this scope!
    lda #$20
    sta $0400 - 1,x
    dex
    bne loop
    rts
.)
```

#### 2. Referencing Shadowed Parent Symbols

Inside nested scopes, `@sym` and `@@sym` let you reach past an inner shadowing definition to a specific enclosing scope:

```asm
foo:                 ; root (depth 0)
    inx
.(
foo:                 ; depth 1
    inx
    .(
    foo:             ; depth 2
        inx
        jsr @@foo    ; calls root foo (depth 0)
        jsr @foo     ; calls parent foo (depth 1)
        jsr foo      ; calls local foo (depth 2)
        rts
    .)
.)
```

> **Strict level matching:** An `@`-prefixed reference looks up **strictly** at `depth - k` and does **not** continue walking further outward if the symbol is not defined at that exact level. For example, at depth 2, if `root_only` is defined at depth 0 (root), `lda #root_only` and `lda #@@root_only` both succeed, whereas `lda #@root_only` fails with `LabelNotFound("@root_only")`.

### How Scoped Symbols Appear in `SymbolTable`

Root-level symbols are stored under their plain name (`clear_screen`). Scoped symbols are stored under deterministic mangled names using sequential scope IDs (`s0::loop`, `s0::s1::bar`).

### Scope Rules & Errors

- Every `.(` must have a matching `.)`; otherwise assembly fails with `UnclosedScope` or `UnexpectedScopeClose`.
- Using more `@` prefixes than the current nesting depth (e.g., `@foo` at root depth 0, or `@@foo` at depth 1) fails with `ScopeUnderflow`.
- Defining a duplicate label in the same target scope—including exporting `@dup:` into a parent scope that already defines `dup:`—fails with `DuplicateLabel`.
- In `LayoutBuilder`, each section must close all scopes it opens (an unclosed scope in one section fails rather than leaking into the next), and scope IDs are unique across all sections so sibling scopes in different sections never collide.

---

## 5. Working with Symbol Tables

`SymbolTable` is a thin wrapper around `HashMap<String, Address>` (`Address` is a type alias for `usize`):

```rust,ignore
pub struct SymbolTable {
    pub labels: std::collections::HashMap<String, Address>,
}
```

Key methods:
- `SymbolTable::new()` — creates an empty table.
- `st.set_label(name: &str, address: Address)` — inserts or overwrites a symbol.
- `st.get(name: &str) -> Option<&Address>` — looks up a symbol's resolved address/value.

### 1. Passing Symbols Into the Preprocessor & Assembler

Use `SymbolTable` to inject C64 memory map constants, feature flags, or values computed in Rust:

```rust
use ldasta::{Assembler, SymbolTable, preprocess_and_parse};

let mut st = SymbolTable::new();
st.set_label("BORDER", 0xd020);
st.set_label("BG", 0xd021);
st.set_label("PAL", 1);           // enables `#if PAL`

let src = r#"
entry:
    lda #$00
    sta BORDER
    #if PAL
        lda #$06
    #else
        lda #$0e
    #endif
    sta BG
    rts
"#;

// Pass `st` to the preprocessor (for #if/#ifdef/#ifndef) AND to the assembler (for operands)
let items = preprocess_and_parse(src, &st).unwrap();
let chunk = Assembler::new()
    .with_values(&st)
    .assemble(0x080d, &items)
    .unwrap();
```

In `LayoutBuilder`, pass external symbols the same way with `.with_values(&st)`.

### 2. Inspecting Resolved Symbols After Assembly

Both `Assembler::assemble` (and `asm!`) and `LayoutBuilder::build` return the final populated `SymbolTable`:

- Standalone `Assembler` / `asm!`: stored on `chunk.symbols`.
- `LayoutBuilder`: stored on `layout.symbols` (and also cloned onto each `DataChunk` in `layout.chunks` and `layout.merged_chunk(...)`).

You can query resolved addresses for entry points, self-modifying code patch locations, emulator test assertions, or symbol dumps:

```rust,ignore
let entry_addr = *chunk.symbols.get("entry").expect("entry label missing");
println!("Entry point: ${entry_addr:04x}");

// Iterate all symbols (sorted by address)
let mut entries: Vec<_> = chunk.symbols.labels.iter().collect();
entries.sort_by_key(|&(_, addr)| *addr);
for (name, addr) in entries {
    println!("${addr:04x}  {name}");
}
```

What you will find in an output `SymbolTable`:
- All symbols injected via `.with_values(...)`
- All root-level labels and constant assignments
- Scoped symbols under mangled names (`s0::loop`, `s0::s1::bar`)
- For `LayoutBuilder`: the four auto-generated symbols per section (`<sec>_run`, `<sec>_load`, `<sec>_size`, `<sec>_end`)
- `"*"`: the final program counter reached during assembly

### 3. Sharing Symbols Between Separate Assembly Steps

If you assemble one chunk first (for instance, a runtime library or data block) and want a second assembly pass to reference its labels, pass the first chunk's symbol table into `.with_values(&first.symbols)`:

```rust,ignore
let lib = asm!(0xc000, "helper:\n inx\n rts").unwrap();

let items = preprocess_and_parse("jsr helper\n rts", &lib.symbols).unwrap();
let main_chunk = Assembler::new()
    .with_values(&lib.symbols)
    .assemble(0x080d, &items)
    .unwrap();
```

*(For multi-section programs with mutual or forward references across sections, prefer [`LayoutBuilder`](#7-the-layout-manager-layoutbuilder) instead of manual multi-step chaining.)*

---

## 6. DataChunks and Binary Utilities

A `DataChunk` represents a contiguous block of bytes anchored at a 16-bit memory address, together with its associated `SymbolTable`:

```rust,ignore
#[derive(Clone, Debug, PartialEq)]
pub struct DataChunk {
    pub data: Vec<u8>,
    pub addr: Address,
    pub symbols: SymbolTable,
}
```

### Creating `DataChunk`s

| Source | Example |
| --- | --- |
| From raw bytes + address | `DataChunk::new(&[0xa9, 0x00, 0x60], 0x080d)` |
| From an in-memory `.prg` slice (2-byte LE header + payload) | `DataChunk::from_prg_contents(&bytes)` |
| From a `.prg` file on disk | `ldasta::utils::read_prg("music.prg")?` |
| C64 BASIC `SYS` stub at `$0801` | `ldasta::sysline(0x080d)` (requires `999 < sa <= 65535`; 12 bytes for `< 10000`, 13 bytes for `>= 10000`) |
| Assembling code | `asm!(...)`, `Assembler::assemble(...)`, `LayoutOutput::chunks()`, `LayoutOutput::merged_chunk(...)` |

### Inspecting & Combining `DataChunk`s

- `chunk.addr` — start load address (`usize`)
- `chunk.len()` — byte length (`chunk.data.len()`)
- `chunk.end_addr()` — exclusive end address (`chunk.addr + chunk.data.len()`)
- `Display` formatting — prints as `0x080d-0x0810:     3 bytes`
- `DataChunk::concatenate(&lhs, &rhs)` — joins two chunks into a single `DataChunk` starting at `lhs.addr`:
  - Asserts `rhs.addr >= lhs.end_addr()` (chunks must be ordered and non-overlapping).
  - Automatically zero-fills (`0x00`) any address gap between `lhs.end_addr()` and `rhs.addr`.
  - Note: `DataChunk::concatenate` returns a chunk with a fresh empty `SymbolTable`. If you need a custom fill byte or want symbols preserved, use `LayoutOutput::merged_chunk(fill)`.

```rust
use ldasta::{asm, sysline, DataChunk};

let header = sysline(0x080d);                // $0801..$080d (12 bytes)
let code = asm!(0x080d, "inc $d020\n rts").unwrap();
let combined = DataChunk::concatenate(&header, &code);

println!("{combined}");                      // 0x0801-0x0811:    16 bytes
assert_eq!(combined.addr, 0x0801);
assert_eq!(combined.end_addr(), 0x0811);
```

### Reading, Writing & Byte Helpers (`ldasta::utils`)

```rust,ignore
use ldasta::utils::{read_prg, write_prg, write_bin, lo, hi, pack16};

// Write a Commodore 64 .prg (prepends 2-byte little-endian load address)
write_prg("out.prg", &combined)?;

// Read a .prg back into a DataChunk
let loaded = read_prg("out.prg")?;
assert_eq!(loaded.addr, 0x0801);

// Write raw bytes with no 2-byte header
write_bin("out.bin", &combined.data)?;

// 16-bit address helpers
assert_eq!(lo(0x1234), 0x34);
assert_eq!(hi(0x1234), 0x12);
assert_eq!(pack16(0x1234), vec![0x34, 0x12]);
```

### Testing a `DataChunk` in the Built-In Emulator

`DataChunk` plugs straight into `ldasta::emu::Emu` for fast, cycle-exact verification of assembled routines:

```rust
use ldasta::{asm, Address};
use ldasta::emu::{BusListener, Emu};

struct NoopLogger;
impl BusListener for NoopLogger {
    fn log(&mut self, _cycle: usize, _address: Address, _data: u8, _write: bool) {}
}

let chunk = asm!(0x080d, "lda #$2a\n sta $02\n rts").unwrap();

let mut emu = Emu::new();
emu.load(&chunk);                      // loads chunk.data at chunk.addr
let mut log = NoopLogger;
emu.call(chunk.addr, 100, &mut log);   // runs until RTS or 100-cycle limit

assert_eq!(emu.peek(0x0002), 0x2a);
assert_eq!(emu.acc(), 0x2a);
```

---

## 7. The Layout Manager (`LayoutBuilder`)

When your program grows beyond a single contiguous block—mixing BASIC headers, zero-page variables, relocated routines, lookup tables, screen buffers, or multi-stage init/runtime overlays—use `LayoutBuilder`.

### Core Concepts

#### 1. Fluent Active-Section API

`LayoutBuilder` uses a fluent builder pattern. Each method that creates or selects a section makes it the **active section**, and subsequent placement methods configure that active section:

- **Creating / populating sections**:
  - `.declare_section(name)` — declares an empty assembly section upfront (useful for configuring placement first, then appending code later).
  - `.section_asm(name, items)` — creates a new assembly section from `Vec<AsmNode>` (errors with `DuplicateSection` if `name` already exists).
  - `.append_asm(name, items)` — appends `Vec<AsmNode>` to an existing assembly section, or creates one if it does not exist yet (errors with `IncompatibleSectionAppend` if `name` is a `Bytes` or `Reserve` section).
  - `.section_bytes(name, bytes)` — adds a raw binary section (`Vec<u8>`), e.g., graphics, SID music, or `sysline(addr).data`.
  - `.reserve(name, size)` — reserves `size` bytes of uninitialized memory (automatically sets `no_load` so it emits 0 bytes into output chunks while still generating symbols and participating in phase overlap checks).
- **Seeding globals**:
  - `.with_values(&symbol_table)` — seeds global symbols visible to all assembly sections.
  - `.with_data(&inclusions)` — seeds binary tables for `.include_table`.

#### 2. Load Placement vs. Run Placement

Every section has a **run address** (where its code/data lives when executed—used as the program counter during assembly) and an optional **load address** (where its bytes are placed in the output `DataChunk`s):

| Placement Configuration | `load_addr` | `run_addr` | Typical Use |
| --- | --- | --- | --- |
| `.run_fixed(A)` | `Some(A)` | `A` | Fixed-address code/data loaded in place |
| `.load_fixed(A)` | `Some(A)` | `A` | Fixed-address raw bytes or code loaded in place |
| `.load_after("prev")` | `Some(prev_load + prev_size)` | `= load_addr` | Packed contiguously right after `"prev"` |
| `.load_after("prev").run_fixed(R)` | `Some(prev_load + prev_size)` | `R` | Relocated section (packed in PRG, copied to `R` at runtime) |
| `.load_fixed(L).run_fixed(R)` | `Some(L)` | `R` | Fixed load address `L`, relocated to `R` at runtime |
| `.no_load().run_fixed(R)` | `None` | `R` | Zero-page variables or uninitialized RAM (`.res`) |
| `.reserve(name, N).run_fixed(R)` | `None` | `R` | Fixed-size BSS buffer (screen RAM, work buffers) |

Additional modifiers:
- `.run_aligned(align)` — rounds the resolved `run_addr` up to the next multiple of `align` (does **not** pad `load_addr`; to emit padding bytes inside a loadable section, use `.align` inside the assembly source).
- `.phase("name")` — tags the section with a lifetime phase for runtime overlap checking.

> **Note:** The `.org` directive is **not allowed** inside `LayoutBuilder` sections (it returns `LdastaError::OrgNotAllowedInSection`). Control section addresses with `.run_fixed()`, `.load_fixed()`, and `.load_after()` instead.

#### 3. Auto-Injected Section Symbols

For every section named `<name>`, `LayoutBuilder` automatically defines four symbols accessible from **any** assembly section (even before the section is defined) and present in `LayoutOutput.symbols`:

| Symbol | Value |
| --- | --- |
| `<name>_run` | Resolved runtime start address |
| `<name>_load` | Resolved load address (falls back to `run_addr` if `no_load`) |
| `<name>_size` | Final byte size of the section |
| `<name>_end` | `run_addr + size` |

#### 4. Overlap Checking & Phases

When `.build()` runs, `LayoutBuilder` validates two kinds of collisions (skipping zero-size sections):

1. **Load-time overlap (`SectionLoadOverlap`)**: No two loadable sections (`!no_load`) may overlap in load memory.
2. **Run-time overlap (`SectionRunOverlap`)**: No two sections sharing the same `.phase("...")` may overlap in run memory. Sections in *different* phases (e.g., `"init"` vs. `"runtime"`) are explicitly allowed to reuse the same runtime addresses!

#### 5. `LayoutOutput`

`.build()` returns `Result<LayoutOutput, LdastaError>`:

- `layout.chunks()` / `layout.chunks`: `Vec<DataChunk>`, sorted by load address. Immediately adjacent loadable sections are automatically **coalesced** into a single contiguous `DataChunk`.
- `layout.merged_chunk(fill: u8) -> Result<DataChunk, LdastaError>`: merges all loadable chunks into one `DataChunk`, filling any gaps between non-adjacent chunks with `fill` (e.g., `0x00`), and attaches `layout.symbols`.
- `layout.symbols`: the complete `SymbolTable`.
- `layout.sections`: `HashMap<String, SectionInfo>` giving each section's `name`, `load_addr: Option<Address>`, `run_addr: Address`, `size: usize`, and `phase: Option<String>`.

---

### Simple Examples

#### Example 1: A Basic Multi-Section C64 `.prg`

Pack a BASIC `SYS` stub, main code, and a binary data table contiguously starting at `$0801`, with automatic cross-section label resolution:

```rust,no_run
use ldasta::{LayoutBuilder, SymbolTable, preprocess_and_parse, sysline};
use ldasta::utils::write_prg;

let st = SymbolTable::new();
let code_src = r#"
    ldx #0
loop:
    lda palette_load,x
    sta $0400,x
    inx
    cpx #palette_size
    bne loop
    rts
"#;
let code_items = preprocess_and_parse(code_src, &st).unwrap();

let layout = LayoutBuilder::new()
    .section_bytes("basic", sysline(0x080d).data)
    .load_fixed(0x0801)
    .section_asm("main", code_items)
    .load_after("basic")
    .section_bytes("palette", vec![0x01, 0x02, 0x03, 0x04])
    .load_after("main")
    .build()
    .unwrap();

// All three sections are adjacent, so they coalesce into a single chunk at $0801
assert_eq!(layout.chunks().len(), 1);
assert_eq!(layout.sections["main"].run_addr, 0x080d);

let prg = layout.merged_chunk(0x00).unwrap();
write_prg("demo.prg", &prg).unwrap();
```

#### Example 2: Separate Load & Run Addresses (Relocating Code to Zero Page)

Pack a fast routine right after the init code in the `.prg` file, assemble it to run at `$0010`, and copy it into place at startup using the auto-generated `payload_load`, `payload_run`, and `payload_size` symbols:

```rust
use ldasta::{LayoutBuilder, SymbolTable, preprocess_and_parse};

let st = SymbolTable::new();

let init_items = preprocess_and_parse(
    r#"
        ldx #0
    copy_loop:
        lda payload_load,x
        sta payload_run,x
        inx
        cpx #payload_size
        bne copy_loop
        jsr payload_run
        rts
    "#,
    &st,
)
.unwrap();

let payload_items = preprocess_and_parse(
    r#"
    payload_start:
        lda #$42
        sta $02
        rts
    "#,
    &st,
)
.unwrap();

let layout = LayoutBuilder::new()
    .section_asm("init", init_items)
    .run_fixed(0x080d)
    .section_asm("payload", payload_items)
    .load_after("init")     // stored directly after init in the output chunk
    .run_fixed(0x0010)      // assembled to run at $0010
    .build()
    .unwrap();

// Still one contiguous loadable chunk at $080d!
assert_eq!(layout.chunks().len(), 1);
assert_eq!(layout.sections["payload"].run_addr, 0x0010);
assert_eq!(
    layout.sections["payload"].load_addr,
    Some(0x080d + layout.sections["init"].size)
);
```

#### Example 3: Zero-Page Variables & Incremental `declare_section` / `append_asm`

Declare `"zp"` (`no_load`) and `"code"` once up front, then let each subsystem append its own zero-page allocations and routines without manually tracking ZP addresses:

```rust
use ldasta::{LayoutBuilder, SymbolTable, preprocess_and_parse};

let st = SymbolTable::new();

let zp_player = preprocess_and_parse("player_x: .res 1\n player_y: .res 1", &st).unwrap();
let zp_score  = preprocess_and_parse("score:    .res 2", &st).unwrap();

let code_player = preprocess_and_parse("move_player: inc player_x\n rts", &st).unwrap();
let code_score  = preprocess_and_parse("add_score:   inc score\n rts", &st).unwrap();

let layout = LayoutBuilder::new()
    .declare_section("zp")
    .run_fixed(0x0002)
    .no_load()                    // not emitted into output chunks
    .declare_section("code")
    .run_fixed(0x080d)
    .append_asm("zp", zp_player)
    .append_asm("code", code_player)
    .append_asm("zp", zp_score)
    .append_asm("code", code_score)
    .build()
    .unwrap();

assert_eq!(layout.symbols.get("player_x"), Some(&0x0002));
assert_eq!(layout.symbols.get("player_y"), Some(&0x0003));
assert_eq!(layout.symbols.get("score"),    Some(&0x0004));
assert_eq!(layout.sections["zp"].load_addr, None);
assert_eq!(layout.chunks().len(), 1); // only "code" is emitted
```

#### Example 4: BSS Reservations (`reserve`) & Lifetime Phases (`phase`)

Use `reserve` for runtime buffers (like screen memory) and `phase` to let one-shot initialization code safely share memory that runtime buffers will later overwrite—while still catching accidental overlaps within the same phase:

```rust
use ldasta::{LayoutBuilder, LdastaErrorKind};

// Init code and runtime screen buffer both run at $7000 -> OK (different phases)
let layout = LayoutBuilder::new()
    .section_bytes("init_code", vec![0x60; 64])
    .load_fixed(0x080d)
    .run_fixed(0x7000)
    .phase("init")
    .reserve("screen", 1000)      // no_load, emits 0 bytes
    .run_fixed(0x7000)
    .phase("runtime")
    .section_bytes("runtime_code", vec![0x60; 32])
    .load_after("init_code")
    .run_fixed(0x7400)            // after $7000 + 1000 ($73e8) -> OK
    .phase("runtime")
    .build()
    .unwrap();

assert_eq!(layout.sections["screen"].size, 1000);
assert_eq!(layout.sections["screen"].load_addr, None);

// If runtime_code overlapped screen in the same phase, build() catches it:
let err = LayoutBuilder::new()
    .reserve("screen", 1000)
    .run_fixed(0x7000)
    .phase("runtime")
    .section_bytes("runtime_code", vec![0x60; 32])
    .run_fixed(0x7200)
    .phase("runtime")
    .build()
    .unwrap_err();

assert!(matches!(err.kind, LdastaErrorKind::SectionRunOverlap { .. }));
```

#### Example 5: Aligning Runtime Addresses & Filling Gaps

```rust
use ldasta::LayoutBuilder;

// run_aligned rounds run_addr up to a boundary (load_addr stays packed)
let aligned = LayoutBuilder::new()
    .section_bytes("header", vec![0; 5])
    .load_fixed(0x1000)
    .section_bytes("table", vec![0xea; 4])
    .load_after("header")
    .run_aligned(16)
    .build()
    .unwrap();

assert_eq!(aligned.sections["table"].load_addr, Some(0x1005));
assert_eq!(aligned.sections["table"].run_addr, 0x1010);

// Non-adjacent loadable sections produce separate chunks, or one gap-filled chunk via merged_chunk
let gapped = LayoutBuilder::new()
    .section_bytes("a", vec![0x11, 0x22])
    .load_fixed(0x1000)
    .section_bytes("b", vec![0x33, 0x44])
    .load_fixed(0x1005)
    .build()
    .unwrap();

assert_eq!(gapped.chunks().len(), 2);
let merged = gapped.merged_chunk(0x00).unwrap();
assert_eq!(merged.data, vec![0x11, 0x22, 0x00, 0x00, 0x00, 0x33, 0x44]);
```

---

## 8. Binary Inclusions and `.org`

Building on the `preprocess_and_parse` + `Assembler` pipeline from [Section 2](#source-files-with-preprocess_and_parse-and-assembler), you can register binary blobs computed in Rust with `Inclusions` and embed them inline via `.include_table`, or use `.org` to control the start address directly from assembly:

```rust
use ldasta::{Assembler, Inclusions, SymbolTable, preprocess_and_parse};

let mut st = SymbolTable::new();
st.set_label("SCREEN", 0x0400);

// Register binary tables computed in Rust (e.g., sine tables, charsets, sprites)
let sine: Vec<u8> = (0..16)
    .map(|i| (((i as f64) * std::f64::consts::TAU / 16.0).sin() * 127.0 + 128.0) as u8)
    .collect();
let inclusions = Inclusions::from([("sine_table", sine)]);

let src = r#"
    .org $080d
start:
    lda sine_data
    sta SCREEN
    rts

sine_data:
    .include_table sine_table
"#;

let items = preprocess_and_parse(src, &st).unwrap();
let chunk = Assembler::new()
    .with_values(&st)
    .with_data(&inclusions)
    .assemble(0x0800, &items) // .org $080d at start overrides initial sa
    .unwrap();

assert_eq!(chunk.addr, 0x080d);
assert_eq!(chunk.symbols.get("start"), Some(&0x080d));
```

`Inclusions` also works identically with `LayoutBuilder::new().with_data(&inclusions)`.

---

## 9. Error Reference (`LdastaError` / `LdastaErrorKind`)

`LdastaError` wraps an `LdastaErrorKind` along with optional source provenance (`loc: Option<SourceLoc>`) and section context (`section: Option<String>`), rendering as `[section 'name'] origin:line: message | snippet` (or `[section 'name'] origin (line N): message | snippet` when `origin` already contains `:`) when context is present.

| Error Variant (`LdastaErrorKind`) | Cause |
| --- | --- |
| `SyntaxError { message }` | Strict line parsing failed (e.g., unsupported `//` comments or unexpected trailing characters). |
| `PreprocessorError { message }` | Malformed `#if` / `#ifdef` / `#ifndef` / `#else` / `#endif` directive or unclosed block at EOF. |
| `TableNotFound { name }` | `.include_table` referenced a table name not registered in `Inclusions`. |
| `LabelNotFound(name)` | A referenced symbol was not defined in the visible scope chain (or at the exact target scope for `@`-prefixed lookups). |
| `DuplicateLabel { name }` | Two labels with the same name were defined in the same scope (including via `@` export). |
| `InvalidAddressingMode` | The instruction does not support the given operand or width hint (e.g., `lda ($ac00)`, `inx.z`, `bne.w`, `stx.w $10,y`). |
| `BranchOutOfRange { pc, delta }` | A relative branch target is outside `-128..=127` bytes from the instruction after the branch. |
| `ByteOutOfRange { pc, value }` | A value `> 255` was passed to `.byt`, a `.res`/`.align` fill byte, or an immediate operand or `.z`-hinted instruction. |
| `DivisionByZero` | `/` or `%` had a zero right-hand operand during final evaluation. |
| `OriginBackwards { pc, target }` | `.org` targeted an address lower than the current `pc` (or `merged_chunk` encountered overlapping chunks). |
| `InvalidAlignment { pc, boundary }` | `.align 0` or `.run_aligned(0)` was specified. |
| `AssertionFailed { pc, msg }` | An `.assert` condition evaluated to false on the final pass. |
| `UnclosedScope` | A `.(` scope was opened without a matching `.)` before the end of the input/section. |
| `UnexpectedScopeClose` | A `.)` appeared with no matching `.(`. |
| `ScopeUnderflow { symbol, levels, depth }` | An identifier had more leading `@` prefixes than the current scope nesting depth. |
| `InvalidPrgHeader { len }` | `DataChunk::try_from_prg_contents` received fewer than 2 bytes for the PRG load address header. |
| `OrgNotAllowedInSection { section }` | `.org` was used inside a `LayoutBuilder` section (use `.run_fixed()` / `.load_fixed()` instead). |
| `DuplicateSection { name }` | `declare_section`, `section_asm`, `section_bytes`, or `reserve` was called with an already-existing section name. |
| `IncompatibleSectionAppend { name }` | `append_asm` targeted a section created with `section_bytes` or `reserve`. |
| `UnknownSection { name }` | `load_after` referenced a section name that does not exist. |
| `CyclicSectionDependency { name }` | `load_after` dependencies form a cycle. |
| `MissingSectionAddress { name }` | A section had neither load nor run placement, a `no_load` section had no `run_fixed`, or `load_after` targeted a `no_load` section. |
| `SectionLoadOverlap { first, second, addr }` | Two loadable sections overlapped in load memory. |
| `SectionRunOverlap { phase, first, second, addr }` | Two sections in the same `.phase(...)` overlapped in runtime memory. |
| `LayoutDidNotConverge { max_passes }` | Symbol addresses and section sizes failed to stabilize within 16 passes (e.g., an oscillating `.res` expression). |
| `ParserFailure(msg)` | General failure such as calling `merged_chunk` on a layout with no loadable chunks. |
