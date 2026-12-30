//! A Markdown file's 评论 on disk (docs/design/comments.md): the threads its
//! text cannot hold, kept beside it with a stamp on every field, and read
//! back as `model::Thread`s with their anchors as text quotes.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::model::{Reply, Solved, Thread};
use crate::comments::{extract, Quote};
use crate::model::Document;

/// A Markdown file's threads, which its text cannot hold: one file per device
/// (`.quiet/comments/<device id>/<document id>.json`), each with every thread
/// as that device last saw it and a stamp on every field, merged on read by
/// the latest stamp (as `.quiet/meta/` is). Deleted threads and replies stay
/// as tombstones so an older copy cannot bring them back.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Sidecar {
    pub v: u32,
    #[serde(default)]
    pub threads: Vec<SideThread>,
}

/// A value and the time (unix ms, hybrid clock) it was set.
pub type Stamped<T> = (T, u64);

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SideThread {
    pub id: String,
    #[serde(default)]
    pub whole: bool,
    pub quote: Stamped<String>,
    #[serde(default)]
    pub anchor: Option<Stamped<Option<Quote>>>,
    #[serde(default)]
    pub solved: Option<Stamped<Option<SideSolved>>>,
    #[serde(default)]
    pub deleted: Option<Stamped<bool>>,
    #[serde(default)]
    pub replies: Vec<SideReply>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SideSolved {
    pub by: String,
    pub at: u64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SideReply {
    pub id: String,
    pub author: String,
    pub at: u64,
    /// DocxXML inline content (`docxml::inline_xml`), so links survive.
    pub text: Stamped<String>,
    #[serde(default)]
    pub edited: Option<u64>,
    #[serde(default)]
    pub deleted: Option<Stamped<bool>>,
    /// 回应 as (emoji, who).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reactions: Option<Stamped<Vec<(String, String)>>>,
}

fn later<T: Clone>(a: &Option<Stamped<T>>, b: &Option<Stamped<T>>) -> Option<Stamped<T>> {
    match (a, b) {
        (Some(x), Some(y)) => Some(if y.1 > x.1 { y.clone() } else { x.clone() }),
        (x, None) => x.clone(),
        (None, y) => y.clone(),
    }
}

impl Sidecar {
    /// Every device's files merged: per thread and reply, each field's latest.
    pub fn merged(files: &[Sidecar]) -> Sidecar {
        let mut out = Sidecar { v: 1, threads: vec![] };
        for f in files {
            for t in &f.threads {
                let Some(have) = out.threads.iter_mut().find(|h| h.id == t.id) else { out.threads.push(t.clone()); continue };
                if t.quote.1 > have.quote.1 { have.quote = t.quote.clone() }
                have.anchor = later(&have.anchor, &t.anchor);
                have.solved = later(&have.solved, &t.solved);
                have.deleted = later(&have.deleted, &t.deleted);
                have.whole |= t.whole;
                for r in &t.replies {
                    let Some(hr) = have.replies.iter_mut().find(|h| h.id == r.id) else { have.replies.push(r.clone()); continue };
                    if r.text.1 > hr.text.1 { hr.text = r.text.clone(); hr.edited = r.edited }
                    hr.deleted = later(&hr.deleted, &r.deleted);
                    hr.reactions = later(&hr.reactions, &r.reactions);
                }
                have.replies.sort_by_key(|r| r.at);
            }
        }
        out.threads.sort_by_key(|t| t.replies.first().map_or(0, |r| r.at));
        out
    }

    /// The live threads, and their anchors to put back in the text.
    pub fn threads(&self) -> (Vec<Thread>, Vec<(String, Quote)>) {
        let mut threads = vec![];
        let mut anchors = vec![];
        for t in &self.threads {
            if t.deleted.as_ref().is_some_and(|d| d.0) { continue }
            let replies: Vec<Reply> = t.replies.iter().filter(|r| !r.deleted.as_ref().is_some_and(|d| d.0)).map(|r| Reply {
                id: r.id.clone(), author: r.author.clone(), at: r.at, edited: r.edited,
                text: crate::docxml::parse_inline(&r.text.0),
                reactions: r.reactions.as_ref().map(|x| x.0.clone()).unwrap_or_default(),
            }).collect();
            if replies.is_empty() { continue }
            if let Some((Some(q), _)) = &t.anchor { anchors.push((t.id.clone(), q.clone())) }
            threads.push(Thread {
                id: t.id.clone(), quote: t.quote.0.clone(), whole: t.whole,
                solved: t.solved.as_ref().and_then(|s| s.0.as_ref()).map(|s| Solved { by: s.by.clone(), at: s.at }),
                replies,
            });
        }
        (threads, anchors)
    }

    /// This device's file after a save of `doc`: everything as it is now, a
    /// field keeping the stamp `seen` (the merged files as last read) had for
    /// it when unchanged, else stamped `now`; threads and replies gone since
    /// become tombstones.
    pub fn after(seen: &Sidecar, doc: &Document, now: u64) -> Sidecar {
        let quotes: HashMap<String, Quote> = extract(doc).into_iter().collect();
        let mut out = Sidecar { v: 1, threads: vec![] };
        let stamp = |old: Option<u64>, same: bool| if same { old.unwrap_or(now) } else { now };
        for t in &doc.comments {
            let old = seen.threads.iter().find(|s| s.id == t.id);
            let anchor = quotes.get(&t.id).cloned();
            let solved = t.solved.as_ref().map(|s| SideSolved { by: s.by.clone(), at: s.at });
            let replies = t.replies.iter().map(|r| {
                let text = crate::docxml::inline_xml(&r.text);
                let o = old.and_then(|o| o.replies.iter().find(|x| x.id == r.id));
                SideReply {
                    id: r.id.clone(), author: r.author.clone(), at: r.at, edited: r.edited,
                    text: (text.clone(), stamp(o.map(|o| o.text.1), o.is_some_and(|o| o.text.0 == text))),
                    deleted: None,
                    reactions: {
                        let was = o.and_then(|o| o.reactions.as_ref());
                        (!r.reactions.is_empty() || was.is_some()).then(|| (r.reactions.clone(), stamp(was.map(|w| w.1), was.is_some_and(|w| w.0 == r.reactions))))
                    },
                }
            });
            let mut replies: Vec<SideReply> = replies.collect();
            if let Some(o) = old {
                for r in &o.replies {
                    if !t.replies.iter().any(|x| x.id == r.id) {
                        let gone = r.deleted.as_ref().is_some_and(|d| d.0);
                        replies.push(SideReply { deleted: Some((true, if gone { r.deleted.as_ref().map_or(now, |d| d.1) } else { now })), ..r.clone() });
                    }
                }
            }
            replies.sort_by_key(|r| r.at);
            out.threads.push(SideThread {
                id: t.id.clone(), whole: t.whole,
                quote: (t.quote.clone(), stamp(old.map(|o| o.quote.1), old.is_some_and(|o| o.quote.0 == t.quote))),
                anchor: Some((anchor.clone(), stamp(old.and_then(|o| o.anchor.as_ref().map(|a| a.1)), old.and_then(|o| o.anchor.as_ref()).is_some_and(|a| a.0 == anchor)))),
                solved: Some((solved.clone(), stamp(old.and_then(|o| o.solved.as_ref().map(|a| a.1)), old.and_then(|o| o.solved.as_ref()).map_or(solved.is_none(), |a| a.0 == solved)))),
                deleted: None,
                replies,
            });
        }
        for s in &seen.threads {
            if doc.comments.iter().any(|t| t.id == s.id) { continue }
            let gone = s.deleted.as_ref().filter(|d| d.0).map_or(now, |d| d.1);
            out.threads.push(SideThread { deleted: Some((true, gone)), ..s.clone() });
        }
        out
    }

    pub fn is_empty(&self) -> bool { self.threads.is_empty() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::comments::add_id;
    use crate::model::{Block, RichText};

    fn para(s: &str) -> Block { Block::text(s) }

    fn mark(doc: &mut Document, block: usize, r: std::ops::Range<usize>, id: &str) {
        doc.blocks[block].text.update_marks(r, |m| add_id(&mut m.comments, id));
    }

    #[test]
    fn sidecars_merge_by_stamp_and_keep_tombstones() {
        let mut doc = Document { blocks: vec![para("one two three")], ..Default::default() };
        doc.comments.push(Thread::new("two".into(), false, "me", RichText::plain("hi")));
        let id = doc.comments[0].id.clone();
        mark(&mut doc, 0, 4..7, &id);
        let a = Sidecar::after(&Sidecar::default(), &doc, 10);
        // Another device saw a, replied.
        let mut other = doc.clone();
        other.comments[0].replies.push(Reply::new("you", RichText::plain("yo")));
        let b = Sidecar::after(&a, &other, 20);
        // This device, still at a, solves it.
        let mut mine = doc.clone();
        mine.comments[0].solved = Some(Solved { by: "me".into(), at: 30 });
        let a2 = Sidecar::after(&a, &mine, 30);
        let m = Sidecar::merged(&[a2.clone(), b.clone()]);
        let (threads, anchors) = m.threads();
        assert_eq!(threads[0].replies.len(), 2);
        assert!(threads[0].solved.is_some());
        assert_eq!(anchors[0].1.exact, "two");
        // Deleted here: stays deleted after merging with the older copy.
        let mut none = doc.clone();
        none.comments.clear();
        let gone = Sidecar::after(&m, &none, 40);
        assert!(Sidecar::merged(&[gone, b]).threads().0.is_empty());
    }

    #[test]
    fn sidecar_keeps_reactions() {
        let mut doc = Document { blocks: vec![para("one two")], ..Default::default() };
        doc.comments.push(Thread::new("two".into(), false, "me", RichText::plain("hi")));
        let id = doc.comments[0].id.clone();
        mark(&mut doc, 0, 4..7, &id);
        let plain = Sidecar::after(&Sidecar::default(), &doc, 10);
        // none given: nothing written for them, as a sidecar from before 回应 reads
        assert!(!serde_json::to_string(&plain).unwrap().contains("reactions"));
        doc.comments[0].replies[0].toggle_reaction("Claude", "👍");
        let a = Sidecar::after(&plain, &doc, 20);
        let json = serde_json::to_string(&a).unwrap();
        let back: Sidecar = serde_json::from_str(&json).unwrap();
        assert_eq!(back.threads().0[0].replies[0].reactions, vec![("👍".to_string(), "Claude".to_string())]);
        // taken back later on another device: the later stamp wins
        let mut other = doc.clone();
        other.comments[0].replies[0].toggle_reaction("Claude", "👍");
        let b = Sidecar::after(&a, &other, 30);
        assert!(Sidecar::merged(&[a.clone(), b]).threads().0[0].replies[0].reactions.is_empty());
        // a sidecar written before 回应 (no field) still reads
        let old = json.replace(r#","reactions":[[["👍","Claude"]],20]"#, "");
        assert!(!old.contains("reactions"));
        assert_eq!(serde_json::from_str::<Sidecar>(&old).unwrap().threads().0[0].replies.len(), 1);
    }
}
