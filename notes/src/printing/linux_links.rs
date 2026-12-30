//! WebKitGTK may flatten anchors (#895). Poppler's optional pdftotext reports
//! the actual printed word boxes, after pagination, in points from the top.
use super::anchors::Anchors;
use lopdf::{Document, Object, dictionary};
use std::path::Path;

struct Word {
    page: usize,
    range: std::ops::Range<usize>,
    rect: [f64; 4],
}

fn boxes(xml: &str) -> Option<(String, Vec<Word>, usize)> {
    use quick_xml::{Reader, events::Event};
    let mut reader = Reader::from_str(xml);
    let (mut text, mut words, mut page, mut height) = (String::new(), Vec::new(), 0, 0.);
    loop {
        match reader.read_event().ok()? {
            Event::Start(tag) => {
                let num = |key: &str| -> Option<f64> {
                    let attr = tag.try_get_attribute(key).ok()??;
                    std::str::from_utf8(&attr.value).ok()?.parse().ok()
                };
                match tag.name().as_ref() {
                    b"page" => { height = num("height")?; page += 1; }
                    b"word" if page > 0 => {
                        let rect = [num("xMin")?, height - num("yMax")?, num("xMax")?, height - num("yMin")?];
                        let start = text.len();
                        let raw = reader.read_text(tag.name()).ok()?;
                        text.extend(quick_xml::escape::unescape(&raw).ok()?.chars().filter(|c| !c.is_whitespace()));
                        if text.len() > start { words.push(Word { page: page - 1, range: start..text.len(), rect }); }
                    }
                    _ => {}
                }
            }
            Event::Eof => return Some((text, words, page)),
            _ => {}
        }
    }
}

fn annotate(doc: &mut Document, anchors: &Anchors, xml: &str) -> bool {
    let Some((text, words, count)) = boxes(xml) else { return false };
    let pages: Vec<_> = doc.get_pages().into_values().collect();
    if count != pages.len() { return false }
    let mut add = vec![vec![]; count];
    for (range, url) in &anchors.links {
        let label = &anchors.text[range.clone()];
        let start = if text == anchors.text { range.start } else {
            let Some(i) = text.find(label) else { continue };
            if text.rfind(label) != Some(i) || anchors.text.rfind(label) != Some(range.start) || anchors.text.find(label) != Some(range.start) { continue }
            i
        };
        let end = start + label.len();
        let part = &words[words.partition_point(|w| w.range.end <= start)..words.partition_point(|w| w.range.start < end)];
        // Never extend the click target into adjacent non-link text.
        if part.first().is_none_or(|w| w.range.start != start) || part.last().is_none_or(|w| w.range.end != end) { continue }
        for w in part { add[w.page].push((w.rect, url)); }
    }
    let mut changed = false;
    for (id, links) in pages.into_iter().zip(add) {
        // Preserve pages that already carry annotations, including indirect arrays.
        let Ok(page) = doc.get_dictionary(id) else { continue };
        if links.is_empty() || page.has(b"Annots") { continue }
        let notes = links.into_iter().map(|(rect, url)| {
            Object::Reference(doc.add_object(dictionary! {
                "Type" => "Annot", "Subtype" => "Link", "Rect" => rect.map(Object::Real).to_vec(),
                "Border" => vec![0.into(), 0.into(), 0.into()],
                "A" => dictionary! { "S" => "URI", "URI" => Object::string_literal(url.as_bytes()) },
            }))
        }).collect::<Vec<Object>>();
        if let Ok(page) = doc.get_dictionary_mut(id) { page.set("Annots", notes); changed = true; }
    }
    changed
}

pub(super) fn restore(path: &Path, html: &str) {
    let anchors = Anchors::read(html);
    if anchors.links.is_empty() { return }
    let Ok(file) = std::fs::File::open(path) else { return };
    let Ok(out) = std::process::Command::new("pdftotext").args(["-bbox", "-", "-"]).stdin(file).output() else { return };
    if !out.status.success() { return }
    let Ok(xml) = std::str::from_utf8(&out.stdout) else { return };
    let Ok(mut doc) = Document::load(path) else { return };
    if !annotate(&mut doc, &anchors, xml) { return }
    let tmp = path.with_extension(format!("{}.pdf", uuid::Uuid::new_v4()));
    if doc.save(&tmp).and_then(|_| std::fs::rename(&tmp, path)).is_err() { let _ = std::fs::remove_file(tmp); }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn linux_pdf_restores_only_unambiguous_links_and_keeps_existing_annotations() {
        let mut doc = Document::with_version("1.4");
        let pages = doc.new_object_id();
        let page = doc.add_object(dictionary! { "Type" => "Page", "Parent" => pages, "MediaBox" => vec![0.into(),0.into(),300.into(),400.into()] });
        doc.objects.insert(pages, dictionary! { "Type" => "Pages", "Kids" => vec![page.into()], "Count" => 1 }.into());
        let catalog = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages });
        doc.trailer.set("Root", catalog);
        let html = r#"<a href="https://example.org/">Halo notes</a>"#;
        let xml = r#"<page height="400"><word xMin="10" yMin="20" xMax="55" yMax="30">Halo notes</word></page>"#;
        let mut copy = doc.clone();
        assert!(!annotate(&mut copy, &Anchors::read(&format!("{html}Halo notes")), xml));
        assert!(annotate(&mut copy, &Anchors::read(html), xml));
        assert!(!annotate(&mut copy, &Anchors::read(html), xml));
        let ann = copy.get_page_annotations(page).unwrap();
        assert_eq!(ann[0].get(b"Rect").unwrap().as_array().unwrap()[1].as_float().unwrap(), 370.);
        assert_eq!(ann[0].get(b"A").unwrap().as_dict().unwrap().get(b"URI").unwrap().as_str().unwrap(), b"https://example.org/");
        let dir = fdl_core::vfs::TestDir::new("linux-links");
        let file = dir.join("test.pdf");
        let font = doc.add_object(dictionary! { "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Helvetica" });
        let content = doc.add_object(lopdf::Stream::new(lopdf::Dictionary::new(), b"BT /F1 12 Tf 20 360 Td (Halo notes) Tj ET".to_vec()));
        let p = doc.get_dictionary_mut(page).unwrap();
        p.set("Resources", dictionary! { "Font" => dictionary! { "F1" => font } });
        p.set("Contents", content);
        doc.save(&file).unwrap();
        restore(&file, html);
        let result = Document::load(&file).unwrap();
        if std::process::Command::new("pdftotext").arg("-v").output().is_ok() {
            assert_eq!(result.get_page_annotations(page).unwrap().len(), 1);
        }
    }
}
