#![forbid(unsafe_code)]
//! `STRESS-003`: 10,000+ character Arabic/RTL + English mixed BiDi + multi-codepoint ZWJ Emoji
//! stress suite verifying exact UTF-8 <-> UTF-16 <-> extended grapheme cluster safety across 10k edits.

use ravz_conformance::{DeterministicIdGenerator, MockClock, Prng};
use ravz_doc::{BlockRegistry, Document, NewBlock, ParentId};
use ravz_editor::{DeleteUnit, EditorConfig, EditorEngine, InputIntent, Selection, TextPosition};

#[test]
fn stress_003_10k_arabic_bidi_zwj_emoji_utf16_and_grapheme_torture() {
    let reg = BlockRegistry::with_builtins();
    let mut ids = DeterministicIdGenerator::new();
    let mut doc = Document::with_generator(&mut ids);

    // Repeat a rich chunk containing Arabic diacritics, English LTR, Egyptian flag, family ZWJ, and math symbols.
    let chunk = "مرحبا بالعالم — Hello 👨‍👩‍👧‍👦 🇪🇬 👩🏽‍🔬 شُكْرًا!\n";
    let seed_text = chunk.repeat(260); // > 11,000 Unicode chars (~17k+ UTF-8 bytes)
    assert!(seed_text.chars().count() > 10_000);

    let block_id = doc
        .insert_block(
            ParentId::Root,
            None,
            NewBlock::paragraph(seed_text),
            &reg,
            &mut ids,
        )
        .unwrap();

    let mut engine =
        EditorEngine::new(doc, reg, ids, MockClock::new(1000), EditorConfig::default()).unwrap();

    let tokens = ["أ", "ب", "X", "👨‍👩‍👧‍👦", "🇪🇬", " ", "ً"];
    let mut prng = Prng::new(0xB1D1_0000_0003);

    for step in 0..10_000usize {
        let len_utf16 = engine
            .document()
            .block(block_id)
            .unwrap()
            .content
            .len_utf16();
        let raw_target = if len_utf16 == 0 {
            0
        } else {
            (prng.next_u64() as usize) % (len_utf16 + 1)
        };

        // Pick a valid UTF-16 offset nearest to raw_target (backing off 1 if hitting a low surrogate).
        let u16_pos = {
            let content = &engine.document().block(block_id).unwrap().content;
            if content.utf16_to_utf8(raw_target).is_ok() {
                raw_target
            } else {
                raw_target.saturating_sub(1)
            }
        };
        let u8_pos = engine
            .document()
            .block(block_id)
            .unwrap()
            .content
            .utf16_to_utf8(u16_pos)
            .expect("valid UTF-16 boundary");
        assert_eq!(
            engine
                .document()
                .block(block_id)
                .unwrap()
                .content
                .utf8_to_utf16(u8_pos)
                .unwrap(),
            u16_pos
        );

        engine
            .set_selection(Selection::Collapsed(TextPosition::new(block_id, u8_pos)))
            .unwrap();

        match step % 5 {
            0 | 1 => {
                let tok = tokens[step % tokens.len()];
                engine
                    .dispatch_intent(InputIntent::InsertText {
                        text: tok.to_owned(),
                    })
                    .unwrap();
            }
            2 => {
                engine
                    .dispatch_intent(InputIntent::DeleteBackward {
                        unit: DeleteUnit::Grapheme,
                    })
                    .unwrap();
            }
            3 => {
                engine
                    .dispatch_intent(InputIntent::DeleteForward {
                        unit: DeleteUnit::Grapheme,
                    })
                    .unwrap();
            }
            _ => {
                let cur_u16 = engine
                    .document()
                    .block(block_id)
                    .unwrap()
                    .content
                    .len_utf16();
                let start = u16_pos.min(cur_u16);
                let end = (start + 1).min(cur_u16);
                let safe_end = if engine
                    .document()
                    .block(block_id)
                    .unwrap()
                    .content
                    .utf16_to_utf8(end)
                    .is_ok()
                {
                    end
                } else {
                    start
                };
                let res = engine.dispatch_intent(InputIntent::ReplaceRange {
                    block_id,
                    start_utf16: start,
                    end_utf16: safe_end,
                    text: if step % 2 == 0 {
                        "ن".to_owned()
                    } else {
                        "ك".to_owned()
                    },
                });
                match res {
                    Ok(_)
                    | Err(ravz_editor::EditorError::CannotExecute {
                        command: "ReplaceRange",
                        ..
                    }) => {}
                    Err(e) => panic!("unexpected ReplaceRange error at step {step}: {e}"),
                }
            }
        }
    }

    let final_block = engine.document().block(block_id).unwrap();
    let total_u8 = final_block.content.len_utf8();
    let total_u16 = final_block.content.len_utf16();
    assert_eq!(
        final_block.content.utf8_to_utf16(total_u8).unwrap(),
        total_u16
    );
    assert_eq!(
        final_block.content.utf16_to_utf8(total_u16).unwrap(),
        total_u8
    );
    engine
        .document()
        .validate(&engine.state().registry)
        .expect("final BiDi document valid");
}
