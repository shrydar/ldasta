// build.rs
use regex::Regex;

use fs::File;
use std::env;
use std::fs;
use std::io::Write;
use std::path::Path;

fn build_state_machine() -> Result<(), std::io::Error> {
    let out_dir = env::var_os("OUT_DIR").unwrap();
    let sd = include_str!("src/microcode.txt");
    let sdl = sd.len();
    let mut mode = "AddressingMode::Imp";
    let mut state = 0;
    let mut starts = vec![];
    let mut dest = File::create(Path::new(&out_dir).join("state_machine.rs"))?;
    let mut switch = File::create(Path::new(&out_dir).join("state_machine_steps.rs"))?;
    let mut code = String::new();

    writeln!(switch, "impl CPU {{")?;
    writeln!(switch, " fn step(&mut self) {{")?;
    writeln!(switch, "   let mut next = self.mcpc+1;")?;
    writeln!(switch, "   match self.st {{")?;
    for line in sd.lines().map(|l| l.trim()) {
        if line.starts_with("AddressingMode") {
            mode = line;
        } else if line.starts_with("OpCat") {
            writeln!(switch, "\n// {} {}", mode, line)?;
            starts.push((mode, line, state))
        } else {
            let wpos = line.find(" W ").unwrap_or(0);
            let rpos = line.find(" R ").unwrap_or(0);
            if wpos + rpos > 0 {
                let split = wpos.max(rpos);
                let addr = line[2..split].trim();
                let re = Regex::new(r"\b(ab|pc|ptr|latch|wa|x|y|p|s|operation)\b").unwrap();
                let addr = re.replace_all(&addr, "self.$1");
                let write_enable = wpos > 0;
                if !code.is_empty() {
                    writeln!(
                        switch,
                        " {state} => {{ {code:28} {{self.wa={write_enable};self.ab={addr};}} }},"
                    )?;
                }
                code = line[split + 3..]
                    .trim()
                    .to_string()
                    .replace("end();", "next=0;wa=false;ab=pc;")
                    .replace("db", "self.db");
                code = re.replace_all(&code, "self.$1").to_string();
                if code == ";" {
                    code = "".to_string()
                };

                state += 1;
            } else {
                writeln!(switch, " {state} => {{ {code:28} }}")?;
                code = String::new();
            }
        }
    }
    writeln!(switch, "    }}")?;
    writeln!(switch, "   self.mcpc=next;")?;
    writeln!(switch, "  }}")?;
    writeln!(switch, "}}")?;
    writeln!(
        dest,
        "const MICROCODE_SEQUENCE_STARTS:[(AddressingMode,OpCat,usize);{}]=[",
        starts.len()
    )?;
    for (mode, cat, state) in starts {
        writeln!(dest, "    ({},{},{}),", mode, cat, state)?;
    }
    writeln!(dest, "];")?;
    writeln!(dest, "fn state_machine() -> usize {{ {sdl} }}")?;
    Ok(())
}

fn main() {
    let out_dir = env::var_os("OUT_DIR").unwrap();
    let dest_path = Path::new(&out_dir).join("hello.rs");
    fs::write(
        &dest_path,
        "pub fn message() -> &'static str {
            \"Hello, World!\"
        }
        ",
    )
    .unwrap();
    build_state_machine().unwrap();

    println!("cargo::rerun-if-changed=build.rs");
}
