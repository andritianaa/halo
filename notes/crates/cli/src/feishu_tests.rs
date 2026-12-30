//! `halo-note --cli feishu …` against an in-memory Feishu (`FakeFeishu`) and libraries in temporary folders.

use super::*;
use fdl_core::api::doc::model::{Document, RichText};
use fdl_core::api::feishu::fake::{FakeFeishu, paragraphs};
use fdl_core::api::feishu::{Anchor, Op};

impl Remote for FakeFeishu {
    fn spaces(&self) -> fs::Result<Vec<Space>> { Ok(vec![Space { id: "7000000001".into(), name: "测试空间".into(), description: String::new() }]) }
    fn wiki_node(&self, token: &str) -> fs::Result<(String, Node)> {
        let root = Parent::Wiki { space: "7000000001".into(), node: String::new() };
        self.all_nodes(&root).into_iter().find(|n| n.token == token).map(|n| ("7000000001".into(), n)).ok_or_else(|| Error::NotFound(token.into()))
    }
    fn brand(&self) -> Brand { Brand::Feishu }
}

const SPACE: &str = "space:7000000001";

fn space() -> Parent { Parent::Wiki { space: "7000000001".into(), node: String::new() } }

thread_local! {
    /// The top-level folders a test has made, in place of `--library` (`T::top`).
    pub static TOPS: std::cell::RefCell<Option<Vec<TopFolderEntry>>> = const { std::cell::RefCell::new(None) };
}

struct T { dir: PathBuf, lib: PathBuf, home: Home, f: FakeFeishu }

impl T {
    fn new() -> T {
        let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
        static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!("halo-feishu-cli-{}-{}-{t}", std::process::id(), N.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
        let lib = dir.join("lib");
        Store::open_at(lib.clone()).unwrap();
        TOPS.with(|t| *t.borrow_mut() = None);
        T { lib, home: Home::at(&dir.join("feishu")), f: FakeFeishu::new(), dir }
    }
    /// Another top-level folder: from now on the commands see these alone, as Halo notes's folders.
    fn top(&self, name: &str) -> PathBuf {
        let p = self.dir.join(name);
        Store::open_at(p.clone()).unwrap();
        TOPS.with(|t| t.borrow_mut().get_or_insert_with(Vec::new).push(TopFolderEntry { key: name.into(), path: p.clone(), bookmark: None, added: 0 }));
        p
    }
    fn store(&self) -> Store { Store::open_at(self.lib.clone()).unwrap() }
    fn doc(&self, title: &str, text: &str, folder: Option<&str>) -> String {
        let blocks = fdl_core::api::convert::paste::markdown_to_blocks(text, fdl_core::api::convert::paste::Off { file: true, ..Default::default() });
        self.store().create_from_in(&Document { title: RichText::plain(title), blocks, ..Default::default() }, folder).unwrap()
    }
    fn folder(&self, name: &str) -> String { self.store().create_folder(name, None).unwrap() }
    fn try_run(&self, args: &[&str]) -> R<String> {
        let mut raw: Vec<String> = args.iter().map(|s| s.to_string()).collect();
        raw.extend(["--library".to_string(), self.lib.display().to_string()]);
        let a = crate::parse(raw).unwrap();
        let mut out = String::new();
        run(&self.home, &self.f, &a, &mut out).map(|_| out)
    }
    fn ok(&self, args: &[&str]) -> String { self.try_run(args).unwrap_or_else(|e| panic!("feishu {args:?}: {}", e.text())) }
    fn json(&self, args: &[&str]) -> Value { let mut a = args.to_vec(); a.push("--json"); serde_json::from_str(&self.ok(&a)).unwrap() }
    fn text_of(&self, title: &str) -> String {
        let mut s = self.store();
        let e = s.list().into_iter().find(|e| e.title == title).unwrap_or_else(|| panic!("no {title}"));
        s.load(&e.id).unwrap().blocks.iter().map(|b| b.text.plain_text()).collect::<Vec<_>>().join("\n")
    }
    fn feishu_doc(&self, title: &str) -> String { self.f.all_nodes(&space()).into_iter().find(|n| n.title == title).unwrap_or_else(|| panic!("no node {title}")).obj }
    fn feishu_text(&self, obj: &str) -> String { self.f.document(obj).unwrap().blocks.iter().map(|b| b.text.plain_text()).collect::<Vec<_>>().join("\n") }
}

#[test]
fn addresses_are_read() {
    assert_eq!(local::target("https://abc.feishu.cn/wiki/space/7615?from=x"), Some((Target::Space("7615".into()), Some(Brand::Feishu))));
    assert_eq!(local::target("https://abc.larksuite.com/wiki/WikTok1"), Some((Target::Node("WikTok1".into()), Some(Brand::Lark))));
    assert_eq!(local::target("https://abc.feishu.cn/drive/folder/NNnk#x"), Some((Target::Folder("NNnk".into()), Some(Brand::Feishu))));
    assert_eq!(local::target("https://abc.feishu.cn/docx/Doc1"), Some((Target::Doc("Doc1".into()), Some(Brand::Feishu))));
    assert_eq!(local::target("7715878539450387700"), Some((Target::Space("7715878539450387700".into()), None)));
    assert_eq!(local::target("folder:abc"), Some((Target::Folder("abc".into()), None)));
    assert_eq!(local::target("my-space"), Some((Target::Folder(String::new()), None)));
    assert_eq!(local::target("https://example.com/wiki/x"), None);
    assert_eq!(local::target("not a token"), None);
}

#[test]
fn spaces_and_tree() {
    let t = T::new();
    let a = FeishuTree::create(&t.f, &space(), "", "计划").unwrap();
    FeishuTree::create(&t.f, &space(), &a.token, "第一周").unwrap();
    t.f.add_other(&space(), "", "预算", NodeKind::Sheet);
    assert!(t.ok(&["spaces"]).contains("7000000001\t测试空间"));
    let top = t.ok(&["tree", SPACE]);
    assert!(top.contains("计划\tdocx") && top.contains(" …") && !top.contains("第一周"), "{top}");
    let all = t.json(&["tree", SPACE, "-r"]);
    let titles: Vec<&str> = all["nodes"].as_array().unwrap().iter().map(|n| n["title"].as_str().unwrap()).collect();
    assert_eq!(titles, ["计划", "第一周", "预算"]);
    assert_eq!(t.json(&["tree", &format!("node:{}", a.token)])["nodes"][0]["title"], "第一周");
}

#[test]
fn link_syncs_both_ways() {
    let t = T::new();
    t.doc("周报", "本周完成 CLI。", None);
    let plan = FeishuTree::create(&t.f, &space(), "", "计划").unwrap();
    t.f.edit(&plan.obj, |l, id| { l.apply(&[Op::Insert { at: Anchor::End(plan.obj.clone()), xml: "<p>飞书上写的</p>".into() }], id).unwrap(); });
    let top = name_of(&t.lib);

    // A preview writes nothing.
    let dry = t.json(&["link", &top, SPACE, "--dry-run"]);
    assert_eq!((dry["download"].as_u64(), dry["upload"].as_u64(), dry["dry_run"].as_bool()), (Some(1), Some(1), Some(true)));
    assert!(t.json(&["status"])["connections"].as_array().unwrap().is_empty());

    let v = t.json(&["link", &top, SPACE]);
    assert_eq!(v["linked"], true, "{v}");
    assert_eq!((v["sync"]["pulled"].as_u64(), v["sync"]["pushed"].as_u64()), (Some(1), Some(1)), "{v}");
    assert_eq!(t.text_of("计划"), "飞书上写的");
    assert_eq!(t.feishu_text(&t.feishu_doc("周报")), "本周完成 CLI。");
    // The connection is the folder's own, in its metadata.
    assert_eq!(fdl_core::api::feishu::connection::feishu_connection(&t.lib).map(|c| c.url), Some(space_url(Brand::Feishu, "7000000001")));
    let st = t.json(&["status"]);
    assert_eq!(st["connections"][0]["folder"].as_str().unwrap(), top);
    assert_eq!(st["connections"][0]["state"]["state"], "synced");
    // Linking it again, or a folder inside it, is refused.
    assert_eq!(t.try_run(&["link", &top, SPACE]).unwrap_err().code, "already_linked");
    t.folder("子");
    assert_eq!(t.try_run(&["link", "子", SPACE]).unwrap_err().code, "bad_args");
    // Nothing is pulled on the side into a linked folder.
    let lone = t.f.add_doc(&paragraphs("别处的", &["x"]));
    assert_eq!(t.try_run(&["pull", &format!("doc:{lone}")]).unwrap_err().code, "already_linked");

    // Feishu's edit comes down, this side's goes up.
    let obj = t.feishu_doc("周报");
    let b = t.f.find(&obj, "本周完成 CLI。").unwrap();
    t.f.other(&obj, &[Op::EditText { block: b, xml: "本周完成 CLI 和测试。".into() }]).unwrap();
    let id = t.store().list().into_iter().find(|e| e.title == "计划").unwrap().id;
    let mut s = t.store();
    let mut d = s.load(&id).unwrap();
    d.blocks[0].text = RichText::plain("本地改的");
    s.save(&id, &d).unwrap();
    let out = t.ok(&["sync", "周报"]);
    assert!(out.contains("synced"), "{out}");
    assert_eq!(t.text_of("周报"), "本周完成 CLI 和测试。");
    assert_eq!(t.feishu_text(&plan.obj), "本地改的");

    // `open` prints where it is; `unlink` stops, keeping both sides.
    assert!(t.ok(&["open", "周报"]).trim().starts_with("https://"));
    assert!(t.ok(&["open", &top]).trim().ends_with("/wiki/space/7000000001"));
    t.ok(&["unlink", &top]);
    assert!(fdl_core::api::feishu::connection::feishu_connection(&t.lib).is_none());
    assert!(t.store().list().iter().all(|e| e.meta.feishu.is_none()), "the pages' links go with it");
    assert!(t.json(&["status"])["connections"].as_array().unwrap().is_empty());
    assert_eq!(t.text_of("周报"), "本周完成 CLI 和测试。");
    assert_eq!(t.try_run(&["sync"]).unwrap_err().code, "not_linked");
}

#[test]
fn pull_makes_a_document_and_keeps_it() {
    let t = T::new();
    let doc = t.f.add_doc(&paragraphs("会议纪要", &["第一条"]));
    let v = t.json(&["pull", &format!("https://x.feishu.cn/docx/{doc}")]);
    assert_eq!(v["doc"], doc.as_str());
    assert_eq!(t.text_of("会议纪要"), "第一条");
    assert_eq!(t.try_run(&["pull", &format!("doc:{doc}")]).unwrap_err().code, "already_linked");
    assert_eq!(t.ok(&["open", "会议纪要"]).trim(), format!("https://x.feishu.cn/docx/{doc}"));

    let b = t.f.find(&doc, "第一条").unwrap();
    t.f.other(&doc, &[Op::EditText { block: b, xml: "第一条（改）".into() }]).unwrap();
    let s = t.json(&["sync", "会议纪要"]);
    assert_eq!(s["wrote"], true, "{s}");
    assert_eq!(t.text_of("会议纪要"), "第一条（改）");
    let st = t.json(&["status"]);
    assert_eq!(st["connections"][0]["document"], true);
    t.ok(&["unlink", "会议纪要"]);
    assert!(t.json(&["status"])["connections"].as_array().unwrap().is_empty());
}

#[test]
fn several_at_once() {
    let t = T::new();
    let (a, b) = (t.top("甲"), t.top("乙"));
    let n = FeishuTree::create(&t.f, &space(), "", "乙的家").unwrap();
    let v = t.json(&["link", "--batch", &json!([{ "folder": "甲", "to": SPACE }, { "folder": b.display().to_string(), "to": format!("node:{}", n.token) }]).to_string(), "--dry-run"]);
    let r = v["results"].as_array().unwrap();
    assert_eq!((r.len(), r[1]["title"].as_str()), (2, Some("乙的家")), "{v}");
    // One that can't fails the call, after the rest were tried (each on its line).
    let e = t.try_run(&["link", "--batch", &json!([{ "folder": "甲", "to": SPACE }, { "folder": "丙", "to": SPACE }]).to_string(), "--dry-run", "--json"]).unwrap_err();
    assert_eq!(e.code, "partial");
    t.ok(&["link", "甲", SPACE, "乙", &format!("node:{}", n.token)]);
    assert!(fdl_core::api::feishu::connection::feishu_connection(&a).is_some() && fdl_core::api::feishu::connection::feishu_connection(&b).is_some());
    let st = t.json(&["status"]);
    assert_eq!(st["connections"].as_array().unwrap().len(), 2);
    let all = t.ok(&["sync", "--all"]);
    assert_eq!(all.lines().count(), 2, "{all}");
}

#[test]
fn errors_say_what_to_do() {
    let t = T::new();
    t.folder("工作");
    assert_eq!(t.try_run(&["link", "工作"]).unwrap_err().code, "usage");
    assert_eq!(t.try_run(&["link", "工作", "https://example.com/x"]).unwrap_err().code, "bad_args");
    assert_eq!(t.try_run(&["link", "工作", "https://x.feishu.cn/docx/abc"]).unwrap_err().code, "bad_args");
    assert_eq!(t.try_run(&["link", "没有", SPACE]).unwrap_err().code, "not_found");
    t.f.set_offline(true);
    assert_eq!(t.try_run(&["spaces"]).map(|_| ()).err().map(|e| e.code.to_string()), None, "the fake's spaces don't go out");
    assert_eq!(t.try_run(&["tree", SPACE]).unwrap_err().code, "offline");
}
