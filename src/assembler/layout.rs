use crate::assembler::Assembler;
use crate::utils::DataChunk;
use crate::{Address, AsmKind, AsmNode, Inclusions, LdastaError, LdastaErrorKind, SymbolTable};
use std::collections::{HashMap, VecDeque};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SectionInfo {
    pub name: String,
    pub load_addr: Option<Address>,
    pub run_addr: Address,
    pub size: usize,
    pub phase: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LayoutOutput {
    pub chunks: Vec<DataChunk>,
    pub symbols: SymbolTable,
    pub sections: HashMap<String, SectionInfo>,
}

impl LayoutOutput {
    pub fn chunks(&self) -> &[DataChunk] {
        &self.chunks
    }

    pub fn merged_chunk(&self, fill: u8) -> Result<DataChunk, LdastaError> {
        if self.chunks.is_empty() {
            return Err(LdastaError::new(LdastaErrorKind::ParserFailure(
                "No chunks to merge".to_string(),
            )));
        }
        let mut data = self.chunks[0].data.clone();
        let start_addr = self.chunks[0].addr;
        for chunk in &self.chunks[1..] {
            let current_end = start_addr + data.len();
            if chunk.addr < current_end {
                return Err(LdastaError::new(LdastaErrorKind::OriginBackwards {
                    pc: current_end,
                    target: chunk.addr,
                }));
            }
            if chunk.addr > current_end {
                data.resize(data.len() + (chunk.addr - current_end), fill);
            }
            data.extend_from_slice(&chunk.data);
        }
        let mut dc = DataChunk::new(&data, start_addr);
        dc.symbols = self.symbols.clone();
        Ok(dc)
    }
}

#[derive(Clone, Debug)]
enum SectionKind {
    Asm(Vec<AsmNode>),
    Bytes(Vec<u8>),
    Reserve(usize),
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum LoadPlacement {
    Unspecified,
    Fixed(Address),
    After(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum RunPlacement {
    InPlace,
    Fixed(Address),
}

#[derive(Clone, Debug)]
struct SectionDef {
    name: String,
    kind: SectionKind,
    load_placement: LoadPlacement,
    run_placement: RunPlacement,
    run_align: Option<usize>,
    no_load: bool,
    phase: Option<String>,
}

pub struct LayoutBuilder {
    sections: Vec<SectionDef>,
    active_section: Option<usize>,
    initial_symbols: SymbolTable,
    initial_data: Inclusions,
    deferred_errors: Vec<LdastaError>,
}

fn align_up(addr: usize, align: usize) -> usize {
    if align == 0 {
        addr
    } else {
        let rem = addr % align;
        if rem == 0 { addr } else { addr + align - rem }
    }
}

impl LayoutBuilder {
    pub fn new() -> Self {
        Self {
            sections: Vec::new(),
            active_section: None,
            initial_symbols: SymbolTable::new(),
            initial_data: Inclusions::new(),
            deferred_errors: Vec::new(),
        }
    }

    pub fn with_values(mut self, values: &SymbolTable) -> Self {
        self.initial_symbols.labels.extend(values.labels.clone());
        self
    }

    pub fn with_data(mut self, tables: &Inclusions) -> Self {
        self.initial_data.0.extend(tables.0.clone());
        self
    }

    fn find_section(&self, name: &str) -> Option<usize> {
        self.sections.iter().position(|s| s.name == name)
    }

    pub fn declare_section(mut self, name: impl Into<String>) -> Self {
        let name_str = name.into();
        if self.find_section(&name_str).is_some() {
            self.deferred_errors.push(LdastaError::new(
                LdastaErrorKind::DuplicateSection { name: name_str },
            ));
        } else {
            let def = SectionDef {
                name: name_str,
                kind: SectionKind::Asm(Vec::new()),
                load_placement: LoadPlacement::Unspecified,
                run_placement: RunPlacement::InPlace,
                run_align: None,
                no_load: false,
                phase: None,
            };
            self.sections.push(def);
            self.active_section = Some(self.sections.len() - 1);
        }
        self
    }

    pub fn section_asm(mut self, name: impl Into<String>, items: Vec<AsmNode>) -> Self {
        let name_str = name.into();
        if self.find_section(&name_str).is_some() {
            self.deferred_errors.push(LdastaError::new(
                LdastaErrorKind::DuplicateSection { name: name_str },
            ));
        } else {
            let def = SectionDef {
                name: name_str,
                kind: SectionKind::Asm(items),
                load_placement: LoadPlacement::Unspecified,
                run_placement: RunPlacement::InPlace,
                run_align: None,
                no_load: false,
                phase: None,
            };
            self.sections.push(def);
            self.active_section = Some(self.sections.len() - 1);
        }
        self
    }

    pub fn append_asm(mut self, name: impl Into<String>, items: Vec<AsmNode>) -> Self {
        let name_str = name.into();
        if let Some(idx) = self.find_section(&name_str) {
            match self.sections[idx].kind {
                SectionKind::Asm(ref mut existing_items) => {
                    existing_items.extend(items);
                    self.active_section = Some(idx);
                }
                _ => {
                    self.deferred_errors.push(LdastaError::new(
                        LdastaErrorKind::IncompatibleSectionAppend { name: name_str },
                    ));
                    self.active_section = Some(idx);
                }
            }
        } else {
            let def = SectionDef {
                name: name_str,
                kind: SectionKind::Asm(items),
                load_placement: LoadPlacement::Unspecified,
                run_placement: RunPlacement::InPlace,
                run_align: None,
                no_load: false,
                phase: None,
            };
            self.sections.push(def);
            self.active_section = Some(self.sections.len() - 1);
        }
        self
    }

    pub fn section_bytes(mut self, name: impl Into<String>, bytes: Vec<u8>) -> Self {
        let name_str = name.into();
        if self.find_section(&name_str).is_some() {
            self.deferred_errors.push(LdastaError::new(
                LdastaErrorKind::DuplicateSection { name: name_str },
            ));
        } else {
            let def = SectionDef {
                name: name_str,
                kind: SectionKind::Bytes(bytes),
                load_placement: LoadPlacement::Unspecified,
                run_placement: RunPlacement::InPlace,
                run_align: None,
                no_load: false,
                phase: None,
            };
            self.sections.push(def);
            self.active_section = Some(self.sections.len() - 1);
        }
        self
    }

    pub fn reserve(mut self, name: impl Into<String>, size: usize) -> Self {
        let name_str = name.into();
        if self.find_section(&name_str).is_some() {
            self.deferred_errors.push(LdastaError::new(
                LdastaErrorKind::DuplicateSection { name: name_str },
            ));
        } else {
            let def = SectionDef {
                name: name_str,
                kind: SectionKind::Reserve(size),
                load_placement: LoadPlacement::Unspecified,
                run_placement: RunPlacement::InPlace,
                run_align: None,
                no_load: true,
                phase: None,
            };
            self.sections.push(def);
            self.active_section = Some(self.sections.len() - 1);
        }
        self
    }

    pub fn run_fixed(mut self, addr: Address) -> Self {
        if let Some(idx) = self.active_section {
            self.sections[idx].run_placement = RunPlacement::Fixed(addr);
        }
        self
    }

    pub fn run_aligned(mut self, align: usize) -> Self {
        if align == 0 {
            self.deferred_errors
                .push(LdastaError::new(LdastaErrorKind::InvalidAlignment {
                    pc: 0,
                    boundary: 0,
                }));
        } else if let Some(idx) = self.active_section {
            self.sections[idx].run_align = Some(align);
        }
        self
    }

    pub fn load_fixed(mut self, addr: Address) -> Self {
        if let Some(idx) = self.active_section {
            self.sections[idx].load_placement = LoadPlacement::Fixed(addr);
            self.sections[idx].no_load = false;
        }
        self
    }

    pub fn load_after(mut self, prev_section: impl Into<String>) -> Self {
        let prev_name = prev_section.into();
        if let Some(idx) = self.active_section {
            self.sections[idx].load_placement = LoadPlacement::After(prev_name);
            self.sections[idx].no_load = false;
        }
        self
    }

    pub fn no_load(mut self) -> Self {
        if let Some(idx) = self.active_section {
            self.sections[idx].no_load = true;
        }
        self
    }

    pub fn phase(mut self, phase: impl Into<String>) -> Self {
        let phase_str = phase.into();
        if let Some(idx) = self.active_section {
            self.sections[idx].phase = Some(phase_str);
        }
        self
    }

    pub fn build(self) -> Result<LayoutOutput, LdastaError> {
        // 1. Surface deferred errors
        if let Some(err) = self.deferred_errors.into_iter().next() {
            return Err(err);
        }

        // Reject .org directives inside LayoutBuilder sections
        for sec in &self.sections {
            if let SectionKind::Asm(ref items) = sec.kind {
                for node in items {
                    if let AsmKind::Org { .. } = node.kind {
                        return Err(LdastaError::new(LdastaErrorKind::OrgNotAllowedInSection {
                            section: sec.name.clone(),
                        })
                        .with_section(&sec.name)
                        .with_loc_opt(node.loc.clone()));
                    }
                }
            }
        }

        let name_to_idx: HashMap<String, usize> = self
            .sections
            .iter()
            .enumerate()
            .map(|(i, s)| (s.name.clone(), i))
            .collect();

        // 2. Validate load_after references and check cycles
        let mut adj: Vec<Vec<usize>> = vec![Vec::new(); self.sections.len()];
        let mut in_degree: Vec<usize> = vec![0; self.sections.len()];

        for (i, sec) in self.sections.iter().enumerate() {
            if let LoadPlacement::After(ref target_name) = sec.load_placement {
                let target_idx = name_to_idx.get(target_name).copied().ok_or_else(|| {
                    LdastaError::new(LdastaErrorKind::UnknownSection {
                        name: target_name.clone(),
                    })
                    .with_section(&sec.name)
                })?;
                if self.sections[target_idx].no_load {
                    return Err(LdastaError::new(LdastaErrorKind::MissingSectionAddress {
                        name: target_name.clone(),
                    })
                    .with_section(&sec.name));
                }
                adj[target_idx].push(i);
                in_degree[i] += 1;
            }
        }

        let mut queue: VecDeque<usize> = VecDeque::new();
        for (i, &deg) in in_degree.iter().enumerate() {
            if deg == 0 {
                queue.push_back(i);
            }
        }

        let mut topo_order = Vec::with_capacity(self.sections.len());
        while let Some(u) = queue.pop_front() {
            topo_order.push(u);
            for &v in &adj[u] {
                in_degree[v] -= 1;
                if in_degree[v] == 0 {
                    queue.push_back(v);
                }
            }
        }

        if topo_order.len() < self.sections.len() {
            for (i, &deg) in in_degree.iter().enumerate() {
                if deg > 0 {
                    return Err(LdastaError::new(LdastaErrorKind::CyclicSectionDependency {
                        name: self.sections[i].name.clone(),
                    })
                    .with_section(&self.sections[i].name));
                }
            }
        }

        // Validate address placement rules upfront
        for sec in &self.sections {
            if sec.no_load {
                if let RunPlacement::InPlace = sec.run_placement {
                    return Err(LdastaError::new(LdastaErrorKind::MissingSectionAddress {
                        name: sec.name.clone(),
                    })
                    .with_section(&sec.name));
                }
            } else if let LoadPlacement::Unspecified = sec.load_placement {
                if let RunPlacement::InPlace = sec.run_placement {
                    return Err(LdastaError::new(LdastaErrorKind::MissingSectionAddress {
                        name: sec.name.clone(),
                    })
                    .with_section(&sec.name));
                }
            }
        }

        // Multi-pass symbol and size convergence
        const MAX_SIZING_PASSES: usize = 16;

        let mut section_sizes: HashMap<String, usize> = HashMap::new();
        for sec in &self.sections {
            let sz = match &sec.kind {
                SectionKind::Bytes(b) => b.len(),
                SectionKind::Reserve(r) => *r,
                SectionKind::Asm(_) => 0,
            };
            section_sizes.insert(sec.name.clone(), sz);
        }

        let mut assembler = Assembler::new()
            .with_values(&self.initial_symbols)
            .with_data(&self.initial_data);

        // Pre-scan all assembly sections in definition order so declared symbols
        // and deterministic scope IDs are established before pass 0.
        assembler.reset_scopes();
        for sec in &self.sections {
            if let SectionKind::Asm(items) = &sec.kind {
                assembler
                    .prescan_items(items)
                    .map_err(|e| e.with_section(&sec.name))?;
            }
        }

        let mut section_resolved_addrs: HashMap<String, (Option<Address>, Address)> =
            HashMap::new();
        let mut section_emitted: HashMap<String, Vec<u8>> = HashMap::new();

        let mut asm_pass = 0;
        let mut sizing_step = 0;

        loop {
            let is_final_pass = asm_pass == 2;
            let prev_state =
                (asm_pass == 1).then(|| (section_sizes.clone(), assembler.values().labels.clone()));

            // Step A: Resolve addresses in topological order
            for &idx in &topo_order {
                let sec = &self.sections[idx];
                let (load_addr, run_addr) =
                    resolve_section_addrs(sec, &section_resolved_addrs, &section_sizes)?;
                section_resolved_addrs.insert(sec.name.clone(), (load_addr, run_addr));
            }

            // Step B: Inject 4 symbols per section
            for sec in &self.sections {
                let (load_addr, run_addr) = section_resolved_addrs[&sec.name];
                let sz = section_sizes[&sec.name];
                let l_addr = load_addr.unwrap_or(run_addr);
                let end_addr = run_addr + sz;

                let values = assembler.values_mut();
                values.set_label(&format!("{}_run", sec.name), run_addr);
                values.set_label(&format!("{}_load", sec.name), l_addr);
                values.set_label(&format!("{}_size", sec.name), sz);
                values.set_label(&format!("{}_end", sec.name), end_addr);
            }

            // Step C: Assemble sections in definition order
            assembler.reset_scopes();
            for sec in &self.sections {
                let (_load_addr, run_addr) = section_resolved_addrs[&sec.name];
                let (sz, emitted) = match &sec.kind {
                    SectionKind::Bytes(b) => (b.len(), is_final_pass.then(|| b.clone())),
                    SectionKind::Reserve(r) => (*r, is_final_pass.then(Vec::new)),
                    SectionKind::Asm(items) => {
                        let res = assembler
                            .assemble_items_pass(run_addr, items, asm_pass)
                            .map_err(|e| e.with_section(&sec.name))?;
                        (res.len(), is_final_pass.then_some(res))
                    }
                };
                section_sizes.insert(sec.name.clone(), sz);
                if let Some(bytes) = emitted {
                    section_emitted.insert(sec.name.clone(), bytes);
                }
            }

            if is_final_pass {
                break;
            }

            if let Some((prev_sizes, prev_labels)) = prev_state {
                if section_sizes == prev_sizes && assembler.values().labels == prev_labels {
                    asm_pass = 2;
                    continue;
                }
            }

            sizing_step += 1;
            if sizing_step >= MAX_SIZING_PASSES {
                return Err(LdastaError::new(LdastaErrorKind::LayoutDidNotConverge {
                    max_passes: MAX_SIZING_PASSES,
                }));
            }
            asm_pass = 1;
        }

        // 3. Overlap Validation
        // A. Load-time collisions for non-empty sections with no_load == false
        let mut loadable_sections: Vec<&SectionDef> = self
            .sections
            .iter()
            .filter(|s| !s.no_load && section_sizes[&s.name] > 0)
            .collect();

        loadable_sections.sort_by_key(|s| section_resolved_addrs[&s.name].0.unwrap());

        if loadable_sections.len() > 1 {
            let mut prev_end = section_resolved_addrs[&loadable_sections[0].name]
                .0
                .unwrap()
                + section_sizes[&loadable_sections[0].name];
            let mut prev_name = &loadable_sections[0].name;

            for sec in &loadable_sections[1..] {
                let sec_load = section_resolved_addrs[&sec.name].0.unwrap();
                let sec_size = section_sizes[&sec.name];
                if sec_load < prev_end {
                    return Err(LdastaError::new(LdastaErrorKind::SectionLoadOverlap {
                        first: prev_name.clone(),
                        second: sec.name.clone(),
                        addr: sec_load,
                    }));
                }
                if sec_load + sec_size > prev_end {
                    prev_end = sec_load + sec_size;
                    prev_name = &sec.name;
                }
            }
        }

        // B. Run-time collisions for non-empty sections with phase: Some(p)
        let mut phase_map: HashMap<&str, Vec<&SectionDef>> = HashMap::new();
        for sec in &self.sections {
            if let Some(ref p) = sec.phase {
                if section_sizes[&sec.name] > 0 {
                    phase_map.entry(p.as_str()).or_default().push(sec);
                }
            }
        }

        for (phase_name, mut phase_secs) in phase_map {
            phase_secs.sort_by_key(|s| section_resolved_addrs[&s.name].1);
            if phase_secs.len() > 1 {
                let mut prev_end = section_resolved_addrs[&phase_secs[0].name].1
                    + section_sizes[&phase_secs[0].name];
                let mut prev_name = &phase_secs[0].name;

                for sec in &phase_secs[1..] {
                    let sec_run = section_resolved_addrs[&sec.name].1;
                    let sec_size = section_sizes[&sec.name];
                    if sec_run < prev_end {
                        return Err(LdastaError::new(LdastaErrorKind::SectionRunOverlap {
                            phase: phase_name.to_string(),
                            first: prev_name.clone(),
                            second: sec.name.clone(),
                            addr: sec_run,
                        }));
                    }
                    if sec_run + sec_size > prev_end {
                        prev_end = sec_run + sec_size;
                        prev_name = &sec.name;
                    }
                }
            }
        }

        // 4. Emit LayoutOutput
        let mut sections_info: HashMap<String, SectionInfo> = HashMap::new();
        for sec in &self.sections {
            let (load_addr, run_addr) = section_resolved_addrs[&sec.name];
            let size = section_sizes[&sec.name];
            sections_info.insert(
                sec.name.clone(),
                SectionInfo {
                    name: sec.name.clone(),
                    load_addr: if sec.no_load { None } else { load_addr },
                    run_addr,
                    size,
                    phase: sec.phase.clone(),
                },
            );
        }

        let mut chunks: Vec<DataChunk> = Vec::new();
        for sec in loadable_sections {
            let load_addr = section_resolved_addrs[&sec.name].0.unwrap();
            let data = section_emitted.remove(&sec.name).unwrap_or_default();
            if data.is_empty() {
                continue;
            }
            if let Some(last) = chunks.last_mut() {
                if last.addr + last.data.len() == load_addr {
                    last.data.extend_from_slice(&data);
                    continue;
                }
            }
            let mut dc = DataChunk::new(&data, load_addr);
            dc.symbols = assembler.values().clone();
            chunks.push(dc);
        }

        Ok(LayoutOutput {
            chunks,
            symbols: assembler.values().clone(),
            sections: sections_info,
        })
    }
}

fn resolve_section_addrs(
    sec: &SectionDef,
    resolved: &HashMap<String, (Option<Address>, Address)>,
    sizes: &HashMap<String, usize>,
) -> Result<(Option<Address>, Address), LdastaError> {
    let load_addr: Option<Address>;
    let mut run_addr: Address;

    if sec.no_load {
        load_addr = None;
        if let RunPlacement::Fixed(addr) = sec.run_placement {
            run_addr = addr;
        } else {
            return Err(LdastaError::new(LdastaErrorKind::MissingSectionAddress {
                name: sec.name.clone(),
            })
            .with_section(&sec.name));
        }
    } else {
        let mut determined_load = None;
        match &sec.load_placement {
            LoadPlacement::Fixed(addr) => {
                determined_load = Some(*addr);
            }
            LoadPlacement::After(prev_name) => {
                let (prev_load, _) = resolved[prev_name];
                let prev_sz = sizes[prev_name];
                let prev_l = prev_load.ok_or_else(|| {
                    LdastaError::new(LdastaErrorKind::MissingSectionAddress {
                        name: prev_name.clone(),
                    })
                    .with_section(&sec.name)
                })?;
                determined_load = Some(prev_l + prev_sz);
            }
            LoadPlacement::Unspecified => {
                if let RunPlacement::Fixed(addr) = sec.run_placement {
                    determined_load = Some(addr);
                }
            }
        }
        load_addr = determined_load;

        match sec.run_placement {
            RunPlacement::Fixed(addr) => {
                run_addr = addr;
            }
            RunPlacement::InPlace => {
                if let Some(l) = load_addr {
                    run_addr = l;
                } else {
                    return Err(LdastaError::new(LdastaErrorKind::MissingSectionAddress {
                        name: sec.name.clone(),
                    })
                    .with_section(&sec.name));
                }
            }
        }
    }

    if let Some(align) = sec.run_align {
        run_addr = align_up(run_addr, align);
    }

    Ok((load_addr, run_addr))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assembler::preprocess_and_parse;
    use crate::emu::{BusListener, Emu};

    struct NoopLogger;
    impl BusListener for NoopLogger {
        fn log(&mut self, _cycle: usize, _address: Address, _data: u8, _write: bool) {}
    }

    #[test]
    fn test_staged_load_vs_run_relocation_with_emu() {
        let init_src = concat!(
            "    ldx #0\n",
            "copy_loop:\n",
            "    lda payload_load,x\n",
            "    sta payload_run,x\n",
            "    inx\n",
            "    cpx #payload_size\n",
            "    bne copy_loop\n",
            "    jsr payload_run\n",
            "    rts\n",
        );

        let payload_src = concat!(
            "payload_start:\n",
            "    lda #$42\n",
            "    sta $02\n",
            "    rts\n",
        );

        let dummy_st = SymbolTable::new();
        let init_items = preprocess_and_parse(init_src, &dummy_st).unwrap();
        let payload_items = preprocess_and_parse(payload_src, &dummy_st).unwrap();

        let layout = LayoutBuilder::new()
            .section_asm("init", init_items)
            .run_fixed(0x080d)
            .section_asm("payload", payload_items)
            .load_after("init")
            .run_fixed(0x0010)
            .build()
            .unwrap();

        assert_eq!(layout.chunks.len(), 1);
        let chunk = &layout.chunks[0];
        assert_eq!(chunk.addr, 0x080d);

        let mut emu = Emu::new();
        emu.load(chunk);
        let mut logger = NoopLogger;
        emu.call(0x080d, 200, &mut logger);

        assert_eq!(emu.mem.data[0x02], 0x42);
        assert_eq!(layout.sections["payload"].run_addr, 0x0010);
        assert_eq!(
            layout.sections["payload"].load_addr,
            Some(0x080d + layout.sections["init"].size)
        );
    }

    #[test]
    fn test_incremental_append_and_declare() {
        let st = SymbolTable::new();
        let zp_sub1 = preprocess_and_parse("zp_var1: .res 2", &st).unwrap();
        let zp_sub2 = preprocess_and_parse("zp_var2: .res 1", &st).unwrap();

        let code_sub1 = preprocess_and_parse("sub1: lda zp_var1\n rts", &st).unwrap();
        let code_sub2 = preprocess_and_parse("sub2: lda zp_var2\n rts", &st).unwrap();

        let layout = LayoutBuilder::new()
            .declare_section("zp")
            .run_fixed(0x0002)
            .no_load()
            .declare_section("code")
            .run_fixed(0x080d)
            .append_asm("zp", zp_sub1)
            .append_asm("code", code_sub1)
            .append_asm("zp", zp_sub2)
            .append_asm("code", code_sub2)
            .build()
            .unwrap();

        assert_eq!(layout.sections["zp"].run_addr, 0x0002);
        assert_eq!(layout.sections["zp"].size, 3);
        assert_eq!(layout.sections["zp"].load_addr, None);

        assert_eq!(layout.symbols.get("zp_var1"), Some(&0x0002));
        assert_eq!(layout.symbols.get("zp_var2"), Some(&0x0004));

        assert_eq!(layout.chunks.len(), 1);
        assert_eq!(layout.chunks[0].addr, 0x080d);

        // Calling append_asm on brand-new section without declare_section
        let brand_new_items = preprocess_and_parse("lda #$10\n rts", &st).unwrap();
        let layout2 = LayoutBuilder::new()
            .append_asm("extra", brand_new_items)
            .run_fixed(0x1000)
            .build()
            .unwrap();

        assert_eq!(layout2.sections["extra"].run_addr, 0x1000);
        assert_eq!(layout2.chunks.len(), 1);
        assert_eq!(layout2.chunks[0].addr, 0x1000);

        // Duplicate section name on section_asm
        let dup_err = LayoutBuilder::new()
            .section_asm("foo", vec![])
            .run_fixed(0x1000)
            .section_asm("foo", vec![])
            .run_fixed(0x2000)
            .build()
            .unwrap_err();
        assert_eq!(
            dup_err.kind,
            LdastaErrorKind::DuplicateSection {
                name: "foo".to_string()
            }
        );

        // IncompatibleSectionAppend on section_bytes
        let incomp_err = LayoutBuilder::new()
            .section_bytes("data", vec![1, 2, 3])
            .load_fixed(0x2000)
            .append_asm("data", vec![AsmNode::new(AsmKind::Comment)])
            .build()
            .unwrap_err();
        assert_eq!(
            incomp_err.kind,
            LdastaErrorKind::IncompatibleSectionAppend {
                name: "data".to_string()
            }
        );
    }

    #[test]
    fn test_phase_aware_overlap_checking() {
        // Init at $7000 and runtime at $7000 succeed because phases are different
        let layout = LayoutBuilder::new()
            .section_bytes("init_code", vec![0x60; 10])
            .load_fixed(0x0800)
            .run_fixed(0x7000)
            .phase("init")
            .section_bytes("runtime_buf", vec![0x00; 10])
            .load_after("init_code")
            .run_fixed(0x7000)
            .phase("runtime")
            .build();
        assert!(layout.is_ok());

        // Two runtime sections overlapping at $7000 fail
        let err = LayoutBuilder::new()
            .section_bytes("runtime_code", vec![0x60; 10])
            .load_fixed(0x0800)
            .run_fixed(0x7000)
            .phase("runtime")
            .section_bytes("runtime_buf", vec![0x00; 10])
            .load_after("runtime_code")
            .run_fixed(0x7005)
            .phase("runtime")
            .build()
            .unwrap_err();

        assert_eq!(
            err.kind,
            LdastaErrorKind::SectionRunOverlap {
                phase: "runtime".to_string(),
                first: "runtime_code".to_string(),
                second: "runtime_buf".to_string(),
                addr: 0x7005,
            }
        );
    }

    #[test]
    fn test_load_overlap_detection() {
        let err = LayoutBuilder::new()
            .section_bytes("sec1", vec![0xaa; 16])
            .load_fixed(0x0800)
            .section_bytes("sec2", vec![0xbb; 16])
            .load_fixed(0x0808)
            .build()
            .unwrap_err();

        assert_eq!(
            err.kind,
            LdastaErrorKind::SectionLoadOverlap {
                first: "sec1".to_string(),
                second: "sec2".to_string(),
                addr: 0x0808,
            }
        );
    }

    #[test]
    fn test_bss_reserve_and_merged_chunk() {
        // Reserve emits 0 bytes into chunks() while still catching collisions with another runtime section
        let err = LayoutBuilder::new()
            .reserve("screen", 1000)
            .run_fixed(0x6c78)
            .phase("runtime")
            .section_bytes("code", vec![0x60; 10])
            .run_fixed(0x6e00)
            .phase("runtime")
            .build()
            .unwrap_err();

        assert_eq!(
            err.kind,
            LdastaErrorKind::SectionRunOverlap {
                phase: "runtime".to_string(),
                first: "screen".to_string(),
                second: "code".to_string(),
                addr: 0x6e00,
            }
        );

        // Valid reserve emits 0 bytes into chunks()
        let layout = LayoutBuilder::new()
            .reserve("screen", 1000)
            .run_fixed(0x6c78)
            .phase("runtime")
            .section_bytes("code", vec![0x60; 10])
            .run_fixed(0x7060)
            .phase("runtime")
            .build()
            .unwrap();

        assert_eq!(layout.chunks.len(), 1);
        assert_eq!(layout.chunks[0].addr, 0x7060);
        assert_eq!(layout.sections["screen"].size, 1000);
        assert_eq!(layout.sections["screen"].load_addr, None);

        // merged_chunk(0x00) zero-fills gaps between non-adjacent load sections
        let layout_gaps = LayoutBuilder::new()
            .section_bytes("chunk1", vec![0x11, 0x22])
            .load_fixed(0x1000)
            .section_bytes("chunk2", vec![0x33, 0x44])
            .load_fixed(0x1005)
            .build()
            .unwrap();

        assert_eq!(layout_gaps.chunks.len(), 2);
        let merged = layout_gaps.merged_chunk(0x00).unwrap();
        assert_eq!(merged.addr, 0x1000);
        assert_eq!(merged.data, vec![0x11, 0x22, 0x00, 0x00, 0x00, 0x33, 0x44]);

        // merged_chunk on empty returns Err
        let empty_layout = LayoutBuilder::new()
            .reserve("bss", 100)
            .run_fixed(0x2000)
            .build()
            .unwrap();
        assert!(empty_layout.merged_chunk(0x00).is_err());
    }

    #[test]
    fn test_layout_errors_and_alignment() {
        // UnknownSection
        let err1 = LayoutBuilder::new()
            .section_bytes("b", vec![1])
            .load_after("nonexistent")
            .build()
            .unwrap_err();
        assert_eq!(
            err1.kind,
            LdastaErrorKind::UnknownSection {
                name: "nonexistent".to_string(),
            }
        );

        // CyclicSectionDependency
        let err2 = LayoutBuilder::new()
            .section_bytes("a", vec![1])
            .load_after("b")
            .section_bytes("b", vec![1])
            .load_after("a")
            .build()
            .unwrap_err();
        assert!(matches!(
            err2.kind,
            LdastaErrorKind::CyclicSectionDependency { .. }
        ));

        // MissingSectionAddress
        let err3 = LayoutBuilder::new()
            .section_asm("foo", vec![])
            .build()
            .unwrap_err();
        assert_eq!(
            err3.kind,
            LdastaErrorKind::MissingSectionAddress {
                name: "foo".to_string(),
            }
        );

        // InvalidAlignment 0
        let err4 = LayoutBuilder::new()
            .section_bytes("foo", vec![1])
            .run_fixed(0x1000)
            .run_aligned(0)
            .build()
            .unwrap_err();
        assert_eq!(
            err4.kind,
            LdastaErrorKind::InvalidAlignment { pc: 0, boundary: 0 }
        );

        // run_aligned alignment behavior
        let layout = LayoutBuilder::new()
            .section_bytes("header", vec![0; 5])
            .load_fixed(0x1000)
            .section_bytes("aligned_body", vec![0xea; 4])
            .load_after("header")
            .run_aligned(16)
            .build()
            .unwrap();

        // header: load 0x1000, size 5 (ends 0x1005)
        // aligned_body: load 0x1005, run 0x1010
        assert_eq!(layout.sections["aligned_body"].load_addr, Some(0x1005));
        assert_eq!(layout.sections["aligned_body"].run_addr, 0x1010);
        assert_eq!(layout.symbols.get("aligned_body_load"), Some(&0x1005));
        assert_eq!(layout.symbols.get("aligned_body_run"), Some(&0x1010));
    }

    #[test]
    fn test_org_rejected_in_layout_section() {
        let st = SymbolTable::new();
        let items = preprocess_and_parse(".org $2000\n lda #0", &st).unwrap();
        let err = LayoutBuilder::new()
            .section_asm("main", items)
            .run_fixed(0x1000)
            .build()
            .unwrap_err();

        assert_eq!(
            err.kind,
            LdastaErrorKind::OrgNotAllowedInSection {
                section: "main".to_string(),
            }
        );
        assert_eq!(err.section.as_deref(), Some("main"));
    }

    #[test]
    fn test_multi_hop_load_after_forward_ref_convergence() {
        let st = SymbolTable::new();
        let s1_items = preprocess_and_parse("lda s4_label\n rts", &st).unwrap();
        let s2_items = preprocess_and_parse(".byt $01, $02", &st).unwrap();
        let s3_items = preprocess_and_parse(".align 16\n .byt $aa, $bb", &st).unwrap();
        let s4_items = preprocess_and_parse("s4_label:\n lda #$42\n rts", &st).unwrap();

        let layout = LayoutBuilder::new()
            .section_asm("s1", s1_items)
            .load_fixed(0x1000)
            .section_asm("s2", s2_items)
            .load_after("s1")
            .section_asm("s3", s3_items)
            .load_after("s2")
            .section_asm("s4", s4_items)
            .load_after("s3")
            .build()
            .unwrap();

        // s1 at $1000: lda (3) + rts (1) -> size 4 -> end $1004
        // s2 at $1004: 2 bytes -> size 2 -> end $1006
        // s3 at $1006: .align 16 (pad 10 to $1010) + 2 bytes -> size 12 -> end $1012
        // s4 at $1012: s4_label is at $1012
        assert_eq!(layout.sections["s1"].run_addr, 0x1000);
        assert_eq!(layout.sections["s2"].run_addr, 0x1004);
        assert_eq!(layout.sections["s3"].run_addr, 0x1006);
        assert_eq!(layout.sections["s4"].run_addr, 0x1012);
        assert_eq!(layout.symbols.get("s4_label"), Some(&0x1012));

        // Verify coalesced chunk and emitted instruction in s1
        assert_eq!(layout.chunks.len(), 1);
        let chunk = &layout.chunks[0];
        assert_eq!(chunk.addr, 0x1000);
        // lda s4_label -> 0xad 0x12 0x10
        assert_eq!(&chunk.data[0..4], &[0xad, 0x12, 0x10, 0x60]);

        // Execute in emulator to verify it reads from s4_label correctly
        let mut emu = Emu::new();
        emu.load(chunk);
        let mut logger = NoopLogger;
        emu.call(0x1000, 50, &mut logger);
        // s4_label starts with lda #$42 (0xa9, 0x42), so reading 0x1012 yields 0xa9
        assert_eq!(emu.cpu.a, 0xa9);
    }

    #[test]
    fn test_new_error_display() {
        let err1 = LdastaError::new(LdastaErrorKind::OrgNotAllowedInSection {
            section: "code".to_string(),
        });
        assert_eq!(
            err1.to_string(),
            ".org directive is not allowed inside layout section 'code' (use .run_fixed() or .load_fixed())"
        );

        let err2 = LdastaError::new(LdastaErrorKind::LayoutDidNotConverge { max_passes: 16 });
        assert_eq!(
            err2.to_string(),
            "Layout symbol/size resolution did not converge within 16 passes"
        );
    }

    #[test]
    fn test_layout_with_width_hints() {
        let st = SymbolTable::new();
        let zp_items = preprocess_and_parse("zp_val:\n .res 1", &st).unwrap();
        let code_items = preprocess_and_parse(
            concat!(
                "start:\n",
                "    lda.z zp_val\n",
                "    sta.w $0000,x\n",
                "    rts\n"
            ),
            &st,
        )
        .unwrap();

        let layout = LayoutBuilder::new()
            .declare_section("zp")
            .run_fixed(0x02)
            .no_load()
            .append_asm("zp", zp_items)
            .declare_section("code")
            .run_fixed(0x080d)
            .append_asm("code", code_items)
            .build()
            .unwrap();

        assert_eq!(layout.symbols.get("zp_val"), Some(&0x0002));
        assert_eq!(layout.chunks.len(), 1);
        let chunk = &layout.chunks[0];
        assert_eq!(chunk.addr, 0x080d);
        // lda.z zp_val -> 0xa5 0x02
        // sta.w $0000,x -> 0x9d 0x00 0x00
        // rts -> 0x60
        assert_eq!(chunk.data, vec![0xa5, 0x02, 0x9d, 0x00, 0x00, 0x60]);
    }

    #[test]
    fn test_layout_did_not_converge() {
        let st = SymbolTable::new();
        let items = preprocess_and_parse(".res 1 - main_size", &st).unwrap();
        let err = LayoutBuilder::new()
            .section_asm("main", items)
            .run_fixed(0x1000)
            .build()
            .unwrap_err();

        assert_eq!(
            err.kind,
            LdastaErrorKind::LayoutDidNotConverge { max_passes: 16 }
        );
    }

    #[test]
    fn test_layout_undefined_symbol_error() {
        let st = SymbolTable::new();
        let items = preprocess_and_parse("lda nonexistent_label\n rts", &st).unwrap();
        let err = LayoutBuilder::new()
            .section_asm("main", items)
            .run_fixed(0x1000)
            .build()
            .unwrap_err();

        assert_eq!(
            err.kind,
            LdastaErrorKind::LabelNotFound("nonexistent_label".to_string())
        );
        assert_eq!(err.section.as_deref(), Some("main"));
        assert_eq!(err.loc.as_ref().map(|l| l.line), Some(1));
    }

    #[test]
    fn test_layout_chained_cross_section_forward_assignments() {
        let st = SymbolTable::new();
        let s1 = preprocess_and_parse("lda #a\n rts", &st).unwrap();
        let s2 = preprocess_and_parse("a = b + 1\n .byt a", &st).unwrap();
        let s3 = preprocess_and_parse("b = c + 1\n c = $40\n .byt b", &st).unwrap();

        let layout = LayoutBuilder::new()
            .section_asm("s1", s1)
            .load_fixed(0x1000)
            .section_asm("s2", s2)
            .load_after("s1")
            .section_asm("s3", s3)
            .load_after("s2")
            .build()
            .unwrap();

        assert_eq!(layout.symbols.get("a"), Some(&0x42));
        assert_eq!(layout.symbols.get("b"), Some(&0x41));
        assert_eq!(layout.symbols.get("c"), Some(&0x40));
        assert_eq!(layout.chunks.len(), 1);
        assert_eq!(layout.chunks[0].data, vec![0xa9, 0x42, 0x60, 0x42, 0x41]);
    }

    #[test]
    fn test_layout_multi_section_scopes_no_collision() {
        let st = SymbolTable::new();
        let s1 = preprocess_and_parse(
            concat!(
                ".(\n",
                "    lda bar\n",
                "    jsr s2_entry\n",
                "    rts\n",
                "bar:\n",
                "    .byt $11\n",
                "    @shared_const = $55\n",
                ".)\n",
            ),
            &st,
        )
        .unwrap();
        let s2 = preprocess_and_parse(
            concat!(
                ".(\n",
                "@s2_entry:\n",
                "    lda bar\n",
                "    ldx #shared_const\n",
                "    rts\n",
                "bar:\n",
                "    .byt $22\n",
                ".)\n",
            ),
            &st,
        )
        .unwrap();

        let layout = LayoutBuilder::new()
            .section_asm("sec1", s1)
            .load_fixed(0x1000)
            .section_asm("sec2", s2)
            .load_after("sec1")
            .build()
            .unwrap();

        // sec1 at $1000:
        //   $1000: lda $1007 (s0::bar) -> ad 07 10
        //   $1003: jsr $1008 (s2_entry) -> 20 08 10
        //   $1006: rts -> 60
        //   $1007: s0::bar: .byt $11 -> 11
        // sec2 at $1008:
        //   $1008: s2_entry: lda $100e (s1::bar) -> ad 0e 10
        //   $100b: ldx #$55 -> a2 55
        //   $100d: rts -> 60
        //   $100e: s1::bar: .byt $22 -> 22
        assert_eq!(layout.sections["sec1"].run_addr, 0x1000);
        assert_eq!(layout.sections["sec1"].size, 8);
        assert_eq!(layout.sections["sec2"].run_addr, 0x1008);
        assert_eq!(layout.sections["sec2"].size, 7);
        assert_eq!(layout.symbols.get("s2_entry"), Some(&0x1008));
        assert_eq!(layout.symbols.get("shared_const"), Some(&0x0055));
        assert_eq!(layout.symbols.get("s0::bar"), Some(&0x1007));
        assert_eq!(layout.symbols.get("s1::bar"), Some(&0x100e));
        assert_eq!(layout.chunks.len(), 1);
        assert_eq!(
            layout.chunks[0].data,
            vec![
                0xad, 0x07, 0x10, 0x20, 0x08, 0x10, 0x60, 0x11, 0xad, 0x0e, 0x10, 0xa2, 0x55, 0x60,
                0x22,
            ]
        );

        // Unclosed scope in sec1 must fail rather than leaking into sec2
        let unclosed_err = LayoutBuilder::new()
            .section_asm("sec1", preprocess_and_parse(".(\n nop", &st).unwrap())
            .load_fixed(0x1000)
            .section_asm("sec2", preprocess_and_parse(".)", &st).unwrap())
            .load_after("sec1")
            .build()
            .unwrap_err();
        assert_eq!(unclosed_err.kind, LdastaErrorKind::UnclosedScope);
        assert_eq!(unclosed_err.section.as_deref(), Some("sec1"));

        // Duplicate root label across two sections fails cleanly
        let dup_err = LayoutBuilder::new()
            .section_asm("sec1", preprocess_and_parse("shared:\n nop", &st).unwrap())
            .load_fixed(0x1000)
            .section_asm("sec2", preprocess_and_parse("shared:\n rts", &st).unwrap())
            .load_after("sec1")
            .build()
            .unwrap_err();
        assert_eq!(
            dup_err.kind,
            LdastaErrorKind::DuplicateLabel {
                name: "shared".to_string(),
            }
        );
        assert_eq!(dup_err.section.as_deref(), Some("sec2"));
    }
}
