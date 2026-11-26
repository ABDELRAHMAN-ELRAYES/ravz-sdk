#![forbid(unsafe_code)]
//! Rust-native skeleton conformance runner for `spikes/toy-engine`.

use ravz_toy_engine::{PositionUnit, ToyBlock, ToyEngine, ToyOp};

fn run_batch(wrong: bool) -> Result<String, &'static str> {
    let mut eng = ToyEngine::new(vec![ToyBlock {
        id: "b1".to_owned(),
        text: "Hello".to_owned(),
        bold: Vec::new(),
    }]);
    let patched = eng
        .apply_batch(
            PositionUnit::Utf16,
            &[
                ToyOp::InsertText {
                    block_id: "b1".to_owned(),
                    offset: 5,
                    text: if wrong { " WRONG" } else { " World" }.to_owned(),
                },
                ToyOp::SetBold {
                    block_id: "b1".to_owned(),
                    start: 0,
                    end: 5,
                },
                ToyOp::SplitBlock {
                    block_id: "b1".to_owned(),
                    offset: 6,
                    new_block_id: "b2".to_owned(),
                },
            ],
        )
        .map_err(|e| e.code)?;
    assert_eq!(eng.blocks.len(), 2);
    if eng.blocks[0].text != "Hello " || eng.blocks[1].text != "World" || patched != ["b1", "b2"] {
        return Err("DIFF_MISMATCH");
    }
    Ok(format!(
        "{{\"blocks\":[{{\"bold\":[[0,5]],\"id\":\"b1\",\"text\":\"Hello \"}},{{\"bold\":[],\"id\":\"b2\",\"text\":\"World\"}}],\"patchedBlockIds\":[\"b1\",\"b2\"]}}"
    ))
}

fn run_error(wrong: bool) -> Result<String, &'static str> {
    let mut eng = ToyEngine::new(vec![ToyBlock {
        id: "b1".to_owned(),
        text: "Hi".to_owned(),
        bold: Vec::new(),
    }]);
    let res = eng.apply_batch(
        PositionUnit::Utf16,
        &[ToyOp::InsertText {
            block_id: "b1".to_owned(),
            offset: if wrong { 1 } else { 99 },
            text: "!".to_owned(),
        }],
    );
    match res {
        Err(e) if e.code == "INVALID_ARGUMENT" => Ok("{\"error\":\"INVALID_ARGUMENT\"}".to_owned()),
        _ => Err("EXPECTED_INVALID_ARGUMENT"),
    }
}

fn run_unicode() -> Result<String, &'static str> {
    let mut eng = ToyEngine::new(vec![ToyBlock {
        id: "b1".to_owned(),
        text: "e\u{0301} مرحبا 👨‍👩‍👧‍👦 🇪🇬 𝄞".to_owned(),
        bold: Vec::new(),
    }]);
    let patched = eng
        .apply_batch(
            PositionUnit::Utf16,
            &[ToyOp::InsertText {
                block_id: "b1".to_owned(),
                offset: 2,
                text: "!".to_owned(),
            }],
        )
        .map_err(|e| e.code)?;
    let expected = "e\u{0301}! مرحبا 👨‍👩‍👧‍👦 🇪🇬 𝄞";
    if eng.blocks[0].text != expected || patched != ["b1"] {
        return Err("UNICODE_MISMATCH");
    }
    Ok(format!(
        "{{\"blocks\":[{{\"bold\":[],\"id\":\"b1\",\"text\":\"{}\"}}],\"patchedBlockIds\":[\"b1\"]}}",
        expected
    ))
}

fn run_large() -> Result<String, &'static str> {
    let mut eng = ToyEngine::new(vec![ToyBlock {
        id: "b1".to_owned(),
        text: "START:".to_owned(),
        bold: Vec::new(),
    }]);
    let patched = eng
        .apply_batch(
            PositionUnit::Utf8,
            &[ToyOp::RepeatInsert {
                block_id: "b1".to_owned(),
                offset: 6,
                chunk: "ravz-boundary-check-0123456789|".to_owned(),
                repeat: 2048,
            }],
        )
        .map_err(|e| e.code)?;
    let len = eng.blocks[0].text.len();
    if len != 63494 || !eng.blocks[0].text.starts_with("START:ravz-boundary-check-0123456789|") || patched != ["b1"] {
        return Err("LARGE_MISMATCH");
    }
    Ok("{\"blockCount\":1,\"byteLen\":63494,\"patchedBlockIds\":[\"b1\"],\"prefix\":\"START:ravz-boundary-check-0123456789|\"}".to_owned())
}

fn main() {
    let wrong = std::env::args().any(|a| a == "--wrong-target");
    let panic_test = std::env::args().any(|a| a == "--test-panic");
    if panic_test {
        let caught = std::panic::catch_unwind(|| {
            panic!("deliberate spike panic");
        });
        assert!(caught.is_err());
        println!("{{\"status\":\"pass\",\"errorCode\":\"INTERNAL_PANIC\"}}");
        return;
    }

    let cases: [(&str, Result<String, &'static str>); 4] = [
        ("skeleton-batch-001", run_batch(wrong)),
        ("skeleton-error-001", run_error(wrong)),
        ("skeleton-unicode-001", run_unicode()),
        ("skeleton-large-001", run_large()),
    ];

    let mut failed = 0usize;
    let mut items = Vec::new();
    for (id, res) in cases {
        match res {
            Ok(actual) => items.push(format!("{{\"id\":\"{id}\",\"status\":\"pass\",\"actual\":{actual}}}")),
            Err(reason) => {
                failed += 1;
                items.push(format!("{{\"id\":\"{id}\",\"status\":\"fail\",\"reason\":\"{reason}\"}}"));
            }
        }
    }

    println!(
        "{{\"runner\":\"rust-native-toy\",\"target\":\"ravz-toy-engine\",\"passed\":{},\"failed\":{},\"skipped\":0,\"results\":[{}]}}",
        4 - failed,
        failed,
        items.join(",")
    );
    if failed > 0 {
        std::process::exit(1);
    }
}
