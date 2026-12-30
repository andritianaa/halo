use markup5ever_rcdom::{Handle, NodeData, RcDom};

#[derive(Default)]
pub(super) struct Anchors {
    pub(super) text: String,
    pub(super) links: Vec<(std::ops::Range<usize>, String)>,
}

impl Anchors {
    pub fn read(html: &str) -> Self {
        use html5ever::tendril::TendrilSink;
        let mut a = Self::default();
        if html.contains("<a href=") {
            let dom = html5ever::parse_document(RcDom::default(), Default::default()).one(html);
            a.visit(&dom.document);
        }
        a
    }

    fn visit(&mut self, node: &Handle) {
        let start = self.text.len();
        let mut url = None;
        match &node.data {
            NodeData::Text { contents } => self.text.extend(contents.borrow().chars().filter(|c| !c.is_whitespace())),
            NodeData::Element { name, attrs, .. } => match name.local.as_ref() {
                "head" | "style" | "script" | "svg" => return,
                "a" => url = attrs.borrow().iter().find(|a| a.name.local.as_ref() == "href" && crate::paste::link_ok(&a.value)).map(|a| a.value.to_string()),
                _ => {}
            },
            _ => {}
        }
        for child in node.children.borrow().iter() { self.visit(child); }
        if let Some(url) = url && self.text.len() > start { self.links.push((start..self.text.len(), url)); }
    }
}
