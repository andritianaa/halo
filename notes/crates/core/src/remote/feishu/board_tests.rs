//! L6: boards ⇄ Feishu whiteboards, against the in-memory whiteboard ([`FakeBoard`]) and,
//! ignored by default, the real one (`online_board`).

use super::board::*;
use super::engine::LocalAssets;
use super::{Error, Result};
use crate::board::types::*;
use crate::whiteboard::Board;
use serde_json::{Value, json};
use std::cell::RefCell;
use std::collections::BTreeMap;

const FIXTURE: &str = include_str!("../../../tests/fixtures/board/all-elements.excalidraw");

/// An asset folder in memory.
#[derive(Default)]
struct Mem(RefCell<BTreeMap<String, Vec<u8>>>);
impl LocalAssets for Mem {
    fn read(&self, src: &str) -> Result<Vec<u8>> { self.0.borrow().get(src).cloned().ok_or_else(|| Error::Local(src.into())) }
    fn save(&self, name: &str, bytes: &[u8]) -> Result<String> {
        let src = format!(".assets/{}", super::engine::asset_name(name, bytes));
        self.0.borrow_mut().insert(src.clone(), bytes.to_vec());
        Ok(src)
    }
}

fn fixture() -> Board { Board::from_file(FIXTURE).unwrap() }

fn round(fb: &FakeBoard, b: &Board, s: &State, mem: &Mem, n: usize) -> Synced {
    let token = format!("r{n}");
    sync(fb, b, s, &Options { user: "ou_test", assets: Some(mem), now: 1_800_000_000_000 + n as i64, token: &token }).unwrap()
}

fn el<'a>(b: &'a Board, id: &str) -> &'a Element { b.elements.iter().find(|e| e.id == id).unwrap_or_else(|| panic!("no {id}")) }
fn node_of(fb: &FakeBoard, s: &State, key: &str) -> Value {
    let id = &s.units[key].node;
    absolute(fb.nodes.lock().unwrap().clone()).into_iter().find(|n| n["id"] == json!(id)).unwrap()
}
fn put(fb: &FakeBoard, s: &State, key: &str, patch: Value) { edit(fb, &s.units[key].node, patch) }
/// A Feishu-side edit: `PUT` wants the node's type along.
fn edit(fb: &FakeBoard, id: &str, mut patch: Value) {
    patch["type"] = fb.nodes.lock().unwrap().iter().find(|n| n["id"] == json!(id)).map(|n| n["type"].clone()).unwrap_or_default();
    fb.update("wb", id, &json!({ "node": patch })).unwrap()
}

/// Synced once more without changes on either side: nothing moves.
fn settled(fb: &FakeBoard, b: &Board, s: &State, mem: &Mem, n: usize) {
    let w = fb.writes();
    let again = round(fb, b, s, mem, n);
    assert_eq!((again.pushed, again.changed, fb.writes()), (0, false, w), "not settled: {:?}", again.state.units.keys().collect::<Vec<_>>());
    assert_eq!(&again.state, s);
}

#[test]
fn down_maps_every_kind() {
    let d = down(&fixture(), &BTreeMap::from([("file1".to_string(), "tokimg".to_string())]), "ou_test");
    let by: BTreeMap<&str, &Value> = d.nodes.iter().map(|n| (n["id"].as_str().unwrap(), n)).collect();
    let r = by["rect1"];
    assert_eq!((r["type"].as_str(), r["composite_shape"]["type"].as_str()), (Some("composite_shape"), Some("round_rect")));
    assert_eq!(r["text"]["text"], "Hello world");
    assert_eq!((r["style"]["fill_color"].as_str(), r["style"]["fill_color_type"].as_i64()), (Some("#a5d8ff"), Some(1)));
    assert!(!by.contains_key("text1") && !by.contains_key("text2"), "bound texts go inside their boxes");
    assert_eq!(by["ell1"]["parent_id"], "group:g1");
    let groups: Vec<_> = d.nodes.iter().filter(|n| n["type"] == "group").collect();
    assert_eq!(groups.len(), 2);
    assert_eq!(by["group:g1"]["parent_id"], "group:g2");
    assert_eq!(by["group:g2"]["children"], json!(["group:g1"]));
    let a = &by["arrow1"]["connector"];
    assert_eq!(a["start"]["attached_object"]["id"], "rect1");
    assert_eq!(a["start"]["attached_object"]["snap_to"], "right");
    assert_eq!(a["end"]["attached_object"]["id"], "ell1");
    assert_eq!(by["line1"]["type"], "paint", "a closed line is a stroke");
    assert_eq!(by["draw1"]["type"], "paint");
    assert_eq!(by["img1"]["image"]["token"], "tokimg");
    assert_eq!(by["img1"]["parent_id"], "frame1");
    assert_eq!(by["frame1"]["type"], "section");
    assert_eq!(by["sticky1"]["sticky_note"]["user_id"], "ou_test");
    assert!((0..9).contains(&by["sticky1"]["style"]["theme_fill_color_code"].as_i64().unwrap()), "a palette index, not a colour");
    assert!([Loss::Sketch, Loss::Font, Loss::Pressure, Loss::PolygonFill, Loss::Link, Loss::StickyColor].iter().all(|l| d.losses.contains(l)), "{:?}", d.losses);
    // no image token: the image stays out
    let d = down(&fixture(), &BTreeMap::new(), "ou_test");
    assert!(d.nodes.iter().all(|n| n["id"] != "img1") && d.losses.contains(&Loss::Image));
}

#[test]
fn a_new_board_goes_up_and_settles() {
    let (fb, mem) = (FakeBoard::new(), Mem::default());
    let b = fixture();
    let s = round(&fb, &b, &State::new("wb"), &mem, 1);
    assert!(!s.changed && !s.rebuilt);
    assert_eq!(fb.writes(), 1, "one batch");
    let types: Vec<String> = fb.nodes.lock().unwrap().iter().map(|n| n["type"].as_str().unwrap().to_string()).collect();
    for t in ["composite_shape", "connector", "paint", "image", "section", "sticky_note", "group"] { assert!(types.iter().any(|x| x == t), "{t} in {types:?}") }
    assert!(s.state.files.contains_key("file1"), "the image went up");
    assert_eq!(fb.media.lock().unwrap().values().next().unwrap(), &[0x89, b'P', b'N', b'G', 13, 10, 26, 10]);
    // the connector points at Feishu's ids, the group at its members
    let a = node_of(&fb, &s.state, "arrow1");
    assert_eq!(a["connector"]["start"]["attached_object"]["id"], json!(s.state.units["rect1"].node));
    assert_eq!(node_of(&fb, &s.state, "ell1")["parent_id"], json!(s.state.units["group:g1"].node));
    settled(&fb, &s.board, &s.state, &mem, 2);
}

#[test]
fn feishu_edits_land_on_the_local_elements() {
    let (fb, mem) = (FakeBoard::new(), Mem::default());
    let s = round(&fb, &fixture(), &State::new("wb"), &mem, 1);
    put(&fb, &s.state, "rect1", json!({ "x": 140, "style": { "fill_color": "#ffc9c9", "fill_color_type": 1 }, "text": { "text": "改了 changed" } }));
    put(&fb, &s.state, "arrow1", json!({ "style": { "border_color": "#e03131", "border_color_type": 1 }, "connector": { "end": { "arrow_style": "circle_arrow" } } }));
    let s2 = round(&fb, &s.board, &s.state, &mem, 2);
    assert!(s2.changed && s2.pushed == 0, "Feishu's change is taken, nothing pushed back");
    let (old, new) = (el(&s.board, "rect1"), el(&s2.board, "rect1"));
    assert_eq!((new.x, new.background_color.as_str()), (140., "#ffc9c9"));
    // what Feishu can't hold stays as it was
    assert_eq!((new.fill_style, new.roughness, new.seed, &new.link, &new.extra), (old.fill_style, old.roughness, old.seed, &old.link, &old.extra));
    assert!(new.version > old.version);
    let t = el(&s2.board, "text1");
    assert_eq!(t.text().unwrap().original_text, "改了 changed");
    assert_eq!(t.text().unwrap().font_family, el(&s.board, "text1").text().unwrap().font_family, "the font stays");
    assert!(t.x > new.x && t.x < new.x + new.width, "the label moved with its box");
    let a = el(&s2.board, "arrow1");
    assert_eq!((a.stroke_color.as_str(), a.linear().unwrap().end_arrowhead), ("#e03131", Some(Arrowhead::Circle)));
    assert_eq!(a.linear().unwrap().start_binding, el(&s.board, "arrow1").linear().unwrap().start_binding, "the binding (and its mode) kept");
    // the ellipse wasn't touched by Feishu: exactly as it was
    assert_eq!(el(&s2.board, "ell1"), el(&s.board, "ell1"));
    settled(&fb, &s2.board, &s2.state, &mem, 3);
}

#[test]
fn sections_count_from_their_corner() {
    let (fb, mem) = (FakeBoard::new(), Mem::default());
    let s = round(&fb, &fixture(), &State::new("wb"), &mem, 1);
    let (f, r) = (el(&s.board, "frame1"), el(&s.board, "rect2"));
    let raw = fb.nodes.lock().unwrap().iter().find(|n| n["id"] == json!(s.state.units["rect2"].node)).cloned().unwrap();
    assert_eq!((raw["x"].as_f64(), raw["y"].as_f64()), (Some(r.x - f.x), Some(r.y - f.y)), "Feishu holds it from the section's corner");
    // the section moved on Feishu: what's in it moves along
    let (fx, rx) = (f.x, r.x);
    put(&fb, &s.state, "frame1", json!({ "x": fx + 100. }));
    let s2 = round(&fb, &s.board, &s.state, &mem, 2);
    assert_eq!((el(&s2.board, "frame1").x, el(&s2.board, "rect2").x), (fx + 100., rx + 100.));
    settled(&fb, &s2.board, &s2.state, &mem, 3);
}

#[test]
fn quiet_edits_go_in_place() {
    let (fb, mem) = (FakeBoard::new(), Mem::default());
    let s = round(&fb, &fixture(), &State::new("wb"), &mem, 1);
    let mut b = s.board.clone();
    let e = b.elements.iter_mut().find(|e| e.id == "rect2").unwrap();
    e.x += 30.; e.stroke_color = "#2f9e44".into(); e.version += 1;
    let t = b.elements.iter_mut().find(|e| e.id == "text2").unwrap();
    if let Some(d) = t.text_mut() { d.original_text = "Don't forget".into(); d.text = "Don't forget".into() }
    let w = fb.writes();
    let s2 = round(&fb, &b, &s.state, &mem, 2);
    assert!(!s2.rebuilt && !s2.changed);
    assert_eq!((s2.pushed, fb.writes() - w), (2, 2), "two PUTs");
    let n = node_of(&fb, &s2.state, "rect2");
    assert_eq!((n["x"].as_f64(), n["style"]["border_color"].as_str()), (Some(el(&b, "rect2").x), Some("#2f9e44")));
    assert_eq!(node_of(&fb, &s2.state, "sticky1")["text"]["text"], "Don't forget");
    assert_eq!(s2.state.units["rect1"].node, s.state.units["rect1"].node, "ids kept");
    settled(&fb, &s2.board, &s2.state, &mem, 3);
}

#[test]
fn quiet_deletes_rebuild_without_the_permission() {
    let (fb, mem) = (FakeBoard::new(), Mem::default());
    let s = round(&fb, &fixture(), &State::new("wb"), &mem, 1);
    let mut b = s.board.clone();
    b.elements.retain(|e| e.id != "rect2");
    let s2 = round(&fb, &b, &s.state, &mem, 2);
    assert!(s2.rebuilt);
    assert!(!s2.state.units.contains_key("rect2"));
    assert_ne!(s2.state.units["rect1"].node, s.state.units["rect1"].node, "every node is new");
    assert_eq!(fb.nodes.lock().unwrap().len(), s.state.units.len() - 1);
    settled(&fb, &s2.board, &s2.state, &mem, 3);
}

#[test]
fn quiet_deletes_go_one_by_one_with_the_permission() {
    let (fb, mem) = (FakeBoard::deleting(true), Mem::default());
    let s = round(&fb, &fixture(), &State::new("wb"), &mem, 1);
    let mut b = s.board.clone();
    b.elements.retain(|e| e.id != "draw1");
    let s2 = round(&fb, &b, &s.state, &mem, 2);
    assert!(!s2.rebuilt && s2.pushed == 1);
    assert_eq!(s2.state.units["rect1"].node, s.state.units["rect1"].node);
    settled(&fb, &s2.board, &s2.state, &mem, 3);
}

#[test]
fn feishu_deletes_and_conflicts() {
    let (fb, mem) = (FakeBoard::new(), Mem::default());
    let s = round(&fb, &fixture(), &State::new("wb"), &mem, 1);
    // Feishu deletes the sticky note and moves the rectangle; Halo notes moves the rectangle too
    let sticky = s.state.units["sticky1"].node.clone();
    fb.nodes.lock().unwrap().retain(|n| n["id"] != json!(sticky));
    put(&fb, &s.state, "rect2", json!({ "x": 999 }));
    let mut b = s.board.clone();
    let e = b.elements.iter_mut().find(|e| e.id == "rect2").unwrap();
    e.x = 555.; e.version += 1;
    let s2 = round(&fb, &b, &s.state, &mem, 2);
    assert_eq!(s2.conflicts, 1);
    assert!(s2.board.elements.iter().all(|e| e.id != "sticky1" && e.id != "text2"), "the sticky note and its text are gone");
    assert_eq!(el(&s2.board, "rect2").x, 555., "Halo notes' side wins");
    assert_eq!(node_of(&fb, &s2.state, "rect2")["x"].as_f64(), Some(555.));
    settled(&fb, &s2.board, &s2.state, &mem, 3);
}

/// Nodes as Feishu's own tools make them: theme colours, captions, attachments, sections, groups, a mind map.
fn feishu_drawing(fb: &FakeBoard) {
    let nodes = json!([
        { "id": "a", "type": "composite_shape", "x": 20, "y": 40, "width": 120, "height": 60, "composite_shape": { "type": "round_rect" },
          "style": { "fill_color": "#fff", "border_color": "#000" }, "text": { "text": "开始", "font_size": 16 }, "parent_id": "s" },
        { "id": "b", "type": "composite_shape", "x": 300, "y": 0, "width": 120, "height": 80, "composite_shape": { "type": "diamond" },
          "style": { "fill_color": "#a5d8ff", "fill_color_type": 1, "border_color": "#1971c2", "border_color_type": 1, "border_style": "dash", "border_width": "medium" }, "parent_id": "g" },
        { "id": "b2", "type": "composite_shape", "x": 450, "y": 0, "width": 60, "height": 60, "composite_shape": { "type": "ellipse" }, "parent_id": "g" },
        { "id": "g", "type": "group", "children": ["b", "b2"] },
        { "id": "c", "type": "connector", "connector": { "shape": "straight", "start": { "attached_object": { "id": "a", "snap_to": "right", "position": { "x": 1, "y": 0.5 } }, "arrow_style": "none" },
          "end": { "attached_object": { "id": "b", "snap_to": "left", "position": { "x": 0, "y": 0.5 } }, "arrow_style": "triangle_arrow" },
          "captions": { "data": [{ "text": "是" }] }, "caption_position": 0.4 }, "style": { "border_color": "#2f9e44", "border_color_type": 1 } },
        { "id": "l", "type": "connector", "connector": { "shape": "polyline", "start": { "position": { "x": 0, "y": 200 } }, "end": { "position": { "x": 200, "y": 200 } },
          "turning_points": [{ "x": 100, "y": 80 }] } },
        { "id": "t", "type": "text_shape", "x": 0, "y": 300, "width": 100, "height": 30, "angle": 90, "text": { "text": "说明", "font_size": 20, "text_color": "#e03131", "text_color_type": 1, "horizontal_align": "left" } },
        { "id": "n", "type": "sticky_note", "x": 600, "y": 0, "width": 150, "height": 150, "sticky_note": { "user_id": "ou_x" }, "style": { "theme_fill_color_code": 3 }, "text": { "text": "便签" } },
        { "id": "p", "type": "paint", "x": 0, "y": 400, "width": 100, "height": 50, "paint": { "type": "marker", "width": 3, "color": "#000000", "lines": [{ "x": 0, "y": 0 }, { "x": 50, "y": 25 }, { "x": 100, "y": 0 }] } },
        { "id": "s", "type": "section", "x": -20, "y": -40, "width": 200, "height": 140, "section": { "title": "流程" } },
        { "id": "m", "type": "mind_map", "x": 900, "y": 0, "width": 100, "height": 50 },
    ]);
    fb.create("wb", nodes.as_array().unwrap(), false, "native").unwrap();
}

#[test]
fn feishu_drawings_come_in() {
    let (fb, mem) = (FakeBoard::new(), Mem::default());
    feishu_drawing(&fb);
    let id = |tmp: &str| { let n = fb.nodes.lock().unwrap(); let i = ["a", "b", "b2", "g", "c", "l", "t", "n", "p", "s", "m"].iter().position(|x| *x == tmp).unwrap(); n[i]["id"].as_str().unwrap().to_string() };
    let key = |tmp: &str| key_of_node(&id(tmp), match tmp { "g" => "group", "m" => "mind_map", _ => "composite_shape" });
    let w = fb.writes();
    let s = round(&fb, &Board::default(), &State::new("wb"), &mem, 1);
    assert!(s.changed);
    assert_eq!(fb.writes(), w, "nothing goes back");
    assert!(s.losses.contains(&Loss::FeishuOnly) && s.losses.contains(&Loss::ThemeColor));
    let b = &s.board;
    let a = el(b, &key("a"));
    assert!(matches!(a.kind, Kind::Rectangle) && a.roundness.is_some());
    assert_eq!(a.frame_id.as_deref(), Some(key("s").as_str()));
    let label = el(b, &format!("{}-text", key("a")));
    assert_eq!((label.container_id(), label.text().unwrap().original_text.as_str()), (Some(key("a").as_str()), "开始"));
    let d = el(b, &key("b"));
    assert!(matches!(d.kind, Kind::Diamond));
    assert_eq!((d.stroke_style, d.stroke_width, d.background_color.as_str()), (StrokeStyle::Dashed, 4., "#a5d8ff"));
    let gid = key("g").trim_start_matches(GROUP).to_string();
    assert_eq!((d.group_ids.clone(), el(b, &key("b2")).group_ids.clone()), (vec![gid.clone()], vec![gid]));
    let c = el(b, &key("c"));
    let l = c.linear().unwrap();
    assert_eq!((l.start_binding.as_ref().unwrap().element_id.as_str(), l.end_binding.as_ref().unwrap().element_id.as_str()), (key("a").as_str(), key("b").as_str()));
    assert_eq!((l.start_arrowhead, l.end_arrowhead), (None, Some(Arrowhead::Triangle)));
    assert_eq!(c.points().unwrap().last().copied(), Some([300. - 120., 40. - 30.]), "end at the diamond's left middle, from the box's right middle");
    assert!(a.bound_elements.as_ref().unwrap().iter().any(|x| x.id == c.id && x.kind == BoundType::Arrow), "the box knows its arrow");
    let cap = el(b, &format!("{}-text", key("c")));
    assert_eq!((cap.text().unwrap().original_text.as_str(), cap.text().unwrap().label_position), ("是", Some(Some(0.4))));
    let line = el(b, &key("l"));
    assert!(line.is_line());
    assert_eq!(line.points().unwrap(), &[[0., 0.], [100., 80.], [200., 0.]], "turning points are from the line's corner");
    let t = el(b, &key("t"));
    assert_eq!((t.text().unwrap().original_text.as_str(), t.stroke_color.as_str(), t.text().unwrap().text_align), ("说明", "#e03131", TextAlign::Left));
    assert!((t.angle - std::f64::consts::FRAC_PI_2).abs() < 1e-9);
    let n = el(b, &key("n"));
    assert!(n.is_sticky_note());
    assert_eq!(n.background_color, "#cdf7cc");
    let p = el(b, &key("p"));
    assert!(p.is_freedraw());
    assert_eq!(p.points().unwrap().len(), 3);
    let f = el(b, &key("s"));
    assert_eq!(f.frame_name(), Some("流程"));
    assert!(b.elements.iter().all(|e| !e.id.contains("raw")), "the mind map stays on Feishu");
    settled(&fb, &s.board, &s.state, &mem, 2);
    // then edited here: goes back in place
    let mut b2 = s.board.clone();
    let e = b2.elements.iter_mut().find(|e| e.id == key("n")).unwrap();
    e.y += 50.; e.version += 1;
    let s2 = round(&fb, &b2, &s.state, &mem, 3);
    assert_eq!((s2.pushed, s2.rebuilt), (1, false));
    settled(&fb, &s2.board, &s2.state, &mem, 4);
    // a deletion can't rebuild a board with a mind map on it: it comes back
    let mut b3 = s2.board.clone();
    b3.elements.retain(|e| e.id != key("t"));
    let s3 = round(&fb, &b3, &s2.state, &mem, 5);
    assert!(!s3.rebuilt && s3.losses.contains(&Loss::Undeleted));
    assert!(fb.nodes.lock().unwrap().iter().any(|n| n["type"] == "mind_map"));
    assert!(s3.board.elements.iter().any(|e| e.id == key("t")), "back");
    settled(&fb, &s3.board, &s3.state, &mem, 6);
}

#[test]
fn images_come_down_into_the_assets() {
    let (fb, mem) = (FakeBoard::new(), Mem::default());
    let png = b"\x89PNG\r\n\x1a\nrest".to_vec();
    let tok = fb.upload("wb", "x.png", &png).unwrap();
    fb.create("wb", &[json!({ "id": "i", "type": "image", "x": 10, "y": 10, "width": 80, "height": 60, "image": { "token": tok } }),
        json!({ "id": "v", "type": "image", "x": 100, "y": 10, "width": 80, "height": 60, "image": { "token": "<svg viewBox=\"0 0 1 1\" xmlns=\"http://www.w3.org/2000/svg\"/>" } })], false, "img").unwrap();
    let s = round(&fb, &Board::default(), &State::new("wb"), &mem, 1);
    let imgs: Vec<&Element> = s.board.elements.iter().filter(|e| e.is_image()).collect();
    assert_eq!(imgs.len(), 2);
    let fd = &s.board.files[imgs.iter().find(|e| e.x == 10.).unwrap().image().unwrap().file_id.as_ref().unwrap()];
    assert_eq!((fd.mime_type.as_str(), mem.read(fd.path.as_ref().unwrap()).unwrap()), ("image/png", png));
    assert_eq!(s.state.files.get(&fd.id), Some(&tok), "the token is remembered: it won't go up again");
    let svg = &s.board.files[imgs.iter().find(|e| e.x == 100.).unwrap().image().unwrap().file_id.as_ref().unwrap()];
    assert_eq!(svg.mime_type, "image/svg+xml");
    settled(&fb, &s.board, &s.state, &mem, 2);
}

/// Random edits on both sides between rounds: every round leaves both sides settled.
#[test]
fn random_rounds_settle() {
    let seeds: u64 = std::env::var("FDL_FUZZ_SEEDS").ok().and_then(|s| s.parse().ok()).unwrap_or(30);
    for seed in 0..seeds {
        let mut rng = seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1;
        let mut next = move |n: usize| { rng ^= rng << 13; rng ^= rng >> 7; rng ^= rng << 17; (rng % n as u64) as usize };
        let fb = FakeBoard::deleting(seed % 2 == 0);
        let mem = Mem::default();
        if seed % 3 == 0 { feishu_drawing(&fb) }
        let mut s = round(&fb, &fixture(), &State::new("wb"), &mem, 0);
        for r in 1..8 {
            let mut b = s.board.clone();
            for _ in 0..next(4) {
                let live: Vec<usize> = (0..b.elements.len()).filter(|&i| b.elements[i].container_id().is_none()).collect();
                if live.is_empty() { break }
                let i = live[next(live.len())];
                match next(5) {
                    0 => { b.elements[i].x += 10.; b.elements[i].version += 1 }
                    1 => { b.elements[i].stroke_color = ["#e03131", "#1971c2", "#2f9e44"][next(3)].into(); b.elements[i].version += 1 }
                    2 => { let id = b.elements[i].id.clone(); b.elements.retain(|e| e.id != id && e.container_id() != Some(id.as_str())) }
                    3 => { let mut e = crate::board::new_element::new_element(ElementType::Rectangle, crate::board::new_element::ElementOpts { x: next(500) as f64, y: next(500) as f64, width: 50., height: 40., ..Default::default() }); e.id = format!("new{seed}x{r}x{}", next(1000)); b.elements.push(e) }
                    _ => if let Some(t) = b.elements.iter_mut().find(|e| e.container_id().is_some()) && let Some(d) = t.text_mut() { d.original_text.push('!'); d.text = d.original_text.clone() },
                }
            }
            for _ in 0..next(3) {
                let ids: Vec<String> = fb.nodes.lock().unwrap().iter().filter(|n| n["type"] != "group" && n["type"] != "mind_map").map(|n| n["id"].as_str().unwrap().to_string()).collect();
                if ids.is_empty() { break }
                let id = ids[next(ids.len())].clone();
                match next(4) {
                    0 => edit(&fb, &id, json!({ "x": next(400) })),
                    1 => edit(&fb, &id, json!({ "style": { "border_color": "#9c36b5", "border_color_type": 1 } })),
                    2 => fb.nodes.lock().unwrap().retain(|n| n["id"] != json!(id)),
                    _ => { fb.create("wb", &[json!({ "id": "x", "type": "composite_shape", "x": next(300), "y": 600, "width": 40, "height": 40, "composite_shape": { "type": "rect" }, "text": { "text": format!("飞书{r}") } })], false, &format!("s{seed}r{r}")).unwrap(); }
                }
            }
            s = round(&fb, &b, &s.state, &mem, r * 2);
            let w = fb.writes();
            let again = round(&fb, &s.board, &s.state, &mem, r * 2 + 1);
            assert_eq!((again.pushed, again.changed, fb.writes()), (0, false, w), "seed {seed} round {r}");
            // every element Halo notes holds that Feishu can hold is on Feishu
            let keys: Vec<&String> = s.state.units.keys().collect();
            for e in &s.board.elements {
                if e.container_id().is_some() || e.is_image() { continue }
                assert!(s.state.units.contains_key(&e.id), "seed {seed} round {r}: {} ({:?}) not on Feishu: {keys:?}", e.id, e.ty());
            }
            for k in s.state.units.keys() { assert!(k.starts_with(GROUP) || k.starts_with(RAW) || s.board.elements.iter().any(|e| &e.id == k), "seed {seed} round {r}: {k} only on Feishu") }
        }
    }
}

/// The real whiteboard: a document with a blank board in the test folder, the fixture pushed,
/// a node changed on Feishu, synced back, the document deleted.
/// `FEISHU_TEST_TOKEN="$(~/.local/bin/feishu-test-token)" cargo test -p fdl_core --lib online_board -- --ignored --nocapture`
#[test]
#[ignore]
fn online_board() {
    use super::api::{Api, Call, Class, Fixed};
    use std::sync::Arc;
    let token = std::env::var("FEISHU_TEST_TOKEN").expect("FEISHU_TEST_TOKEN");
    let api = Arc::new(Api::simple(super::Brand::Feishu, Arc::new(crate::remote::UreqHttp::new(None)), Arc::new(Fixed(token.trim().into()))));
    let folder = std::env::var("FEISHU_TEST_FOLDER").unwrap_or_else(|_| "NNnkfr4pJlDqmtdOUABcVazfnch".into());
    let made = api.call(&Call::post("/docs_ai/v1/documents", Class::Write).json(json!({ "format": "xml", "parent_token": folder,
        "content": "<title>Halo notes 画板同步测试（可删）</title><p>画板</p><whiteboard type=\"blank\"></whiteboard>" }))).unwrap();
    let doc = made["document"]["document_id"].as_str().unwrap().to_string();
    let wb = made["document"]["new_blocks"][0]["block_token"].as_str().unwrap().to_string();
    let run = || -> std::result::Result<(), String> {
        let fb = Boards { api: api.clone() };
        let mem = Mem::default();
        let me = api.call(&Call::get("/authen/v1/user_info", Class::Read)).map_err(|e| e.to_string())?;
        let user = me["open_id"].as_str().unwrap_or_default().to_string();
        let run_id = uuid::Uuid::new_v4().simple().to_string();
        let go = |b: &Board, s: &State, round: &str| {
            let t = format!("{run_id}{round}");
            sync(&fb, b, s, &Options { user: &user, assets: Some(&mem), now: 1_800_000_000_000, token: &t }).map_err(|e| format!("round {round}: {e}"))
        };
        if let Ok(p) = std::env::var("FEISHU_BOARD_DUMP") { std::fs::write(format!("{p}-down.json"), serde_json::to_string_pretty(&down(&fixture(), &BTreeMap::new(), &user).nodes).unwrap()).ok(); }
        let s = go(&fixture(), &State::new(&wb), "a")?;
        println!("pushed {} nodes, losses {:?}", s.pushed, s.losses);
        let nodes = fb.nodes(&wb).map_err(|e| e.to_string())?;
        if nodes.len() != s.state.units.len() { return Err(format!("{} nodes for {} units", nodes.len(), s.state.units.len())) }
        let again = go(&s.board, &s.state, "b")?;
        if again.pushed != 0 || again.changed { return Err(format!("not settled: pushed {} changed {}", again.pushed, again.changed)) }
        // Feishu side: the rectangle recoloured, its text changed
        let id = again.state.units["rect1"].node.clone();
        fb.update(&wb, &id, &json!({ "node": { "type": "composite_shape", "style": { "fill_color": "#ffc9c9", "fill_color_type": 1 }, "text": { "text": "飞书改的" } } })).map_err(|e| e.to_string())?;
        let s2 = go(&again.board, &again.state, "c")?;
        let r = s2.board.elements.iter().find(|e| e.id == "rect1").ok_or("rect1")?;
        let t = s2.board.elements.iter().find(|e| e.id == "text1").ok_or("text1")?;
        if r.background_color != "#ffc9c9" || t.text().map(|d| d.original_text.as_str()) != Some("飞书改的") { return Err(format!("not lifted: {} {:?}", r.background_color, t.text())) }
        // Halo notes side: moved, and a deletion (a rebuild without the delete permission)
        let mut b = s2.board.clone();
        if let Some(e) = b.elements.iter_mut().find(|e| e.id == "rect2") { e.x += 40.; e.version += 1 }
        b.elements.retain(|e| e.id != "draw1");
        let s3 = go(&b, &s2.state, "d")?;
        println!("deleted: rebuilt {} pushed {}", s3.rebuilt, s3.pushed);
        let s4 = go(&s3.board, &s3.state, "e")?;
        if s4.pushed != 0 || s4.changed { return Err(format!("not settled after the delete: pushed {} changed {}", s4.pushed, s4.changed)) }
        let n = fb.nodes(&wb).map_err(|e| e.to_string())?;
        if n.len() != s4.state.units.len() { return Err(format!("{} nodes for {} units", n.len(), s4.state.units.len())) }
        if let Ok(p) = std::env::var("FEISHU_BOARD_DUMP") {
            std::fs::write(format!("{p}.json"), serde_json::to_string_pretty(&n).unwrap()).ok();
            std::thread::sleep(std::time::Duration::from_secs(45)); // the image export lags the writes
            if let Ok(img) = api.bytes(&Call::get(format!("/board/v1/whiteboards/{wb}/download_as_image"), Class::Read)) { std::fs::write(format!("{p}.jpg"), img).ok(); }
        }
        Ok(())
    };
    let res = run();
    let del = api.call(&Call::new("DELETE", format!("/drive/v1/files/{doc}"), Class::Write).q("type", "docx").repeatable());
    println!("deleted the test document: {}", del.is_ok());
    res.unwrap();
}
