//! What can be done to the drawn parts of blocks: folding a section, opening a column's menu,
//! sizing an image by its corner, inserting an image, and keeping the caret in view.
//! Owns: `Resizing`, `TextInput::{art_click, drag_resize, finish_resize, reveal_caret,
//! insert_image, set_image_width}`.
use super::*;
use model::Uuid;
use model::embed::{IMAGE_WIDTHS, image_url, parse_image_url};

/// An image whose corner is being dragged.
#[derive(Clone, Copy, Debug)]
pub(in crate::input) struct Resizing {
    /// Byte where the image's line starts.
    pub start: usize,
    pub id: Uuid,
    /// The width shown now.
    pub percent: u8,
    /// Left edge of the editor in the window, and the image's width at 100%.
    from: Pixels,
    full: Pixels,
}

/// The offered width closest to `percent`.
fn nearest(percent: f32) -> u8 {
    IMAGE_WIDTHS
        .into_iter()
        .min_by_key(|w| (f32::from(*w) - percent).abs() as u32)
        .unwrap_or(100)
}

impl TextInput {
    /// A press on a chevron, a column's menu mark or an image's corner. True when it was one.
    pub(in crate::input) fn art_click(
        &mut self,
        local: Point<Pixels>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        enum Hit {
            Fold(usize, usize),
            Column(usize),
            File(Uuid),
            Corner(Resizing),
        }
        let left = self.last_bounds.map_or(px(0.), |b| b.left());
        let hit = self
            .lines
            .borrow()
            .iter()
            .filter(|l| !l.hidden)
            .find_map(|lb| {
                let on_text = local.y >= lb.y && local.y < lb.y + lb.lh;
                match &lb.art {
                    Art::Toggle { section, .. } if on_text && local.x < lb.indent => {
                        Some(Hit::Fold(*section, lb.end()))
                    }
                    Art::File { id, .. }
                        if local.x < lb.indent && local.y >= lb.y && local.y < lb.bottom() =>
                    {
                        Some(Hit::File(*id))
                    }
                    Art::Row {
                        header: true,
                        columns,
                        cell,
                    } if on_text => (0..*columns).find_map(|k| {
                        let right = *cell * (k + 1) as f32;
                        if local.x < right - CELL_MENU || local.x >= right {
                            return None;
                        }
                        let at = lb.cells.get(k).map_or(lb.len, |c| c.at + c.len);
                        Some(Hit::Column(lb.start + at))
                    }),
                    Art::Image {
                        id,
                        percent,
                        width,
                        height,
                    } => {
                        let bottom = lb.y - px(4.);
                        let on = local.x >= *width - HANDLE
                            && local.x <= *width
                            && local.y >= bottom - HANDLE.min(*height)
                            && local.y <= bottom;
                        on.then(|| {
                            Hit::Corner(Resizing {
                                start: lb.start,
                                id: *id,
                                percent: *percent,
                                from: left,
                                full: *width * (100. / f32::from((*percent).max(1))),
                            })
                        })
                    }
                    _ => None,
                }
            });
        match hit {
            Some(Hit::Fold(section, summary_end)) => {
                if !self.folded.remove(&section) {
                    self.folded.insert(section);
                    // The caret must not stay inside what is folded away.
                    self.selected_range = summary_end..summary_end;
                }
                cx.notify();
            }
            Some(Hit::File(id)) => {
                if let Some(file) = rich_file(cx, id) {
                    (file.open)(cx);
                }
            }
            Some(Hit::Column(at)) => {
                self.selected_range = at..at;
                self.menu = Some(MenuState {
                    kind: MenuKind::Table,
                    anchor: at,
                    sel: 0,
                });
                self.menu_scroll = gpui::ScrollHandle::new();
                cx.notify();
            }
            Some(Hit::Corner(r)) => self.resizing = Some(r),
            None => return false,
        }
        true
    }

    /// Follow the pointer while an image's corner is held. True while resizing.
    pub(in crate::input) fn drag_resize(&mut self, x: Pixels, cx: &mut Context<Self>) -> bool {
        let Some(r) = &mut self.resizing else {
            return false;
        };
        let wanted = f32::from(x - r.from) / f32::from(r.full).max(1.) * 100.;
        let percent = nearest(wanted);
        if percent != r.percent {
            r.percent = percent;
            cx.notify();
        }
        true
    }

    pub(in crate::input) fn finish_resize(&mut self, cx: &mut Context<Self>) {
        if let Some(r) = self.resizing.take() {
            self.set_image_width(r.start, r.id, r.percent, cx);
        }
    }

    /// Store the width of the image on the line starting at `start`.
    pub(super) fn set_image_width(
        &mut self,
        start: usize,
        id: Uuid,
        percent: u8,
        cx: &mut Context<Self>,
    ) {
        let line = self.line_bounds(start);
        if line.is_empty() {
            return;
        }
        cx.emit(RichEvent::Format {
            range: line,
            mark: Mark::Link(image_url(id, percent)),
            on: true,
        });
        cx.notify();
    }

    /// The attachment shown on the image line holding `off`.
    pub(super) fn image_at(&self, off: usize) -> Option<Uuid> {
        if self.block_at(off) != Block::Image {
            return None;
        }
        let line = self.line_bounds(off);
        self.runs
            .iter()
            .filter(|r| r.range.start < line.end && r.range.end > line.start)
            .find_map(|r| parse_image_url(r.attrs.link.as_deref()?))
            .map(|(id, _)| id)
    }

    /// Unfold the section the caret has moved into.
    pub(in crate::input) fn reveal_caret(&mut self) {
        if self.folded.is_empty() {
            return;
        }
        let lines: Vec<&str> = self.content.split('\n').collect();
        let near = around(&lines, &self.blocks, &self.folded);
        let cur = self.content[..self.cursor_offset().min(self.content.len())]
            .matches('\n')
            .count();
        if near.get(cur).is_some_and(|a| a.hidden)
            && let Some(section) = near[..cur].iter().rev().find_map(|a| a.toggle)
        {
            self.folded.remove(&section);
        }
    }

    /// Insert the image of attachment `id` on its own line at the caret, described by `alt`.
    pub fn insert_image(&mut self, id: Uuid, alt: &str, cx: &mut Context<Self>) {
        if !self.rich {
            return;
        }
        let alt = alt.replace(['\n', '\t'], " ");
        let alt = if alt.trim().is_empty() {
            "image"
        } else {
            alt.trim()
        };
        let line = self.line_bounds(self.cursor_offset());
        if !line.is_empty() {
            self.splice(line.end..line.end, "\n", cx);
            let at = self.cursor_offset();
            cx.emit(RichEvent::SetBlock {
                at,
                block: Block::Paragraph,
            });
        }
        let at = self.cursor_offset();
        // The break after it is where writing goes on.
        let next = self.content[at..].starts_with('\n');
        self.splice(
            at..at,
            &format!("{alt}{}", if next { "" } else { "\n" }),
            cx,
        );
        cx.emit(RichEvent::SetBlock {
            at,
            block: Block::Image,
        });
        cx.emit(RichEvent::Format {
            range: at..at + alt.len(),
            mark: Mark::Link(image_url(id, 100)),
            on: true,
        });
        let after = at + alt.len() + 1;
        self.selected_range = after..after;
        cx.notify();
    }
}
