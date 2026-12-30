//! The edit menu over text a finger picked out (iOS's, Android's): what it can offer.
//! What it offers where: `editor::touch`, `input`.

/// One of the edit menu's commands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Item { Cut, Copy, Paste, Select, SelectAll, Delete, Comment }

impl Item {
    pub fn label(self) -> &'static str {
        match self {
            Item::Cut => crate::l10n::text("剪切"),
            Item::Copy => crate::l10n::text("复制"),
            Item::Paste => crate::l10n::text("粘贴"),
            Item::Select => crate::l10n::tr("选择", "Select"),
            Item::SelectAll => crate::l10n::text("全选"),
            Item::Delete => crate::l10n::text("删除"),
            Item::Comment => crate::l10n::text("评论"),
        }
    }
}
