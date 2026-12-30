use super::*;
use crate::docxml::serialize;
use crate::remote::feishu::lens::{self, block_at, canon_block, down, from_feishu};

/// The same three documents read on 2026-12-06 both ways: `GET …/blocks` and `docs_ai` fetch.
const PAIRS: &[(&str, &str, &str)] = &[
    ("all-blocks", include_str!("../../../tests/fixtures/feishu/all-blocks.blocks.json"), include_str!("../../../tests/fixtures/feishu/all-blocks.feishu.xml")),
    ("misc", include_str!("../../../tests/fixtures/feishu/misc.blocks.json"), include_str!("../../../tests/fixtures/feishu/misc.feishu.xml")),
    ("images", include_str!("../../../tests/fixtures/feishu/images.blocks.json"), include_str!("../../../tests/fixtures/feishu/images.feishu.xml")),
];

/// Where two canonical forms part, with some context.
fn diff(a: &str, b: &str) -> String {
    let i = a.char_indices().zip(b.chars()).find(|((_, x), y)| x != y).map_or(a.len().min(b.len()), |((i, _), _)| i);
    let from = a.floor_char_boundary(i.saturating_sub(200));
    format!("\n{}\n{}", &a[from..a.ceil_char_boundary((i + 200).min(a.len()))], &b[b.floor_char_boundary(from.min(b.len()))..b.ceil_char_boundary((i + 200).min(b.len()))])
}

fn items(json: &str) -> Vec<Value> { serde_json::from_str(json).unwrap() }

/// The languages Feishu's block JSON reads leave `language` out for (enums::LANGUAGES, † and unnumbered).
const V1_UNREAD: &[&str] = &["assembly", "csharp", "cpp", "objectivec", "vb", "glsl", "mermaid", "vhdl", "verilog"];

/// What block JSON doesn't carry (the module's doc), taken off the XML side.
fn v1_view(bs: &mut [Block], read: bool) {
    for b in bs {
        match &mut b.kind {
            BlockKind::Heading { seq_auto, .. } => *seq_auto = false,
            BlockKind::Code { lang, caption, lines, .. } => {
                (*caption, *lines) = (None, true);
                b.folded = false;
                if read && V1_UNREAD.contains(&crate::lang::to_token(lang).as_str()) || enums::language_number(&crate::lang::to_token(lang)).is_none() { *lang = crate::lang::PLAIN.into() }
            }
            BlockKind::Table(t) => {
                t.header_rows = t.header_rows.min(1);
                for c in t.rows.iter_mut().flatten() { c.bg = None; c.valign = None; v1_view(&mut c.blocks, read) }
            }
            _ => {}
        }
        v1_view(&mut b.children, read);
    }
}

/// Feishu's two readings of a document agree but for what block JSON leaves out, with the
/// same block ids at the same paths.
#[test]
fn block_json_reads_as_docs_ai_xml() {
    for (name, json, xml) in PAIRS {
        let (from_json, json_ids) = from_blocks(&items(json)).unwrap();
        let (mut from_xml, xml_ids) = from_feishu(xml).unwrap();
        v1_view(&mut from_xml.blocks, true);
        // (and buttons, which block JSON has no element for)
        for b in &mut from_xml.blocks {
            let mut t = RichText::default();
            for (r, m) in b.text.spans() { if m.inline.as_ref().and_then(Inline::button).is_none() { t.push(&b.text.text[r], m.clone()) } }
            b.text = t;
        }
        assert_eq!(from_json.title, from_xml.title, "{name}");
        assert_eq!(json_ids.doc, xml_ids.doc, "{name}");
        let (a, b): (Vec<String>, Vec<String>) = (from_json.blocks.iter().map(canon_block).collect(), from_xml.blocks.iter().map(canon_block).collect());
        let differ: Vec<(&String, &String)> = a.iter().zip(&b).filter(|(a, b)| a != b).collect();
        let expected = match *name {
            // the bookmark docs_ai reads and block JSON calls `undefined`
            "all-blocks" => 1,
            // 👍 and 👫, which docs_ai writes back with no emoji and block JSON as thumbsup / couple; 🐞 (beetle)
            "misc" => differ.iter().filter(|(a, _)| a.starts_with("<callout")).count(),
            _ => 0,
        };
        assert_eq!((a.len(), differ.len()), (b.len(), expected), "{name}: {differ:#?}");
        if *name == "all-blocks" { assert!(differ[0].0.starts_with("<undefined block-type=\"999\"") && differ[0].1.starts_with("<bookmark"), "{differ:#?}") }
        for (_, a, b) in differ.iter().map(|(a, b)| ((), a, b)) { if *name == "misc" { assert!(a.starts_with("<callout") && b.starts_with("<callout"), "{a}\n{b}") } }
        // ids: every one docs_ai gives is block JSON's at the same path
        for (p, id) in &xml_ids.blocks {
            if block_at(&from_xml, p).is_some_and(|b| matches!(&b.kind, BlockKind::Raw { tag, .. } if tag == "bookmark")) { continue }
            assert!(json_ids.blocks.contains(&(p.clone(), id.clone())), "{name}: {p:?} {id}");
        }
    }
}

#[test]
fn block_json_details() {
    let (d, ids) = from_blocks(&items(PAIRS[0].1)).unwrap();
    let x = serialize(&d);
    for want in [r#"<span text-color="red" background-color="light-yellow">彩色</span>"#, r#"<callout emoji="💡" background-color="light-green" border-color="green">"#,
        r#"<pre lang="rust" wrap="true"><code>fn main() {"#, r#"<td colspan="2" rowspan="2">"#, r#"<ol>"#, r#"<li seq="3">三</li>"#, r#"<checkbox done="true">完成</checkbox>"#,
        r#"<column width-ratio="0.3">"#, r#"<whiteboard token="L3ogwbnwihhF5Jb5ruQc8gyPnGe"/>"#, "<latex>\\frac{1}{2}</latex>", r#"<h2 folded="true">"#] {
        assert!(x.contains(want), "{want}\n{x}");
    }
    assert_eq!(ids.doc.as_deref(), Some("WlytdaO9XohS0Jxn0SHcVuiqnFc"));
    // an image: natural size times scale, a caption
    let (d, _) = from_blocks(&items(PAIRS[2].1)).unwrap();
    assert!(d.blocks.iter().any(|b| matches!(&b.kind, BlockKind::Image { width: Some(w), caption: Some(c), .. } if (*w - 120.).abs() < 0.01 && c == "图注")));
    // percent-encoded links, and ones that aren't
    assert_eq!(decode("https%3A%2F%2Fa.com%2F%3Fx%3D1%26y%3D2"), "https://a.com/?x=1&y=2");
    assert_eq!(decode("https://a.com/%E4%B8%AD"), "https://a.com/%E4%B8%AD");
    assert_eq!(decode(&encode("https://a.com/?x=1&y=中")), "https://a.com/?x=1&y=中");
}

/// Halo notes's all-blocks.xml as the lens sends it, written as block JSON and read back: the same
/// document but for what block JSON leaves out.
#[test]
fn down_documents_write_and_read_back() {
    let (pushed, _) = down(&crate::remote::feishu::lens::tests::recorded(include_str!("../../../tests/fixtures/all-blocks.xml")));
    let page = to_page(&pushed, "doc");
    assert!(page.iter().all(|b| b["block_id"].as_str().is_some_and(|i| i == "doc" || i.starts_with("tmp"))));
    let (back, ids) = from_blocks(&page).unwrap();
    assert_eq!(ids.blocks.iter().filter(|(p, _)| p.len() == 1).count(), back.blocks.len());
    let mut want = pushed.clone();
    v1_json_view(&mut want.blocks);
    assert!(lens::equivalent(&back, &want), "{}", diff(&lens::canon_doc(&back), &lens::canon_doc(&want)));
}

/// What a block JSON write leaves out of a lensed document (`to_blocks`' doc).
fn v1_json_view(bs: &mut Vec<Block>) {
    v1_view(bs, false);
    bs.retain(|b| match &b.kind {
        BlockKind::Raw { tag, xml } => ["whiteboard", "sheet", "bitable"].contains(&tag.as_str()) && attr(xml, "token").is_some(),
        BlockKind::Image { src_kind, .. } => src_kind == "src",
        BlockKind::SubPageList | BlockKind::File(_) => false,
        _ => true,
    });
    for b in bs.iter_mut() {
        if let BlockKind::Raw { tag, xml } = &mut b.kind { *xml = format!("<{tag} token=\"{}\"/>", attr(xml, "token").unwrap()) }
        let mut t = RichText::default();
        for (r, m) in b.text.spans() {
            match m.inline.as_ref().map(|i| &i.kind) {
                Some(InlineKind::Button(bt)) => t.push(&bt.text, Marks { inline: None, ..m.clone() }),
                Some(InlineKind::Equation(_) | InlineKind::Reminder(_)) => t.push(&b.text.text[r], m.clone()),
                Some(InlineKind::Other { tag }) if tag == "cite" => t.push(&b.text.text[r], m.clone()),
                Some(_) => t.push(&crate::docxml::raw_summary(&m.inline.as_ref().unwrap().xml).0, Marks { inline: None, ..m.clone() }),
                _ => t.push(&b.text.text[r], m.clone()),
            }
        }
        b.text = t;
        if let BlockKind::Table(tb) = &mut b.kind { for c in tb.rows.iter_mut().flatten().filter(|c| !c.is_covered()) { v1_json_view(&mut c.blocks); if c.blocks.is_empty() { c.blocks.push(Block::text("")) } } }
        v1_json_view(&mut b.children);
        if b.children.is_empty() && matches!(b.kind, BlockKind::Quote | BlockKind::Callout { .. } | BlockKind::Column { .. }) { b.children.push(Block::text("")) }
    }
}

fn round_trips(seed: u64) {
    let mut rng = crate::editor::fuzz_tests::Rng((seed ^ 0xb10c).wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1);
    let local = crate::format_fuzz_tests::random_doc(&mut rng);
    let (pushed, _) = down(&local);
    let (back, ids) = from_blocks(&to_page(&pushed, "doc")).unwrap_or_else(|e| panic!("seed {seed}: {e}"));
    for (p, _) in &ids.blocks { assert!(block_at(&back, p).is_some(), "seed {seed}: {p:?}") }
    let mut want = pushed.clone();
    v1_json_view(&mut want.blocks);
    if want.blocks.is_empty() { want.blocks.push(Block::text("")) }
    assert!(lens::equivalent(&back, &want), "seed {seed}: not equivalent{}", diff(&lens::canon_doc(&back), &lens::canon_doc(&want)));
}

#[test]
fn random_documents_write_and_read_back() {
    use crate::editor::fuzz_tests::{report, run_seeds, seeds_from_env};
    let fails = run_seeds(seeds_from_env(300), round_trips);
    assert!(fails.is_empty(), "{}", report(&fails));
}
