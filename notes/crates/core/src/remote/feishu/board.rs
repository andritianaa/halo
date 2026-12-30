//! 画板 both ways (docs/design/feishu-sync.md §5.3, §9 L6): a Halo notes board (Excalidraw
//! elements, [`Board`]) ⇄ a Feishu whiteboard (its nodes, board v1).
//!
//! A board goes across as *units*, one Feishu node each, keyed by the Excalidraw id they
//! come from: a shape or sticky note with its bound text (the node's `text`), an arrow or
//! line with its label (a connector's caption), a free-standing text, a free-draw stroke or
//! closed line (`paint`), an image, a frame (`section`), and each Excalidraw group (a `group`
//! node, key `group:<id>`). [`down`] makes the nodes, cross-references (parents, arrow ends)
//! written as unit keys; Feishu takes keys as temporary ids within one create and gives back
//! its own, which [`State`] remembers.
//!
//! Sync ([`sync`]) is a three-way merge by unit against [`State`]: per unit the node as we last
//! sent it (`ours`, [`norm`]ed) and as Feishu last showed it (`theirs`). Feishu changed a unit
//! when its node no longer [`norm`]s to `theirs`; Halo notes changed it when [`down`] of the board
//! no longer gives `ours`. Only a unit Feishu changed is lifted into the board, onto the local
//! elements it came from, so what Feishu can't hold (roughness, fill pattern, fonts, pressure,
//! links, custom data) stays as it was; one both sides changed keeps Halo notes's version.
//!
//! What the API allows (§5.3, measured 2026-12-06): nodes are read whole, created in batches
//! (optionally replacing the whole board, `overwrite`) and merged into one at a time (`PUT`);
//! deleting needs `board:whiteboard:node:delete`. Without it, a deletion or a change of
//! structure (another parent, an arrow end attached or let go, another kind) rebuilds the
//! board in one overwrite, every node getting a new id; a board holding nodes Halo notes can't
//! read (mind maps, tables, UML) is never rebuilt, so their deletion comes back instead.

use super::{Error, Result};
use super::engine::LocalAssets;
use crate::board::math::Point;
use crate::board::text::compute_bound_text_position;
use crate::board::text_measure::{Font, get_line_height, measure_text};
use crate::board::types::*;
use crate::whiteboard::{ApproxMeasure, Board};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// The key prefix of a group's unit.
pub const GROUP: &str = "group:";
/// The key prefix of a node Halo notes can't read; kept so a rebuild knows not to happen.
pub const RAW: &str = "raw:";

/// What doesn't go across, for the loss list (each said once per board).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize)]
pub enum Loss {
    /// Hand-drawn look (roughness), hachure and cross-hatch fills: Feishu draws clean and solid.
    Sketch,
    /// Fonts: Feishu has one.
    Font,
    /// Stroke widths: Feishu has four (fine, narrow, medium, bold).
    StrokeWidth,
    /// Pressure along a free-draw stroke.
    Pressure,
    /// Sticky note colours outside Feishu's nine.
    StickyColor,
    /// Arrowheads Feishu lacks (a bar): the nearest one.
    Arrowhead,
    /// Elbow arrows: Feishu routes its right-angled lines itself.
    Elbow,
    /// The fill of a closed line: Feishu's strokes have none.
    PolygonFill,
    /// Links on elements, embedded web pages (a plain box).
    Link,
    /// Images whose file isn't here.
    Image,
    /// Nodes Feishu has and Halo notes doesn't draw (mind maps, tables, UML, flowchart extras): kept
    /// on Feishu, not shown here.
    FeishuOnly,
    /// Feishu's theme colours (what its own tools pick): the nearest default here.
    ThemeColor,
    /// A deletion Feishu couldn't take (no delete permission and nodes Halo notes can't rebuild): the element came back.
    Undeleted,
}

/// The nodes of a board (`id` = unit key, references as unit keys) and what didn't fit.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Down { pub nodes: Vec<Value>, pub losses: BTreeSet<Loss> }

/// One unit as the last sync left it.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Unit {
    /// Feishu's node id.
    pub node: String,
    /// [`norm`] of the node Halo notes's board gave then (Null for a node Halo notes can't read).
    #[serde(default)]
    pub ours: Value,
    /// [`norm`] of the node as Feishu showed it after that sync.
    #[serde(default)]
    pub theirs: Value,
}

/// A board's base snapshot: kept by the sync between rounds, next to the document's.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct State {
    /// The whiteboard's token.
    pub token: String,
    #[serde(default)]
    pub units: BTreeMap<String, Unit>,
    /// Excalidraw file id → the media token of its upload to this whiteboard.
    #[serde(default)]
    pub files: BTreeMap<String, String>,
}

impl State {
    pub fn new(token: &str) -> State { State { token: token.into(), ..Default::default() } }
}

/// A Feishu whiteboard's nodes.
pub trait FeishuBoard {
    /// All nodes, in no particular order (`z_index` orders them).
    fn nodes(&self, board: &str) -> Result<Vec<Value>>;
    /// `nodes` made (their `id`s are temporary, and may be referred to within the batch);
    /// Feishu's ids, in order. `overwrite`: everything else on the board goes. `token`: the
    /// same batch sent again is not made twice.
    fn create(&self, board: &str, nodes: &[Value], overwrite: bool, token: &str) -> Result<Vec<String>>;
    /// The fields given in `node` set on node `id` (the rest kept).
    fn update(&self, board: &str, id: &str, node: &Value) -> Result<()>;
    /// Needs the delete permission ([`Error::Auth`] without it).
    fn delete(&self, board: &str, ids: &[String]) -> Result<()>;
    /// An image uploaded to this whiteboard; its media token.
    fn upload(&self, board: &str, name: &str, bytes: &[u8]) -> Result<String>;
    fn download(&self, token: &str) -> Result<Vec<u8>>;
}

/// What a board's sync needs besides Feishu.
#[derive(Clone, Copy)]
pub struct Options<'a> {
    /// The signed-in person's open_id: Feishu wants an author on every sticky note.
    pub user: &'a str,
    /// The library's asset folder: images go up from it and come down into it. None: images stay out.
    pub assets: Option<&'a dyn LocalAssets>,
    /// Epoch ms, for new files and elements.
    pub now: i64,
    /// Names the batch writes of this round (with the unit keys): a retry is not applied twice.
    pub token: &'a str,
}

/// What a round did.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Synced {
    pub board: Board,
    pub state: State,
    /// The board changed here (write it back).
    pub changed: bool,
    /// Nodes created, updated or deleted on Feishu (a rebuild counts every node).
    pub pushed: usize,
    /// The whole board was rebuilt (all node ids changed).
    pub rebuilt: bool,
    /// Units both sides changed (Halo notes's kept).
    pub conflicts: usize,
    pub losses: BTreeSet<Loss>,
}

// ———————————————————————————————————————— values

fn f(v: &Value) -> f64 { v.as_f64().unwrap_or(0.) }
fn st<'a>(v: &'a Value, k: &str) -> &'a str { v[k].as_str().unwrap_or("") }
/// Rounded for comparing: Feishu keeps floats as f32.
fn r(v: f64, step: f64) -> Value { json!(((v / step).round() * step * 100.).round() / 100.) }
fn n2(v: f64) -> Value { json!((v * 100.).round() / 100.) }
fn deg(rad: f64) -> f64 { (rad.to_degrees() % 360. + 360.) % 360. }
fn rad(deg: f64) -> f64 { (deg % 360. + 360.) % 360. / 180. * std::f64::consts::PI }

/// `#rgb` / `#rrggbb` (`#rrggbbaa`: the alpha dropped) in lowercase; None for `transparent` and the unreadable.
pub fn hex(c: &str) -> Option<String> {
    let h = c.trim().strip_prefix('#')?;
    if !h.chars().all(|c| c.is_ascii_hexdigit()) { return None }
    match h.len() {
        3 => Some(format!("#{}", h.chars().flat_map(|c| [c, c]).collect::<String>().to_lowercase())),
        6 | 8 => Some(format!("#{}", h[..6].to_lowercase())),
        _ => None,
    }
}

fn rgb(h: &str) -> [i32; 3] { [1, 3, 5].map(|i| i32::from_str_radix(&h[i..i + 2], 16).unwrap_or(0)) }

/// Feishu's sticky note colours (the only ones it takes, as theme colours).
pub const STICKY: [&str; 9] = ["#fef1ce", "#f5d1a7", "#dff5e5", "#cdf7cc", "#c9e8ef", "#d6dcf3", "#d3ccee", "#f1c5e7", "#f6c8c8"];

/// A note's colour: the palette's entry its theme code names, else the colour Feishu reports.
fn sticky_fill(style: &Value) -> String {
    match style["theme_fill_color_code"].as_i64() {
        Some(i @ 0..=8) => STICKY[i as usize].to_string(),
        _ => hex(st(style, "fill_color")).unwrap_or_else(|| STICKY[0].into()),
    }
}

fn nearest_sticky(c: &str) -> &'static str {
    let Some(h) = hex(c) else { return STICKY[0] };
    let a = rgb(&h);
    STICKY.iter().min_by_key(|s| { let b = rgb(s); (0..3).map(|i| (a[i] - b[i]).pow(2)).sum::<i32>() }).copied().unwrap_or(STICKY[0])
}

const WIDTHS: [(&str, f64); 4] = [("extra_narrow", 1.), ("narrow", 2.), ("medium", 4.), ("bold", 6.)];
fn width_name(w: f64) -> &'static str { if w < 1.5 { "extra_narrow" } else if w < 3. { "narrow" } else if w < 5. { "medium" } else { "bold" } }
fn width_of(name: &str) -> Option<f64> { WIDTHS.iter().find(|(n, _)| *n == name).map(|(_, w)| *w) }

fn dash_name(s: StrokeStyle) -> &'static str { match s { StrokeStyle::Solid => "solid", StrokeStyle::Dashed => "dash", StrokeStyle::Dotted => "dot" } }
fn dash_of(s: &str) -> StrokeStyle { match s { "dash" => StrokeStyle::Dashed, "dot" => StrokeStyle::Dotted, _ => StrokeStyle::Solid } }

/// Excalidraw arrowhead ⇄ Feishu `arrow_style` (a bar goes as Feishu's ×, and comes back a bar).
const HEADS: [(Arrowhead, &str); 14] = [
    (Arrowhead::Arrow, "line_arrow"), (Arrowhead::Triangle, "triangle_arrow"), (Arrowhead::TriangleOutline, "empty_triangle_arrow"),
    (Arrowhead::Circle, "circle_arrow"), (Arrowhead::CircleOutline, "empty_circle_arrow"), (Arrowhead::Diamond, "diamond_arrow"),
    (Arrowhead::DiamondOutline, "empty_diamond_arrow"), (Arrowhead::CardinalityOne, "single_arrow"), (Arrowhead::CardinalityMany, "multi_arrow"),
    (Arrowhead::CardinalityExactlyOne, "exact_single_arrow"), (Arrowhead::CardinalityZeroOrMany, "zero_or_multi_arrow"),
    (Arrowhead::CardinalityZeroOrOne, "zero_or_single_arrow"), (Arrowhead::CardinalityOneOrMany, "single_or_multi_arrow"), (Arrowhead::Bar, "x_arrow"),
];
fn head_name(h: Option<Arrowhead>) -> &'static str { h.and_then(|h| HEADS.iter().find(|(a, _)| *a == h)).map_or("none", |(_, n)| n) }
fn head_of(n: &str) -> Option<Arrowhead> { HEADS.iter().find(|(_, s)| *s == n).map(|(a, _)| *a) }

/// Where on a box an arrow end at `p` (ratios) sits.
fn snap(p: [f64; 2]) -> &'static str {
    let near = |a: f64, b: f64| (a - b).abs() < 0.02;
    if near(p[0], 0.) { "left" } else if near(p[0], 1.) { "right" } else if near(p[1], 0.) { "top" } else if near(p[1], 1.) { "bottom" } else { "auto" }
}

/// A unit key safe as an Excalidraw id made from a Feishu node id (`o1:3` → `fs-o1-3`).
pub fn key_of_node(id: &str, ty: &str) -> String {
    let k = format!("fs-{}", id.replace(|c: char| !c.is_ascii_alphanumeric(), "-"));
    match ty { "group" => format!("{GROUP}{k}"), t if !KNOWN.contains(&t) => format!("{RAW}{id}"), _ => k }
}
const KNOWN: [&str; 8] = ["composite_shape", "text_shape", "sticky_note", "connector", "paint", "image", "section", "group"];

// ———————————————————————————————————————— down: elements → nodes

/// The board as Feishu nodes. `files`: Excalidraw file id → its media token on this whiteboard
/// (an image without one stays out, with [`Loss::Image`]). `user`: sticky notes' author.
pub fn down(b: &Board, files: &BTreeMap<String, String>, user: &str) -> Down {
    let mut out = Down::default();
    let live: Vec<&Element> = b.elements.iter().filter(|e| !e.is_deleted && !matches!(e.kind, Kind::Selection)).collect();
    let by_id: BTreeMap<&str, &Element> = live.iter().map(|e| (e.id.as_str(), *e)).collect();
    let frames: BTreeSet<&str> = live.iter().filter(|e| e.is_frame_like()).map(|e| e.id.as_str()).collect();
    let bound = |e: &Element| e.bound_text_id().and_then(|t| by_id.get(t).copied()).filter(|t| t.container_id() == Some(e.id.as_str()));
    // group id → (its parent's key, members' keys)
    let mut groups: BTreeMap<String, (Option<String>, Vec<String>)> = BTreeMap::new();
    let mut order: Vec<String> = vec![];
    for e in &live {
        if let Some(c) = e.container_id() && by_id.get(c).is_some_and(|c| c.bound_text_id() == Some(e.id.as_str())) { continue }
        let frame = e.frame_id.as_deref().filter(|f| frames.contains(f)).map(str::to_string);
        let Some(mut n) = node_of(e, bound(e), &by_id, files, user, &mut out.losses) else { continue };
        let parent = match e.group_ids.first() { Some(g) => Some(format!("{GROUP}{g}")), None => frame.clone() };
        if let Some(p) = &parent { n["parent_id"] = json!(p) }
        for (i, g) in e.group_ids.iter().enumerate() {
            if !groups.contains_key(g) { order.push(g.clone()) }
            let up = e.group_ids.get(i + 1).map(|p| format!("{GROUP}{p}")).or_else(|| frame.clone());
            let slot = groups.entry(g.clone()).or_insert((up, vec![]));
            let member = if i == 0 { e.id.clone() } else { format!("{GROUP}{}", e.group_ids[i - 1]) };
            if !slot.1.contains(&member) { slot.1.push(member) }
        }
        out.nodes.push(n);
    }
    for g in order {
        let (parent, children) = &groups[&g];
        let mut n = json!({ "id": format!("{GROUP}{g}"), "type": "group", "children": children });
        if let Some(p) = parent { n["parent_id"] = json!(p) }
        out.nodes.push(n);
    }
    out
}

fn style_of(e: &Element, fill: bool) -> Value {
    let mut s = Map::new();
    let op = e.opacity.clamp(0., 100.).round();
    match hex(&e.stroke_color) {
        Some(c) => { s.insert("border_color".into(), json!(c)); s.insert("border_color_type".into(), json!(1)); s.insert("border_style".into(), json!(dash_name(e.stroke_style))); }
        None => { s.insert("border_style".into(), json!("none")); }
    }
    s.insert("border_width".into(), json!(width_name(e.stroke_width)));
    s.insert("border_opacity".into(), json!(op));
    if fill {
        match hex(&e.background_color) {
            Some(c) => { s.insert("fill_color".into(), json!(c)); s.insert("fill_opacity".into(), json!(op)); }
            None => { s.insert("fill_color".into(), json!("#ffffff")); s.insert("fill_opacity".into(), json!(0)); }
        }
        s.insert("fill_color_type".into(), json!(1));
    }
    Value::Object(s)
}

/// A text element as Feishu's text object.
fn text_of(t: &Element) -> Value {
    let d = t.text().expect("a text element");
    let mut o = json!({ "text": d.original_text, "font_size": json!(d.font_size.round().max(1.) as i64),
        "horizontal_align": d.text_align.as_str(), "vertical_align": match d.vertical_align { VerticalAlign::Middle => "mid", v => v.as_str() } });
    if let Some(c) = hex(&t.stroke_color) { o["text_color"] = json!(c); o["text_color_type"] = json!(1) }
    o
}

fn base_node(e: &Element, ty: &str) -> Value {
    json!({ "id": e.id, "type": ty, "x": n2(e.x), "y": n2(e.y), "width": n2(e.width.max(1.)), "height": n2(e.height.max(1.)), "angle": n2(deg(e.angle)) })
}

fn node_of(e: &Element, label: Option<&Element>, by_id: &BTreeMap<&str, &Element>, files: &BTreeMap<String, String>, user: &str, lost: &mut BTreeSet<Loss>) -> Option<Value> {
    let sketchy = e.roughness > 0. && !e.is_text() && !e.is_image();
    if sketchy || (matches!(e.fill_style, FillStyle::Hachure | FillStyle::CrossHatch | FillStyle::Zigzag) && hex(&e.background_color).is_some()) { lost.insert(Loss::Sketch); }
    if e.link.is_some() { lost.insert(Loss::Link); }
    if (e.is_text() || label.is_some()) && [e, label.unwrap_or(e)].iter().any(|t| t.text().is_some_and(|d| d.font_family != crate::board::consts::font_family::HELVETICA)) { lost.insert(Loss::Font); }
    if !WIDTHS.iter().any(|(_, w)| *w == e.stroke_width) && !e.is_text() && !e.is_image() { lost.insert(Loss::StrokeWidth); }
    let mut n;
    match &e.kind {
        Kind::Rectangle | Kind::Diamond | Kind::Ellipse | Kind::Embeddable | Kind::Iframe => {
            if e.is_iframe_like() { lost.insert(Loss::Link); }
            let shape = match e.kind { Kind::Diamond => "diamond", Kind::Ellipse => "ellipse", _ if e.roundness.is_some() => "round_rect", _ => "rect" };
            n = base_node(e, "composite_shape");
            n["composite_shape"] = json!({ "type": shape });
            n["style"] = style_of(e, true);
        }
        Kind::StickyNote { .. } => {
            let c = nearest_sticky(&e.background_color);
            if hex(&e.background_color).as_deref() != Some(c) { lost.insert(Loss::StickyColor); }
            n = base_node(e, "sticky_note");
            n["sticky_note"] = json!({ "user_id": user, "show_author_info": false });
            // a colour is taken as a theme code and paints the note black: the palette's index it is
            n["style"] = json!({ "theme_fill_color_code": STICKY.iter().position(|s| *s == c).unwrap_or(0) });
        }
        Kind::Text(_) => {
            n = base_node(e, "text_shape");
            n["text"] = text_of(e);
            return Some(n);
        }
        Kind::Line { polygon: true, .. } | Kind::FreeDraw(_) => {
            if e.is_freedraw() { lost.insert(Loss::Pressure); } else if hex(&e.background_color).is_some() { lost.insert(Loss::PolygonFill); }
            let pts = e.points().unwrap_or_default();
            if pts.is_empty() { return None }
            let (x0, y0) = (pts.iter().map(|p| p[0]).fold(f64::MAX, f64::min), pts.iter().map(|p| p[1]).fold(f64::MAX, f64::min));
            let (x1, y1) = (pts.iter().map(|p| p[0]).fold(f64::MIN, f64::max), pts.iter().map(|p| p[1]).fold(f64::MIN, f64::max));
            n = json!({ "id": e.id, "type": "paint", "x": n2(e.x + x0), "y": n2(e.y + y0), "width": n2((x1 - x0).max(1.)), "height": n2((y1 - y0).max(1.)), "angle": n2(deg(e.angle)),
                "paint": { "type": "marker", "width": json!(e.stroke_width.round().clamp(1., 47.) as i64), "color": hex(&e.stroke_color).unwrap_or_else(|| "#1e1e1e".into()),
                    "lines": pts.iter().map(|p| json!({ "x": n2(p[0] - x0), "y": n2(p[1] - y0) })).collect::<Vec<_>>() } });
            if e.opacity < 100. { n["paint"]["type"] = json!("highlight") }
            return Some(n);
        }
        Kind::Line { linear, .. } | Kind::Arrow { linear, .. } => {
            let pts: Vec<Point> = linear.points.iter().map(|p| [e.x + p[0], e.y + p[1]]).collect();
            if pts.len() < 2 { return None }
            if e.is_elbow_arrow() { lost.insert(Loss::Elbow); }
            if [linear.start_arrowhead, linear.end_arrowhead].contains(&Some(Arrowhead::Bar)) { lost.insert(Loss::Arrowhead); }
            let (s, t) = (pts[0], pts[pts.len() - 1]);
            let origin = [s[0].min(t[0]), s[1].min(t[1])];
            let end = |p: Point, b: &Option<FixedPointBinding>, head: Option<Arrowhead>| {
                let mut o = json!({ "arrow_style": head_name(head) });
                match b.as_ref().filter(|b| by_id.contains_key(b.element_id.as_str())) {
                    Some(b) => o["attached_object"] = json!({ "id": b.element_id, "snap_to": snap(b.fixed_point), "position": { "x": n2(b.fixed_point[0]), "y": n2(b.fixed_point[1]) } }),
                    None => o["position"] = json!({ "x": n2(p[0]), "y": n2(p[1]) }),
                }
                o
            };
            let shape = if e.is_elbow_arrow() { "right_angled_polyline" } else if e.roundness.is_some() && pts.len() > 2 { "curve" } else if pts.len() > 2 { "polyline" } else { "straight" };
            n = json!({ "id": e.id, "type": "connector", "connector": {
                "shape": shape, "start": end(s, &linear.start_binding, linear.start_arrowhead), "end": end(t, &linear.end_binding, linear.end_arrowhead),
                "turning_points": pts[1..pts.len() - 1].iter().map(|p| json!({ "x": n2(p[0] - origin[0]), "y": n2(p[1] - origin[1]) })).collect::<Vec<_>>() },
                "style": style_of(e, false) });
            if let Some(l) = label {
                n["connector"]["captions"] = json!({ "data": [text_of(l)] });
                n["connector"]["caption_position"] = n2(l.text().and_then(|d| d.label_position.flatten()).unwrap_or(0.5));
            }
            return Some(n);
        }
        Kind::Image(img) => {
            let token = img.file_id.as_ref().and_then(|f| files.get(f));
            let Some(token) = token else { lost.insert(Loss::Image); return None };
            n = base_node(e, "image");
            n["image"] = json!({ "token": token });
            return Some(n);
        }
        Kind::Frame { name } | Kind::MagicFrame { name } => {
            n = base_node(e, "section");
            n["section"] = json!({ "title": name.clone().unwrap_or_default() });
            return Some(n);
        }
        Kind::Selection => return None,
    }
    if let Some(l) = label { n["text"] = text_of(l) }
    Some(n)
}

// ———————————————————————————————————————— comparing

/// The part of a node both sides carry, in one spelling: what [`State`] compares. Feishu's ids
/// are put back as unit keys (`key`); geometry rounded to what survives Feishu's floats;
/// defaults Feishu fills in, theme colours and its own bookkeeping left out.
pub fn norm(n: &Value, key: &dyn Fn(&str) -> String) -> Value {
    let ty = st(n, "type");
    let mut o = json!({ "type": ty });
    if let Some(p) = n["parent_id"].as_str().filter(|p| !p.is_empty()) { o["parent"] = json!(key(p)) }
    let geo = |o: &mut Value| { for k in ["x", "y", "width", "height"] { o[k] = r(f(&n[k]), 0.5) } o["angle"] = r(f(&n["angle"]) % 360., 0.5) };
    match ty {
        "composite_shape" => { geo(&mut o); o["shape"] = n["composite_shape"]["type"].clone(); o["style"] = norm_style(&n["style"], true); o["text"] = norm_text(&n["text"]) }
        "sticky_note" => { geo(&mut o); o["fill"] = json!(sticky_fill(&n["style"])); o["text"] = norm_text(&n["text"]) }
        "text_shape" => { geo(&mut o); o["text"] = norm_text(&n["text"]) }
        "image" => { geo(&mut o); o["token"] = n["image"]["token"].clone() }
        "section" => { geo(&mut o); o["title"] = json!(st(&n["section"], "title")) }
        "group" => {}
        "paint" => {
            geo(&mut o);
            let p = &n["paint"];
            o["paint"] = json!({ "type": st(p, "type"), "width": r(f(&p["width"]), 0.5), "color": hex(st(p, "color")).unwrap_or_default(),
                "lines": p["lines"].as_array().map(|l| l.iter().map(|q| json!([r(f(&q["x"]), 0.5), r(f(&q["y"]), 0.5)])).collect::<Vec<_>>()).unwrap_or_default() });
        }
        "connector" => {
            let c = &n["connector"];
            let end = |e: &Value| {
                let mut o = json!({ "head": e["arrow_style"].as_str().unwrap_or("none") });
                match e["attached_object"]["id"].as_str() {
                    Some(id) => { o["to"] = json!(key(id)); let p = &e["attached_object"]["position"]; if p.is_object() { o["at"] = json!([r(f(&p["x"]), 0.01), r(f(&p["y"]), 0.01)]) } }
                    None => o["at"] = json!([r(f(&e["position"]["x"]), 0.5), r(f(&e["position"]["y"]), 0.5)]),
                }
                o
            };
            o["shape"] = json!(c["shape"].as_str().unwrap_or("straight"));
            o["start"] = end(&c["start"]);
            o["end"] = end(&c["end"]);
            o["points"] = json!(c["turning_points"].as_array().map(|l| l.iter().map(|q| json!([r(f(&q["x"]), 0.5), r(f(&q["y"]), 0.5)])).collect::<Vec<_>>()).unwrap_or_default());
            o["style"] = norm_style(&n["style"], false);
            let label = c["captions"]["data"].as_array().and_then(|d| d.first()).map(norm_text).unwrap_or(Value::Null);
            if !label.is_null() { o["label"] = label; o["label_at"] = r(c["caption_position"].as_f64().unwrap_or(0.5), 0.01) }
        }
        _ => { let mut raw = n.clone(); if let Some(m) = raw.as_object_mut() { for k in ["id", "z_index", "children", "parent_id"] { m.remove(k); } } o["raw"] = raw }
    }
    o
}

fn custom(s: &Value, k: &str) -> Option<String> { if s[format!("{k}_type")].as_i64() == Some(1) { hex(st(s, k)) } else { None } }

fn norm_style(s: &Value, fill: bool) -> Value {
    let op = |k: &str| s[k].as_f64().unwrap_or(100.).round();
    let mut o = json!({ "border": if st(s, "border_style") == "none" { Value::Null } else { json!(custom(s, "border_color")) },
        "dash": s["border_style"].as_str().unwrap_or("solid"), "width": s["border_width"].as_str().unwrap_or("narrow"), "border_opacity": op("border_opacity") });
    if fill { o["fill"] = if op("fill_opacity") == 0. { Value::Null } else { json!(custom(s, "fill_color")) }; o["fill_opacity"] = json!(op("fill_opacity")) }
    o
}

fn norm_text(t: &Value) -> Value {
    let s = t["text"].as_str().unwrap_or("");
    if s.is_empty() { return Value::Null }
    json!({ "text": s, "size": r(t["font_size"].as_f64().unwrap_or(14.), 0.5), "color": custom(t, "text_color"),
        "align": t["horizontal_align"].as_str().unwrap_or("center"), "valign": t["vertical_align"].as_str().unwrap_or("mid"),
        "bold": t["font_weight"].as_str() == Some("bold"), "italic": t["italic"].as_bool().unwrap_or(false),
        "underline": t["underline"].as_bool().unwrap_or(false), "strike": t["line_through"].as_bool().unwrap_or(false) })
}

/// What can't be changed in place (`PUT` merges; it never takes a field away): another type,
/// another parent, an arrow end attached or let go, a label or text removed.
fn structural(a: &Value, b: &Value) -> bool {
    if a["type"] != b["type"] || a["parent"] != b["parent"] { return true }
    let gone = |k: &str| !a[k].is_null() && b[k].is_null();
    gone("text") || gone("label") || ["start", "end"].iter().any(|e| a[e]["to"] != b[e]["to"])
}

// ———————————————————————————————————————— up: nodes → elements

/// Feishu's nodes of one round, by id, with how ids become keys.
struct Theirs<'a> { by_id: BTreeMap<&'a str, &'a Value>, keys: BTreeMap<String, String> }

impl Theirs<'_> {
    fn key(&self, id: &str) -> String {
        self.keys.get(id).cloned().unwrap_or_else(|| key_of_node(id, self.by_id.get(id).map_or("", |n| st(n, "type"))))
    }
    /// The group ids (deepest first) and the frame a node sits in, from its parents.
    fn parents(&self, n: &Value) -> (Vec<String>, Option<String>) {
        let (mut groups, mut cur, mut seen) = (vec![], n["parent_id"].as_str().map(str::to_string), 0);
        while let Some(p) = cur.filter(|p| !p.is_empty()) {
            seen += 1;
            if seen > 64 { break }
            let k = self.key(&p);
            match self.by_id.get(p.as_str()) {
                Some(pn) if st(pn, "type") == "group" => { groups.push(k.trim_start_matches(GROUP).to_string()); cur = pn["parent_id"].as_str().map(str::to_string) }
                Some(pn) if st(pn, "type") == "section" => return (groups, Some(k)),
                _ => break,
            }
        }
        (groups, None)
    }
}

fn bump(e: &mut Element, now: i64) { e.version += 1; e.version_nonce = crate::board::random::random_integer(); e.updated = now }

fn fresh(kind: Kind, id: String, now: i64) -> Element {
    let mut e = crate::board::new_element::new_element(ElementType::Rectangle, crate::board::new_element::ElementOpts { id: Some(id), ..Default::default() });
    e.kind = kind;
    e.roughness = 0.;
    e.created = Some(now);
    e.updated = now;
    e
}

fn text_data(t: &Value, prev: Option<&TextData>, container: Option<String>) -> TextData {
    let s = t["text"].as_str().unwrap_or("").replace("\r\n", "\n");
    let base = prev.cloned().unwrap_or(TextData {
        font_size: 20., font_family: crate::board::consts::font_family::HELVETICA, base_font_size: None, text: String::new(),
        text_align: TextAlign::Center, vertical_align: VerticalAlign::Middle, container_id: None, original_text: String::new(),
        auto_resize: true, line_height: get_line_height(crate::board::consts::font_family::HELVETICA), label_position: None,
    });
    TextData {
        font_size: t["font_size"].as_f64().unwrap_or(base.font_size),
        text_align: TextAlign::parse(st(t, "horizontal_align")).unwrap_or(base.text_align),
        vertical_align: match st(t, "vertical_align") { "mid" => VerticalAlign::Middle, v => VerticalAlign::parse(v).unwrap_or(base.vertical_align) },
        text: s.clone(), original_text: s, container_id: container.or(base.container_id.clone()), ..base
    }
}

/// Lays a bound text out in its container (wrapped and measured without a font system).
#[allow(clippy::ptr_arg)] // the layout wants a `dyn ElementsMap`, which `Vec` is
fn place_label(text: &mut Element, container: &Element, all: &Vec<Element>) {
    let Some(d) = text.text() else { return };
    let font = Font::new(d.font_size, d.font_family);
    let max = if container.is_arrow() { f64::MAX } else { crate::board::text::get_bound_text_max_width(container, Some(text)) };
    let wrapped = if max.is_finite() && max > 0. { crate::board::text_wrapping::wrap_text(&ApproxMeasure, &d.original_text, font, max) } else { d.original_text.clone() };
    let m = measure_text(&ApproxMeasure, &wrapped, font, d.line_height);
    (text.width, text.height) = (m.width, m.height);
    if let Some(d) = text.text_mut() { d.text = wrapped }
    text.angle = if container.is_arrow() { 0. } else { container.angle };
    [text.x, text.y] = compute_bound_text_position(container, text, all);
}

/// The style a shape's node sets, onto `e`; a width or colour only where Feishu's differs from
/// what `e` already gives (so 3px stays 3px while Feishu still says "narrow").
fn lift_style(e: &mut Element, s: &Value, fill: bool, lost: &mut BTreeSet<Loss>) {
    match st(s, "border_style") {
        "none" => e.stroke_color = "transparent".into(),
        d => {
            e.stroke_style = dash_of(d);
            match custom(s, "border_color") { Some(c) => if hex(&e.stroke_color).as_deref() != Some(&c) { e.stroke_color = c }, None => if s["border_color_type"].as_i64() == Some(0) { lost.insert(Loss::ThemeColor); if hex(&e.stroke_color).is_none() { e.stroke_color = "#1e1e1e".into() } } }
        }
    }
    if let Some(w) = s["border_width"].as_str().and_then(width_of) && width_name(e.stroke_width) != st(s, "border_width") { e.stroke_width = w }
    let op = s["border_opacity"].as_f64().or(s["fill_opacity"].as_f64().filter(|o| *o > 0.));
    if let Some(o) = op { e.opacity = o.clamp(0., 100.) }
    if fill {
        if s["fill_opacity"].as_f64() == Some(0.) || (s["fill_color_type"].as_i64() == Some(0) && s["theme_fill_color_code"].as_i64() == Some(0)) { e.background_color = "transparent".into() }
        else if let Some(c) = custom(s, "fill_color") { if hex(&e.background_color).as_deref() != Some(&c) { e.background_color = c } }
        else if s["fill_color_type"].as_i64() == Some(0) { lost.insert(Loss::ThemeColor); if hex(&e.background_color).is_none() { e.background_color = "#ffffff".into() } }
    }
}

/// Text colour from a Feishu text object (theme colours keep what was there).
fn lift_text_color(t: &mut Element, o: &Value, lost: &mut BTreeSet<Loss>) {
    match custom(o, "text_color") { Some(c) => t.stroke_color = c, None => if o["text_color_type"].as_i64() == Some(0) && hex(&t.stroke_color).is_none() { lost.insert(Loss::ThemeColor); t.stroke_color = "#1e1e1e".into() } }
}

/// Media files pulled this round: token → Excalidraw file id.
struct Pull<'a> { fb: &'a dyn FeishuBoard, assets: Option<&'a dyn LocalAssets>, now: i64, files: BTreeMap<String, FileData>, token_file: BTreeMap<String, String> }

impl Pull<'_> {
    /// The file id an image node's token stands for here, downloading it the first time.
    fn file(&mut self, token: &str) -> Option<String> {
        if let Some(f) = self.token_file.get(token) { return Some(f.clone()) }
        let bytes = if token.trim_start().starts_with("<svg") { token.as_bytes().to_vec() } else { self.fb.download(token).ok()? };
        let mime = sniff(&bytes);
        let ext = mime.rsplit('/').next().unwrap_or("png").replace("svg+xml", "svg").replace("jpeg", "jpg");
        let path = self.assets?.save(&format!("image.{ext}"), &bytes).ok()?;
        let id = format!("fs-{}", crate::remote::feishu::engine::asset_name("", &bytes));
        self.files.insert(id.clone(), FileData { id: id.clone(), mime_type: mime.into(), data_url: None, path: Some(path), created: self.now, last_retrieved: None, version: None, extra: Default::default() });
        self.token_file.insert(token.into(), id.clone());
        Some(id)
    }
}

/// The MIME type of image bytes, from their first bytes.
pub fn sniff(b: &[u8]) -> &'static str {
    if b.starts_with(b"\x89PNG") { "image/png" } else if b.starts_with(&[0xff, 0xd8]) { "image/jpeg" } else if b.starts_with(b"GIF8") { "image/gif" }
    else if b.len() > 12 && &b[..4] == b"RIFF" && &b[8..12] == b"WEBP" { "image/webp" }
    else if String::from_utf8_lossy(&b[..b.len().min(256)]).contains("<svg") { "image/svg+xml" } else { "image/png" }
}

/// One node lifted onto the elements it came from (`prev`: the unit's container or primary
/// element and its bound text, if Halo notes had them); the unit's elements now (primary first).
fn lift(n: &Value, th: &Theirs, prev: Option<(&Element, Option<&Element>)>, pull: &mut Pull, lost: &mut BTreeSet<Loss>) -> Option<(Element, Option<Element>)> {
    let key = th.key(st(n, "id"));
    let now = pull.now;
    let ty = st(n, "type");
    let (groups, frame) = th.parents(n);
    let geo = |e: &mut Element| {
        let (x, y, w, h, a) = (f(&n["x"]), f(&n["y"]), f(&n["width"]), f(&n["height"]), rad(f(&n["angle"])));
        let close = |p: f64, q: f64| (p - q).abs() < 0.5;
        if !close(e.x, x) { e.x = x }
        if !close(e.y, y) { e.y = y }
        if !close(e.width, w) { e.width = w }
        if !close(e.height, h) { e.height = h }
        if (deg(e.angle) - deg(a)).abs() > 0.5 { e.angle = a }
    };
    let mut e = match (ty, prev.map(|p| p.0)) {
        ("composite_shape", p) => {
            let shape = st(&n["composite_shape"], "type");
            let kind = match shape { "ellipse" | "data_flow_ellipse" | "circular_ring" | "state_start" | "state_end" => Kind::Ellipse, "diamond" | "flow_chart_diamond" => Kind::Diamond, _ => Kind::Rectangle };
            if !matches!(shape, "rect" | "round_rect" | "round_rect2" | "flow_chart_round_rect" | "flow_chart_round_rect2" | "ellipse" | "diamond") { lost.insert(Loss::FeishuOnly); }
            let mut e = match p { Some(p) if p.kind == kind || (kind == Kind::Rectangle && p.is_iframe_like()) => p.clone(), Some(p) => { let mut e = p.clone(); e.kind = kind.clone(); e } None => fresh(kind.clone(), key.clone(), now) };
            if e.kind == Kind::Rectangle {
                let round = shape.contains("round");
                if round && e.roundness.is_none() { e.roundness = Some(Roundness { kind: roundness::ADAPTIVE_RADIUS, value: None }) } else if !round { e.roundness = None }
            }
            lift_style(&mut e, &n["style"], true, lost);
            e
        }
        ("sticky_note", p) => {
            let mut e = match p { Some(p) if p.is_sticky_note() => p.clone(), _ => fresh(Kind::StickyNote { base_height: f(&n["height"]) }, key.clone(), now) };
            if p.is_none() { e.stroke_color = "#1e1e1e".into(); e.fill_style = FillStyle::Solid }
            let c = hex(st(&n["style"], "fill_color"));
            if let Some(c) = c.filter(|c| p.is_none() || Some(nearest_sticky(&e.background_color)) != Some(c.as_str())) { e.background_color = c }
            if p.is_none() && hex(&e.background_color).is_none() { e.background_color = crate::board::consts::DEFAULT_STICKY_NOTE_BG.into() }
            e
        }
        ("text_shape", p) => {
            let mut e = match p { Some(p) if p.is_text() => p.clone(), _ => { let mut e = fresh(Kind::Text(text_data(&n["text"], None, None)), key.clone(), now); e.background_color = "transparent".into(); e } };
            let d = text_data(&n["text"], e.text(), None);
            if e.text() != Some(&d) { e.kind = Kind::Text(d) }
            lift_text_color(&mut e, &n["text"], lost);
            e
        }
        ("image", p) => {
            let token = st(&n["image"], "token");
            let file = pull.file(token);
            if file.is_none() { lost.insert(Loss::Image); }
            let mut e = match p { Some(p) if p.is_image() => p.clone(), _ => {
                let id = file.clone()?;
                crate::board::new_element::new_image_element(crate::board::new_element::ElementOpts { id: Some(key.clone()), ..Default::default() }, Some(ImageStatus::Saved), Some(id), None, None)
            } };
            if let (Some(id), Some(img)) = (file, e.image_mut()) && img.file_id.as_deref() != Some(&id) { img.file_id = Some(id); img.crop = None }
            e
        }
        ("section", p) => {
            let title = st(&n["section"], "title");
            let name = (!title.is_empty()).then(|| title.to_string());
            let mut e = match p { Some(p) if p.is_frame_like() => p.clone(), _ => { let mut e = fresh(Kind::Frame { name: None }, key.clone(), now); e.background_color = "transparent".into(); e } };
            if e.frame_name() != name.as_deref() { match &mut e.kind { Kind::Frame { name: m } | Kind::MagicFrame { name: m } => *m = name, _ => {} } }
            e
        }
        ("paint", p) => {
            let pnt = &n["paint"];
            let lines: Vec<Point> = pnt["lines"].as_array().map(|l| l.iter().map(|q| [f(&q["x"]), f(&q["y"])]).collect()).unwrap_or_default();
            if lines.is_empty() { return None }
            let (x0, y0, x1, y1) = lines.iter().fold((f64::MAX, f64::MAX, f64::MIN, f64::MIN), |a, p| (a.0.min(p[0]), a.1.min(p[1]), a.2.max(p[0]), a.3.max(p[1])));
            let (sx, sy) = (if x1 > x0 { f(&n["width"]) / (x1 - x0) } else { 1. }, if y1 > y0 { f(&n["height"]) / (y1 - y0) } else { 1. });
            let pts: Vec<Point> = lines.iter().map(|p| [p[0] * sx, p[1] * sy]).collect();
            let mut e = match p { Some(p) if p.is_freedraw() || p.is_line_polygon() => p.clone(), _ => {
                let mut e = crate::board::new_element::new_free_draw_element(crate::board::new_element::ElementOpts { id: Some(key.clone()), ..Default::default() }, vec![], vec![], true, None);
                e.roughness = 0.; e.created = Some(now); e
            } };
            let (ox, oy) = (f(&n["x"]) - x0 * sx, f(&n["y"]) - y0 * sy);
            let same = e.points().is_some_and(|q| q.len() == pts.len() && q.iter().zip(&pts).all(|(a, b)| ((e.x + a[0]) - (ox + b[0])).abs() < 0.5 && ((e.y + a[1]) - (oy + b[1])).abs() < 0.5));
            if !same {
                (e.x, e.y) = (ox, oy);
                if let Kind::FreeDraw(d) = &mut e.kind { d.pressures.clear(); d.simulate_pressure = true }
                if let Some(q) = e.points_mut() { *q = pts }
                e.width = f(&n["width"]); e.height = f(&n["height"]);
            }
            if (deg(e.angle) - f(&n["angle"]) % 360.).abs() > 0.5 { e.angle = rad(f(&n["angle"])) }
            if let Some(c) = hex(st(pnt, "color")) && hex(&e.stroke_color).as_deref() != Some(&c) { e.stroke_color = c }
            let w = f(&pnt["width"]);
            if w > 0. && (e.stroke_width - w).abs() > 0.25 { e.stroke_width = w }
            let hl = st(pnt, "type") == "highlight";
            if hl != (e.opacity < 100.) { e.opacity = if hl { 40. } else { 100. } }
            e.group_ids = groups; e.frame_id = frame;
            return Some((e, None));
        }
        ("connector", _) => return lift_connector(n, th, &key, prev, groups, frame, now, lost),
        _ => return None,
    };
    geo(&mut e);
    e.group_ids = groups;
    e.frame_id = frame;
    // the text inside a shape or sticky note
    let t = &n["text"];
    let has = ty != "text_shape" && !t["text"].as_str().unwrap_or("").is_empty();
    let label = match (has, prev.and_then(|p| p.1)) {
        (true, old) => {
            let mut l = old.cloned().unwrap_or_else(|| { let mut l = fresh(Kind::Text(text_data(t, None, Some(e.id.clone()))), format!("{}-text", e.id), now); l.background_color = "transparent".into(); l });
            let d = text_data(t, l.text(), Some(e.id.clone()));
            if l.text().map(|o| (&o.original_text, o.font_size, o.text_align, o.vertical_align)) != Some((&d.original_text, d.font_size, d.text_align, d.vertical_align)) { l.kind = Kind::Text(d) }
            lift_text_color(&mut l, t, lost);
            l.group_ids = e.group_ids.clone(); l.frame_id = e.frame_id.clone();
            Some(l)
        }
        (false, _) => None,
    };
    let bound: Vec<BoundElement> = e.bound_elements.take().unwrap_or_default().into_iter().filter(|b| b.kind != BoundType::Text).collect();
    let mut bound = bound;
    if let Some(l) = &label { bound.push(BoundElement { id: l.id.clone(), kind: BoundType::Text }) }
    e.bound_elements = (!bound.is_empty()).then_some(bound);
    Some((e, label))
}

#[allow(clippy::too_many_arguments)]
fn lift_connector(n: &Value, th: &Theirs, key: &str, prev: Option<(&Element, Option<&Element>)>, groups: Vec<String>, frame: Option<String>, now: i64, lost: &mut BTreeSet<Loss>) -> Option<(Element, Option<Element>)> {
    let c = &n["connector"];
    let (sh, eh) = (head_of(st(&c["start"], "arrow_style")), head_of(st(&c["end"], "arrow_style")));
    if [st(&c["start"], "arrow_style"), st(&c["end"], "arrow_style")].contains(&"x_arrow") { lost.insert(Loss::Arrowhead); }
    let line = sh.is_none() && eh.is_none();
    let mut e = match prev.map(|p| p.0) {
        Some(p) if p.is_linear() && !p.is_line_polygon() => p.clone(),
        _ => {
            let o = crate::board::new_element::ElementOpts { id: Some(key.into()), roughness: 0., ..Default::default() };
            if line { crate::board::new_element::new_linear_element(o, vec![[0., 0.]], None) } else { crate::board::new_element::new_arrow_element(o, vec![[0., 0.]], None, None, false, None) }
        }
    };
    e.created = e.created.or(Some(now));
    // where each end is: an attached end at its spot on the box it's attached to
    let at = |end: &Value, old: Option<Point>| -> (Point, Option<FixedPointBinding>) {
        let a = &end["attached_object"];
        if let Some(id) = a["id"].as_str() {
            let fp = [a["position"]["x"].as_f64().unwrap_or(0.5), a["position"]["y"].as_f64().unwrap_or(0.5)];
            let b = FixedPointBinding { element_id: th.key(id), fixed_point: fp, mode: BindMode::Orbit };
            let p = th.by_id.get(id).map(|t| [f(&t["x"]) + f(&t["width"]) * fp[0], f(&t["y"]) + f(&t["height"]) * fp[1]]).or(old).unwrap_or([0., 0.]);
            return (p, Some(b));
        }
        ([f(&end["position"]["x"]), f(&end["position"]["y"])], None)
    };
    let old: Vec<Point> = e.points().map(|p| p.iter().map(|q| [e.x + q[0], e.y + q[1]]).collect()).unwrap_or_default();
    let (s, sb) = at(&c["start"], old.first().copied());
    let (t, tb) = at(&c["end"], old.last().copied());
    let origin = [f(&n["x"]), f(&n["y"])];
    let mut pts = vec![s];
    pts.extend(c["turning_points"].as_array().into_iter().flatten().map(|q| [origin[0] + f(&q["x"]), origin[1] + f(&q["y"])]));
    pts.push(t);
    let elbow = e.is_elbow_arrow();
    if elbow { lost.insert(Loss::Elbow); }
    let same = old.len() == pts.len() && old.iter().zip(&pts).all(|(a, b)| (a[0] - b[0]).abs() < 1. && (a[1] - b[1]).abs() < 1.);
    // an elbow arrow keeps its own route between attached ends: Feishu re-routes right angles itself
    if !same && !(elbow && sb.is_some() && tb.is_some()) {
        (e.x, e.y) = (s[0], s[1]);
        let rel: Vec<Point> = pts.iter().map(|p| [p[0] - s[0], p[1] - s[1]]).collect();
        let (x0, y0, x1, y1) = rel.iter().fold((f64::MAX, f64::MAX, f64::MIN, f64::MIN), |a, p| (a.0.min(p[0]), a.1.min(p[1]), a.2.max(p[0]), a.3.max(p[1])));
        (e.width, e.height) = (x1 - x0, y1 - y0);
        if let Some(q) = e.points_mut() { *q = rel }
    }
    let curve = st(c, "shape") == "curve";
    if !elbow && pts.len() > 2 && curve != e.roundness.is_some() { e.roundness = curve.then_some(Roundness { kind: roundness::PROPORTIONAL_RADIUS, value: None }) }
    if let Some(l) = e.linear_mut() {
        // a bar went as × and comes back a bar (HEADS)
        (l.start_arrowhead, l.end_arrowhead) = (sh, eh);
        let rebind = |old: &Option<FixedPointBinding>, new: Option<FixedPointBinding>| match (old, new) {
            (Some(o), Some(n)) if o.element_id == n.element_id && (o.fixed_point[0] - n.fixed_point[0]).abs() < 0.01 && (o.fixed_point[1] - n.fixed_point[1]).abs() < 0.01 => Some(o.clone()),
            (_, n) => n,
        };
        l.start_binding = rebind(&l.start_binding, sb); l.end_binding = rebind(&l.end_binding, tb);
    }
    if line && e.is_arrow() && prev.is_none() && let Kind::Arrow { linear, .. } = e.kind.clone() { e.kind = Kind::Line { linear, polygon: false } }
    if !line && e.is_line() && let Kind::Line { linear, .. } = e.kind.clone() { e.kind = Kind::Arrow { linear, elbow: None } }
    lift_style(&mut e, &n["style"], false, lost);
    e.group_ids = groups;
    e.frame_id = frame;
    let cap = c["captions"]["data"].as_array().and_then(|d| d.first()).filter(|t| !t["text"].as_str().unwrap_or("").is_empty());
    let label = cap.map(|t| {
        let mut l = prev.and_then(|p| p.1).cloned().unwrap_or_else(|| { let mut l = fresh(Kind::Text(text_data(t, None, Some(e.id.clone()))), format!("{}-text", e.id), now); l.background_color = "transparent".into(); l });
        let mut d = text_data(t, l.text(), Some(e.id.clone()));
        let at = c["caption_position"].as_f64().unwrap_or(0.5);
        let old_at = d.label_position.flatten().unwrap_or(0.5);
        if (old_at - at).abs() > 0.01 { d.label_position = Some(Some(at)) }
        if l.text() != Some(&d) { l.kind = Kind::Text(d) }
        lift_text_color(&mut l, t, lost);
        l.group_ids = e.group_ids.clone(); l.frame_id = e.frame_id.clone();
        l
    });
    let mut bound: Vec<BoundElement> = e.bound_elements.take().unwrap_or_default().into_iter().filter(|b| b.kind != BoundType::Text).collect();
    if let Some(l) = &label { bound.push(BoundElement { id: l.id.clone(), kind: BoundType::Text }) }
    e.bound_elements = (!bound.is_empty()).then_some(bound);
    Some((e, label))
}

/// Arrows' bindings and boxes' `boundElements` made to agree again, frames and bound texts
/// that point at nothing let go.
fn repair(els: &mut [Element]) {
    let ids: BTreeSet<String> = els.iter().map(|e| e.id.clone()).collect();
    let frames: BTreeSet<String> = els.iter().filter(|e| e.is_frame_like()).map(|e| e.id.clone()).collect();
    let mut arrows: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for e in els.iter_mut() {
        if e.frame_id.as_ref().is_some_and(|f| !frames.contains(f)) { e.frame_id = None }
        if let Some(l) = e.linear_mut() {
            for b in [&mut l.start_binding, &mut l.end_binding] { if b.as_ref().is_some_and(|b| !ids.contains(&b.element_id)) { *b = None } }
        }
        if let Some(l) = e.linear() { for b in [&l.start_binding, &l.end_binding].into_iter().flatten() { arrows.entry(b.element_id.clone()).or_default().insert(e.id.clone()); } }
    }
    let texts: BTreeMap<String, String> = els.iter().filter_map(|e| Some((e.container_id()?.to_string(), e.id.clone()))).collect();
    for e in els.iter_mut() {
        let mut want: Vec<BoundElement> = e.bound_elements.clone().unwrap_or_default().into_iter()
            .filter(|b| match b.kind { BoundType::Arrow => arrows.get(&e.id).is_some_and(|a| a.contains(&b.id)), BoundType::Text => texts.get(&e.id) == Some(&b.id) }).collect();
        for a in arrows.get(&e.id).into_iter().flatten() { if !want.iter().any(|b| &b.id == a) { want.push(BoundElement { id: a.clone(), kind: BoundType::Arrow }) } }
        if let Some(t) = texts.get(&e.id) && !want.iter().any(|b| &b.id == t) { want.push(BoundElement { id: t.clone(), kind: BoundType::Text }) }
        if e.bound_elements.as_deref().unwrap_or_default() != want.as_slice() { e.bound_elements = (!want.is_empty()).then_some(want) }
    }
    for e in els.iter_mut() {
        if let Some(c) = e.container_id().map(str::to_string) && !ids.contains(&c) && let Some(d) = e.text_mut() { d.container_id = None }
    }
}

// ———————————————————————————————————————— sync

/// One round for a board: Feishu's nodes read, merged with `local` by unit against `state`,
/// the result pushed, and the base snapshot taken again from what Feishu then holds.
pub fn sync(fb: &dyn FeishuBoard, local: &Board, state: &State, o: &Options) -> Result<Synced> {
    let wb = state.token.clone();
    let mut lost = BTreeSet::new();
    let mut state = state.clone();
    // images up first: down needs their tokens
    for e in &local.elements {
        let Some(id) = e.image().and_then(|i| i.file_id.clone()) else { continue };
        if e.is_deleted || state.files.contains_key(&id) { continue }
        let Some(fd) = local.files.get(&id) else { continue };
        let bytes = match (&fd.path, &fd.data_url, o.assets) {
            (Some(p), _, Some(a)) => a.read(p).ok(),
            (_, Some(u), _) => data_url_bytes(u),
            _ => None,
        };
        let Some(bytes) = bytes else { continue };
        let ext = fd.mime_type.rsplit('/').next().unwrap_or("png").replace("svg+xml", "svg");
        match fb.upload(&wb, &format!("{id}.{ext}"), &bytes) { Ok(t) => { state.files.insert(id, t); } Err(e @ (Error::Offline(_) | Error::Auth(_) | Error::RateLimited { .. })) => return Err(e), Err(_) => {} }
    }
    let nodes = absolute(fb.nodes(&wb)?);
    let mut keys: BTreeMap<String, String> = state.units.iter().map(|(k, u)| (u.node.clone(), k.clone())).collect();
    for n in &nodes { let id = st(n, "id"); if !keys.contains_key(id) { keys.insert(id.into(), key_of_node(id, st(n, "type"))); } }
    let th = Theirs { by_id: nodes.iter().map(|n| (st(n, "id"), n)).collect(), keys };
    let keyf = |id: &str| th.key(id);
    let theirs: BTreeMap<String, (&Value, Value)> = nodes.iter().map(|n| (th.key(st(n, "id")), (n, norm(n, &keyf)))).collect();
    let ident = |k: &str| k.to_string();
    let d0 = down(local, &state.files, o.user);
    lost.extend(d0.losses.iter().copied());
    let ours: BTreeMap<String, Value> = d0.nodes.iter().map(|n| (st(n, "id").to_string(), norm(n, &ident))).collect();

    // the merge, unit by unit
    let mut lifted: BTreeMap<String, &Value> = BTreeMap::new();
    let mut removed: BTreeSet<String> = BTreeSet::new();
    let mut conflicts = 0;
    let all: BTreeSet<String> = state.units.keys().chain(theirs.keys()).chain(ours.keys()).cloned().collect();
    for k in &all {
        let (t, q) = (theirs.get(k), ours.get(k));
        match state.units.get(k) {
            Some(b) => {
                let tc = t.map(|t| &t.1) != Some(&b.theirs);
                let oc = q != Some(&b.ours) && !k.starts_with(RAW);
                match (tc, oc) {
                    (true, false) => match t { Some((n, _)) => { lifted.insert(k.clone(), n); } None => { removed.insert(k.clone()); } },
                    (true, true) => match (t, q) {
                        (Some((n, _)), None) => { lifted.insert(k.clone(), n); }
                        (None, _) => {}
                        _ => conflicts += 1,
                    },
                    _ => {}
                }
            }
            None => if let (Some((n, _)), None) = (t, q) && !k.starts_with(RAW) { lifted.insert(k.clone(), n); },
        }
    }

    // deletions on a board holding nodes Halo notes can't read: a rebuild would lose them, so try
    // the deletion now, and where Feishu won't take it, the element comes back from Feishu
    let raws: Vec<&String> = theirs.keys().filter(|k| k.starts_with(RAW)).collect();
    if !raws.is_empty() { lost.insert(Loss::FeishuOnly); }
    let mut deleted: BTreeSet<String> = BTreeSet::new();
    let gone: Vec<&String> = theirs.keys().filter(|k| !k.starts_with(RAW) && !k.starts_with(GROUP) && !ours.contains_key(*k) && !lifted.contains_key(*k) && state.units.contains_key(*k)).collect();
    if !raws.is_empty() && !gone.is_empty() {
        let ids: Vec<String> = gone.iter().map(|k| st(theirs[*k].0, "id").to_string()).collect();
        match fb.delete(&wb, &ids) {
            Ok(()) => deleted.extend(gone.into_iter().cloned()),
            Err(e @ (Error::Offline(_) | Error::RateLimited { .. })) => return Err(e),
            Err(_) => { lost.insert(Loss::Undeleted); for k in gone { lifted.insert(k.clone(), theirs[k].0); } }
        }
    }

    // the board after the merge
    let mut pull = Pull { fb, assets: o.assets, now: o.now, files: BTreeMap::new(), token_file: state.files.iter().map(|(f, t)| (t.clone(), f.clone())).collect() };
    let mut els: Vec<Element> = local.elements.iter().filter(|e| !e.is_deleted).cloned().collect();
    let pos = |els: &[Element], id: &str| els.iter().position(|e| e.id == id);
    let label_of = |els: &[Element], e: &Element| e.bound_text_id().and_then(|t| els.iter().find(|x| x.id == t && x.container_id() == Some(e.id.as_str()))).cloned();
    // removed: the unit's element and its text
    for k in &removed {
        if let Some(g) = k.strip_prefix(GROUP) { for e in els.iter_mut() { e.group_ids.retain(|x| x != g) } continue }
        if let Some(i) = pos(&els, k) { let e = els.remove(i); if let Some(t) = e.bound_text_id() && let Some(j) = pos(&els, t) && els[j].container_id() == Some(&e.id) { els.remove(j); } }
    }
    let mut fresh_units: Vec<(f64, Element, Option<Element>)> = vec![];
    // containers whose label is laid out again: the box moved or resized, or the text changed
    let mut relabel: BTreeSet<String> = BTreeSet::new();
    for (k, n) in &lifted {
        if k.starts_with(GROUP) { continue }
        let old = pos(&els, k).map(|i| els[i].clone());
        let old_label = old.as_ref().and_then(|e| label_of(&els, e));
        let Some((mut e, label)) = lift(n, &th, old.as_ref().map(|e| (e, old_label.as_ref())), &mut pull, &mut lost) else { continue };
        let text_of = |l: &Option<Element>| l.as_ref().and_then(|l| l.text().map(|d| (d.original_text.clone(), d.font_size, d.text_align, d.vertical_align, d.label_position)));
        let geo_of = |e: &Element| (e.x, e.y, e.width, e.height, e.angle, e.points().map(<[Point]>::to_vec));
        if label.is_some() && (old.as_ref().is_none_or(|p| geo_of(p) != geo_of(&e)) || text_of(&label) != text_of(&old_label)) { relabel.insert(e.id.clone()); }
        match old {
            Some(prev) => {
                if e != prev { bump(&mut e, o.now) }
                let i = pos(&els, k).expect("still there");
                els[i] = e;
                match (label, old_label) {
                    (Some(mut l), Some(ol)) => { if l != ol { bump(&mut l, o.now) }; if let Some(j) = pos(&els, &ol.id) { els[j] = l } }
                    (Some(l), None) => { let at = pos(&els, k).map_or(els.len(), |i| i + 1); els.insert(at, l) }
                    (None, Some(ol)) => { if let Some(j) = pos(&els, &ol.id) { els.remove(j); } }
                    (None, None) => {}
                }
            }
            None => fresh_units.push((f(&n["z_index"]), e, label)),
        }
    }
    fresh_units.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (_, e, l) in fresh_units { els.push(e); if let Some(l) = l { els.push(l) } }
    // groups Feishu made or changed are carried by their members' parents; ungrouped ones too
    repair(&mut els);
    // labels laid out again where their box or text moved
    let snapshot = els.clone();
    for t in els.iter_mut() {
        let Some(c) = t.container_id().and_then(|c| snapshot.iter().find(|e| e.id == c)) else { continue };
        if relabel.contains(&c.id) { let before = (t.x, t.y, t.width, t.height); place_label(t, c, &snapshot); if before != (t.x, t.y, t.width, t.height) { bump(t, o.now) } }
    }
    reindex(&mut els);
    let mut files = local.files.clone();
    files.extend(pull.files);
    for (t, f) in &pull.token_file { state.files.entry(f.clone()).or_insert_with(|| t.clone()); }
    let merged = Board { elements: els, files, ..local.clone() };
    let changed = merged.elements != local.elements.iter().filter(|e| !e.is_deleted).cloned().collect::<Vec<_>>() || merged.files != local.files;

    // what Feishu should get
    let d1 = down(&merged, &state.files, o.user);
    let want: BTreeMap<String, (&Value, Value)> = d1.nodes.iter().map(|n| (st(n, "id").to_string(), (n, norm(n, &ident)))).collect();
    let sent = relative(&d1.nodes);
    let send: BTreeMap<&str, &Value> = sent.iter().map(|n| (st(n, "id"), n)).collect();
    let mut creates: Vec<String> = vec![];
    let mut updates: Vec<String> = vec![];
    let mut deletes: Vec<String> = vec![];
    let mut rebuild = false;
    for (k, (_, w)) in &want {
        match theirs.get(k) {
            None => creates.push(k.clone()),
            Some((_, t)) => {
                // Feishu's node already says this (it changed it, or both sides agree): leave it
                let base = state.units.get(k);
                let settled = base.is_some_and(|b| &b.ours == w) || lifted.contains_key(k);
                if settled { continue }
                if base.map_or_else(|| structural(t, w), |b| structural(&b.ours, w)) { rebuild = true }
                updates.push(k.clone());
            }
        }
    }
    for k in theirs.keys() { if !want.contains_key(k) && !k.starts_with(RAW) && !lifted.contains_key(k) && !deleted.contains(k) { deletes.push(k.clone()) } }
    let mut pushed = deleted.len();
    if !deletes.is_empty() && !rebuild {
        let ids: Vec<String> = deletes.iter().map(|k| st(theirs[k].0, "id").to_string()).collect();
        match fb.delete(&wb, &ids) {
            Ok(()) => pushed += ids.len(),
            Err(e @ (Error::Offline(_) | Error::RateLimited { .. })) => return Err(e),
            Err(_) => rebuild = true,
        }
    }
    let mut rebuilt = false;
    // can't rebuild without losing what Halo notes can't read: structure goes in place, as far as PUT goes
    if rebuild && !raws.is_empty() { rebuild = false }
    let fid = |k: &str, made: &BTreeMap<String, String>| -> String { made.get(k).cloned().or_else(|| theirs.get(k).map(|t| st(t.0, "id").to_string())).unwrap_or_else(|| k.to_string()) };
    let mut made: BTreeMap<String, String> = BTreeMap::new();
    if rebuild {
        let batch: Vec<Value> = sent.clone();
        let ids = fb.create(&wb, &batch, true, &format!("{}-all", o.token))?;
        for (n, id) in batch.iter().zip(ids) { made.insert(st(n, "id").to_string(), id); }
        pushed += batch.len();
        rebuilt = true;
    } else {
        if !creates.is_empty() {
            let batch: Vec<Value> = creates.iter().map(|k| refs(send[k.as_str()], &|r| fid(r, &BTreeMap::new()))).collect();
            let ids = fb.create(&wb, &batch, false, &format!("{}-{}", o.token, creates.len()))?;
            for (k, id) in creates.iter().zip(ids) { made.insert(k.clone(), id); }
            pushed += creates.len();
        }
        for k in &updates {
            let mut n = refs(send[k.as_str()], &|r| fid(r, &made));
            if let Some(m) = n.as_object_mut() { m.remove("id"); }
            if st(&n, "type") == "sticky_note" { n["sticky_note"].as_object_mut().map(|m| m.remove("user_id")); }
            fb.update(&wb, &fid(k, &made), &json!({ "node": n }))?;
            pushed += 1;
        }
    }

    // the base snapshot again: Feishu's nodes as they now are
    let after = if pushed > 0 { absolute(fb.nodes(&wb)?) } else { nodes.clone() };
    let mut by_key: BTreeMap<String, String> = BTreeMap::new();
    if !rebuilt { for (k, (n, _)) in &theirs { by_key.insert(st(n, "id").to_string(), k.clone()); } }
    for (k, id) in &made { by_key.insert(id.clone(), k.clone()); }
    // a reference to a node that is gone (an arrow end Feishu left dangling) reads the same next round
    by_key.retain(|id, _| after.iter().any(|n| st(n, "id") == id));
    let th2 = Theirs { by_id: after.iter().map(|n| (st(n, "id"), n)).collect(), keys: by_key };
    let key2 = |id: &str| th2.key(id);
    let mut units = BTreeMap::new();
    for n in &after {
        let id = st(n, "id");
        let k = th2.key(id);
        let ours = if k.starts_with(RAW) { Value::Null } else if let Some((_, w)) = want.get(&k) { w.clone() } else { Value::Null };
        if ours.is_null() && !k.starts_with(RAW) { continue }
        units.insert(k, Unit { node: id.into(), ours, theirs: norm(n, &key2) });
    }
    state.units = units;
    state.files.retain(|f, _| merged.files.contains_key(f));
    Ok(Synced { board: merged, state, changed, pushed, rebuilt, conflicts, losses: lost })
}

/// A node with its references (parent, group children, arrow ends) turned by `f` (unit key →
/// Feishu id, or left a key for a node made in the same batch).
fn refs(n: &Value, f: &dyn Fn(&str) -> String) -> Value {
    let mut n = n.clone();
    if let Some(p) = n["parent_id"].as_str().map(str::to_string) { n["parent_id"] = json!(f(&p)) }
    if let Some(c) = n["children"].as_array().cloned() { n["children"] = json!(c.iter().map(|c| f(c.as_str().unwrap_or(""))).collect::<Vec<_>>()) }
    for e in ["start", "end"] {
        if let Some(id) = n["connector"][e]["attached_object"]["id"].as_str().map(str::to_string) { n["connector"][e]["attached_object"]["id"] = json!(f(&id)) }
    }
    n
}

/// Inside a section Feishu's x/y (and a connector's free ends) count from the section's corner,
/// sections inside sections adding up; groups add nothing (measured 2026-12-06). Halo notes works in
/// board coordinates: [`absolute`] on what comes from Feishu, [`relative`] on what goes there.
fn section_of<'a>(n: &Value, by_id: &BTreeMap<&str, &'a Value>) -> Option<&'a Value> {
    let (mut cur, mut seen) = (n["parent_id"].as_str(), 0);
    while let Some(p) = cur.filter(|p| !p.is_empty()) {
        seen += 1;
        let pn = by_id.get(p).copied()?;
        if st(pn, "type") == "section" { return Some(pn) }
        if seen > 64 { return None }
        cur = pn["parent_id"].as_str();
    }
    None
}

fn shift(n: &mut Value, dx: f64, dy: f64) {
    if dx == 0. && dy == 0. || st(n, "type") == "group" { return }
    for (k, d) in [("x", dx), ("y", dy)] { if let Some(v) = n[k].as_f64() { n[k] = json!(v + d) } }
    for e in ["start", "end"] {
        let p = &mut n["connector"][e]["position"];
        if p.is_object() { for (k, d) in [("x", dx), ("y", dy)] { if let Some(v) = p[k].as_f64() { p[k] = json!(v + d) } } }
    }
}

/// Feishu's nodes in board coordinates.
pub(super) fn absolute(mut nodes: Vec<Value>) -> Vec<Value> {
    fn corner(id: &str, by_id: &BTreeMap<&str, &Value>, memo: &mut BTreeMap<String, (f64, f64)>, depth: usize) -> (f64, f64) {
        if let Some(c) = memo.get(id) { return *c }
        let Some(n) = by_id.get(id).copied() else { return (0., 0.) };
        let up = match section_of(n, by_id) { Some(s) if depth < 64 => corner(st(s, "id"), by_id, memo, depth + 1), _ => (0., 0.) };
        let c = (f(&n["x"]) + up.0, f(&n["y"]) + up.1);
        memo.insert(id.to_string(), c);
        c
    }
    let moves: Vec<(f64, f64)> = {
        let by_id: BTreeMap<&str, &Value> = nodes.iter().map(|n| (st(n, "id"), n)).collect();
        let mut memo = BTreeMap::new();
        nodes.iter().map(|n| section_of(n, &by_id).map_or((0., 0.), |s| corner(st(s, "id"), &by_id, &mut memo, 0))).collect()
    };
    for (n, (dx, dy)) in nodes.iter_mut().zip(moves) { shift(n, dx, dy) }
    nodes
}

/// Board-coordinate nodes (one batch, ids as the batch names them) as Feishu takes them.
fn relative(nodes: &[Value]) -> Vec<Value> {
    let by_id: BTreeMap<&str, &Value> = nodes.iter().map(|n| (st(n, "id"), n)).collect();
    nodes.iter().map(|n| { let mut m = n.clone(); if let Some(s) = section_of(n, &by_id) { shift(&mut m, -f(&s["x"]), -f(&s["y"])) } m }).collect()
}

/// Fractional indices for elements that have none or are out of order.
fn reindex(els: &mut [Element]) { crate::board::fractional_index::sync_invalid_indices(els) }

fn data_url_bytes(u: &str) -> Option<Vec<u8>> {
    use base64::Engine;
    let (_, b64) = u.split_once(";base64,")?;
    base64::engine::general_purpose::STANDARD.decode(b64.trim()).ok()
}

// ———————————————————————————————————————— the client

/// [`FeishuBoard`] over the open API (board v1).
#[cfg(not(target_family = "wasm"))]
pub struct Boards { pub api: std::sync::Arc<super::api::Api> }

#[cfg(not(target_family = "wasm"))]
impl FeishuBoard for Boards {
    fn nodes(&self, board: &str) -> Result<Vec<Value>> {
        use super::api::{Call, Class};
        // "not ready" (HTTP 500, 2890007) right after a write: the client's retries cover it
        let d = self.api.call(&Call::get(format!("/board/v1/whiteboards/{board}/nodes"), Class::Read))?;
        Ok(d["nodes"].as_array().cloned().unwrap_or_default())
    }
    fn create(&self, board: &str, nodes: &[Value], overwrite: bool, token: &str) -> Result<Vec<String>> {
        use super::api::{Call, Class};
        let t: String = format!("halo-{token}").chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').take(64).collect();
        let d = self.api.call(&Call::post(format!("/board/v1/whiteboards/{board}/nodes"), Class::Write).doc(board).client_token_is(&t).json(json!({ "nodes": nodes, "overwrite": overwrite })))?;
        let ids: Vec<String> = d["ids"].as_array().map(|a| a.iter().map(|v| v.as_str().unwrap_or("").to_string()).collect()).unwrap_or_default();
        if ids.len() != nodes.len() { return Err(Error::Other(format!("Feishu made {} of {} nodes", ids.len(), nodes.len()))) }
        Ok(ids)
    }
    fn update(&self, board: &str, id: &str, node: &Value) -> Result<()> {
        use super::api::{Call, Class};
        self.api.call(&Call::new("PUT", format!("/board/v1/whiteboards/{board}/nodes/{}", super::api::enc(id)), Class::Write).doc(board).repeatable().json(node.clone())).map(|_| ())
    }
    fn delete(&self, board: &str, ids: &[String]) -> Result<()> {
        use super::api::{Call, Class};
        self.api.call(&Call::new("DELETE", format!("/board/v1/whiteboards/{board}/nodes/batch_delete"), Class::Write).doc(board).repeatable().json(json!({ "ids": ids }))).map(|_| ())
    }
    fn upload(&self, board: &str, name: &str, bytes: &[u8]) -> Result<String> {
        use super::api::{Call, Class, multipart, s};
        let size = bytes.len().to_string();
        let (ct, body) = multipart(&[("file_name", name), ("parent_type", "whiteboard"), ("parent_node", board), ("size", &size)], (name, bytes));
        let d = self.api.call(&Call::post("/drive/v1/medias/upload_all", Class::Write).doc(board).raw(ct, body))?;
        Some(s(&d, "file_token")).filter(|t| !t.is_empty()).ok_or_else(|| Error::Other("Feishu kept no file".into()))
    }
    fn download(&self, token: &str) -> Result<Vec<u8>> {
        use super::api::{Call, Class};
        self.api.bytes(&Call::get(format!("/drive/v1/medias/{token}/download"), Class::Read))
    }
}

// ———————————————————————————————————————— an in-memory Feishu

/// A whiteboard in memory that keeps nodes the way Feishu does (measured 2026-12-06): its own
/// ids per type (`o1:3`, `c1:2`…), temporary ids resolved within a batch, colours without
/// `*_color_type: 1` turned into theme colours, default text fields filled in, `PUT` merged
/// field by field, sticky notes refusing custom colours and wanting an author, deleting only
/// with the permission.
#[derive(Default)]
pub struct FakeBoard {
    pub nodes: std::sync::Mutex<Vec<Value>>,
    pub media: std::sync::Mutex<BTreeMap<String, Vec<u8>>>,
    pub can_delete: bool,
    /// Writes made (creates count once per batch, updates once per node).
    pub writes: std::sync::atomic::AtomicUsize,
    seq: std::sync::atomic::AtomicUsize,
    tokens: std::sync::Mutex<BTreeMap<String, Vec<String>>>,
}

impl FakeBoard {
    pub fn new() -> FakeBoard { FakeBoard::default() }
    /// One whose app has the delete permission.
    pub fn deleting(can_delete: bool) -> FakeBoard { FakeBoard { can_delete, ..FakeBoard::default() } }
    fn next(&self) -> usize { self.seq.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1 }
    pub fn writes(&self) -> usize { self.writes.load(std::sync::atomic::Ordering::SeqCst) }
    /// A node as Feishu would keep it (defaults filled), its id given.
    pub fn settle(n: &mut Value) {
        let ty = st(n, "type").to_string();
        if let Some(m) = n.as_object_mut() { m.entry("angle").or_insert(json!(0)); }
        let fill_text = |t: &mut Value| {
            if !t.is_object() { *t = json!({ "text": "" }) }
            let m = t.as_object_mut().expect("object");
            for (k, v) in [("font_size", json!(14)), ("font_weight", json!("regular")), ("horizontal_align", json!("center")), ("vertical_align", json!("mid")),
                ("italic", json!(false)), ("underline", json!(false)), ("line_through", json!(false)), ("angle", json!(0))] { m.entry(k).or_insert(v); }
            if m.get("text_color_type").and_then(Value::as_i64) != Some(1) { m.insert("text_color".into(), json!("#1f2329")); m.insert("text_color_type".into(), json!(0)); }
        };
        if matches!(ty.as_str(), "composite_shape" | "text_shape" | "sticky_note") { fill_text(&mut n["text"]) }
        if ty == "connector" {
            if let Some(d) = n["connector"]["captions"]["data"].as_array_mut() { for t in d { fill_text(t) } }
            let c = &n["connector"];
            let pos = |e: &Value| e["position"].is_object().then(|| [f(&e["position"]["x"]), f(&e["position"]["y"])]);
            if let (Some(s), Some(t)) = (pos(&c["start"]), pos(&c["end"])) {
                n["x"] = json!(s[0].min(t[0])); n["y"] = json!(s[1].min(t[1])); n["width"] = json!((s[0] - t[0]).abs()); n["height"] = json!((s[1] - t[1]).abs());
            }
            let c = n["connector"].as_object_mut().expect("connector");
            c.entry("turning_points").or_insert(json!([]));
            for e in ["start", "end"] { if let Some(a) = c.get(e).map(|e| e["attached_object"].clone()).filter(Value::is_object) { c.insert(format!("{e}_object"), a); } }
        }
        if ty == "sticky_note" {
            // the palette entry the theme code names, reported back as a colour too; none = the first
            let code = n["style"]["theme_fill_color_code"].as_i64().filter(|c| (0..=8).contains(c)).unwrap_or(-1);
            n["style"] = json!({ "fill_color": STICKY[code.max(0) as usize], "fill_color_type": 0, "fill_opacity": 100, "theme_fill_color_code": code });
        }
        let style = &mut n["style"];
        if let Some(s) = style.as_object_mut() {
            for k in ["fill_color", "border_color"] {
                let ty_k = format!("{k}_type");
                if s.contains_key(k) && s.get(&ty_k).and_then(Value::as_i64) != Some(1) && ty != "sticky_note" { s.remove(k); s.insert(ty_k.clone(), json!(0)); s.insert(format!("theme_{k}_code"), json!(1680842308)); }
                if let Some(c) = s.get(k).and_then(Value::as_str).map(str::to_lowercase) { s.insert(k.into(), json!(c)); }
            }
            for k in ["fill_opacity", "border_opacity"] { s.entry(k).or_insert(json!(100)); }
        }
    }
}

impl FeishuBoard for FakeBoard {
    fn nodes(&self, _: &str) -> Result<Vec<Value>> {
        let mut out = self.nodes.lock().expect("lock").clone();
        // groups list their children, as Feishu's answers do
        let parents: Vec<(String, String)> = out.iter().filter_map(|n| Some((n["parent_id"].as_str()?.to_string(), st(n, "id").to_string()))).collect();
        for n in out.iter_mut() { if matches!(st(n, "type"), "group" | "section") { let id = st(n, "id").to_string(); n["children"] = json!(parents.iter().filter(|p| p.0 == id).map(|p| &p.1).collect::<Vec<_>>()) } }
        out.reverse();
        Ok(out)
    }
    fn create(&self, _: &str, nodes: &[Value], overwrite: bool, token: &str) -> Result<Vec<String>> {
        if let Some(ids) = self.tokens.lock().expect("lock").get(token) { return Ok(ids.clone()) }
        for n in nodes {
            // integers only (2.0 is refused too); a pen 1–47 wide (measured 2026-12-06)
            let texts = n["text"].as_object().into_iter().chain(n["connector"]["captions"]["data"].as_array().into_iter().flatten().filter_map(|t| t.as_object()));
            for t in texts { if t.get("font_size").is_some_and(|v| !v.is_i64()) { return Err(Error::Other("Feishu 9499: Invalid parameter type in json: font_size".into())) } }
            if n.get("paint").is_some_and(|p| !p["width"].as_i64().is_some_and(|w| (1..=47).contains(&w))) { return Err(Error::Other("Feishu 99992402: field validation failed (paint.width)".into())) }
            if st(n, "type") == "sticky_note" {
                if st(&n["sticky_note"], "user_id").is_empty() { return Err(Error::Other("Feishu 2890002: sticky note user id is empty".into())) }
                if n["style"]["fill_color_type"].as_i64() == Some(1) { return Err(Error::Other("Feishu 2890002: sticky note not support custom fill color type".into())) }
                // Feishu takes it, as a theme code that paints the note black
                if n["style"].get("fill_color").is_some() { return Err(Error::Other("a sticky note's fill_color comes out black".into())) }
            }
        }
        let prefix = |t: &str| match t { "composite_shape" => "o", "connector" => "c", "text_shape" => "a", "image" => "d", "sticky_note" => "w", "paint" => "y", "group" => "n", "section" => "t", _ => "p" };
        let ids: Vec<String> = nodes.iter().map(|n| format!("{}1:{}", prefix(st(n, "type")), self.next())).collect();
        let tmp: BTreeMap<String, String> = nodes.iter().zip(&ids).filter_map(|(n, id)| Some((n["id"].as_str()?.to_string(), id.clone()))).collect();
        let mut store = self.nodes.lock().expect("lock");
        if overwrite { store.clear() }
        let z0 = store.len();
        for (i, (n, id)) in nodes.iter().zip(&ids).enumerate() {
            let mut n = refs(n, &|r| tmp.get(r).cloned().unwrap_or_else(|| r.to_string()));
            n["id"] = json!(id);
            n["z_index"] = json!(z0 + i);
            if let Some(m) = n.as_object_mut() { m.remove("children"); }
            FakeBoard::settle(&mut n);
            store.push(n);
        }
        self.tokens.lock().expect("lock").insert(token.into(), ids.clone());
        self.writes.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        Ok(ids)
    }
    fn update(&self, _: &str, id: &str, node: &Value) -> Result<()> {
        fn merge(a: &mut Value, b: &Value) {
            match (a.as_object_mut(), b.as_object()) {
                (Some(a), Some(b)) => for (k, v) in b { if v.is_object() && a.get(k).is_some_and(Value::is_object) { merge(a.get_mut(k).expect("there"), v) } else { a.insert(k.clone(), v.clone()); } },
                _ => *a = b.clone(),
            }
        }
        let mut store = self.nodes.lock().expect("lock");
        // a body without "node" is taken and ignored, as Feishu does
        let Some(patch) = node.get("node") else { return Ok(()) };
        let Some(n) = store.iter_mut().find(|n| st(n, "id") == id) else { return Err(Error::NotFound(format!("node {id}"))) };
        // the node's type has to come along (measured 2026-12-06)
        if st(patch, "type") != st(n, "type") { return Err(Error::Other("Feishu 99992402: field validation failed (node.type)".into())) }
        if let Some(s) = patch["style"].as_object() && st(n, "type") == "sticky_note" && s.get("fill_color_type").and_then(Value::as_i64) == Some(1) { return Err(Error::Other("Feishu 2890002".into())) }
        merge(n, patch);
        n["id"] = json!(id);
        FakeBoard::settle(n);
        self.writes.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        Ok(())
    }
    fn delete(&self, _: &str, ids: &[String]) -> Result<()> {
        if !self.can_delete { return Err(Error::Auth("Feishu 99991679: board:whiteboard:node:delete".into())) }
        self.nodes.lock().expect("lock").retain(|n| !ids.iter().any(|i| i == st(n, "id")));
        self.writes.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        Ok(())
    }
    fn upload(&self, _: &str, _: &str, bytes: &[u8]) -> Result<String> {
        let t = format!("tok{}", self.next());
        self.media.lock().expect("lock").insert(t.clone(), bytes.to_vec());
        Ok(t)
    }
    fn download(&self, token: &str) -> Result<Vec<u8>> { self.media.lock().expect("lock").get(token).cloned().ok_or_else(|| Error::NotFound(token.into())) }
}
