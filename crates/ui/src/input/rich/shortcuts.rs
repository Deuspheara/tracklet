//! Rich-text keyboard shortcuts: markdown-style typing triggers (`- `, `1. `, `**`), Enter /
//! Backspace block behaviour and paste (URL auto-link). Entry points: `try_shortcut`, `rich_enter`,
//! `rich_backspace`, `rich_paste`.
use super::*;

impl TextInput {
    /// Markdown shortcuts on a typed char. Returns true when the char was consumed.
    pub(in crate::input) fn try_shortcut(&mut self, typed: &str, cx: &mut Context<Self>) -> bool {
        let mut it = typed.chars();
        let (Some(c), None) = (it.next(), it.next()) else {
            return false;
        };
        if !self.rich || !self.selected_range.is_empty() || self.marked_range.is_some() {
            return false;
        }
        let cur = self.selected_range.start;
        let lb = self.line_bounds(cur);
        let prefix = self.content[lb.start..cur].to_string();
        let block = self.block_at(cur);
        if block != Block::Paragraph {
            // inline shortcuts still apply inside blocks (except code)
            if matches!(block, Block::Code | Block::Diagram) {
                return false;
            }
        } else if c == ' '
            && let Some(b) = model::richtext::block_shortcut(&prefix)
        {
            self.delete_range(lb.start..cur, cx);
            cx.emit(RichEvent::SetBlock {
                at: lb.start,
                block: b,
            });
            return true;
        } else if c == '`' && model::richtext::code_fence_shortcut(&prefix) {
            self.delete_range(lb.start..cur, cx);
            cx.emit(RichEvent::SetBlock {
                at: lb.start,
                block: Block::Code,
            });
            return true;
        }
        if let Some(m) = model::richtext::inline_shortcut(&prefix, c) {
            let base = lb.start;
            let (open, close) = (
                base + m.open.start..base + m.open.end,
                base + m.close.start..base + m.close.end,
            );
            let content_len = close.start - open.end;
            // delete the closing chars first so the opening offsets stay valid
            self.delete_range(close.clone(), cx);
            self.delete_range(open.clone(), cx);
            let content = open.start..open.start + content_len;
            cx.emit(RichEvent::Format {
                range: content.clone(),
                mark: m.mark.clone(),
                on: true,
            });
            self.selected_range = content.end..content.end;
            // typing right after must not continue the style
            self.typing = vec![(m.mark, false)];
            cx.notify();
            return true;
        }
        false
    }

    /// Enter in a rich input. Returns true when handled.
    pub(in crate::input) fn rich_enter(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if !self.rich {
            return false;
        }
        if self.menu.is_some() {
            self.menu_apply(window, cx);
            return true;
        }
        let cur = self.cursor_offset();
        let lb = self.line_bounds(cur);
        let block = self.block_at(cur);
        if block == Block::Table && self.selected_range.is_empty() {
            self.table_enter(cx);
            return true;
        }
        let leaves = matches!(
            block,
            Block::Quote | Block::Code | Block::Toggle | Block::Detail | Block::Diagram
        );
        if lb.is_empty() && (block.is_list() || leaves) && self.selected_range.is_empty() {
            cx.emit(RichEvent::SetBlock {
                at: lb.start,
                block: Block::Paragraph,
            });
            return true;
        }
        false
    }

    /// Backspace at the start of a formatted line first removes the formatting.
    pub(in crate::input) fn rich_backspace(&mut self, cx: &mut Context<Self>) -> bool {
        if !self.rich || !self.selected_range.is_empty() {
            return false;
        }
        let cur = self.selected_range.start;
        let lb = self.line_bounds(cur);
        if self.block_at(cur) == Block::Table {
            return self.table_backspace(cx);
        }
        if cur == lb.start && self.block_at(cur) != Block::Paragraph {
            cx.emit(RichEvent::SetBlock {
                at: lb.start,
                block: Block::Paragraph,
            });
            return true;
        }
        false
    }

    /// Paste hook for rich content. Returns true when handled.
    pub(in crate::input) fn rich_paste(
        &mut self,
        item: &gpui::ClipboardItem,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if !self.rich {
            return false;
        }
        // attachments hook: images / files in the clipboard are handed to the app
        let mut files = vec![];
        for e in item.entries() {
            match e {
                gpui::ClipboardEntry::Image(img) => {
                    cx.emit(RichEvent::PasteImage {
                        bytes: img.bytes.clone(),
                        format: format!("{:?}", img.format).to_lowercase(),
                    });
                    return true;
                }
                gpui::ClipboardEntry::ExternalPaths(p) => files.extend(p.paths().iter().cloned()),
                _ => {}
            }
        }
        if !files.is_empty() {
            cx.emit(RichEvent::DropFiles(files));
            return true;
        }
        let Some(text) = item.text() else {
            return false;
        };
        if !looks_like_url(&text) {
            return false;
        }
        let url = text.trim().to_string();
        let sel = self.selected_range.clone();
        if !sel.is_empty() {
            cx.emit(RichEvent::Format {
                range: sel,
                mark: Mark::Link(url),
                on: true,
            });
        } else {
            let at = sel.start;
            self.replace_text_in_range(None, &url, window, cx);
            cx.emit(RichEvent::Format {
                range: at..at + url.len(),
                mark: Mark::Link(url),
                on: true,
            });
        }
        true
    }
}
