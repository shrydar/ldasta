use crate::SymbolTable;
use crate::assembler::{Assembler, preprocess_and_parse};
use crate::utils::DataChunk;
use std::collections::HashMap;

#[test]
fn asmtest() {
    let src = concat!("start:\n", "   lda#q\n", "   rts\n");
    let mut st = SymbolTable::new();
    st.set_label("q", 23);

    let ai = preprocess_and_parse(src, &st);

    let assembled = Assembler::new().with_values(&st).assemble(0x080d, &ai);

    assert_eq!(
        assembled,
        DataChunk {
            data: vec![169u8, 23, 96,],
            addr: 2061,
            symbols: SymbolTable {
                labels: HashMap::from([(String::from("start"), 2061), (String::from("q"), 23),]),
            },
        }
    )
}
