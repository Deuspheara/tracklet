//! Rich-text support for [`TextInput`](super::TextInput): per-line shaping with block metrics,
//! inline runs from marks, decorations (bullets, checkboxes, quote bars, code blocks, dividers),
//! remote cursors, the slash / mention menus and the formatting actions. The CRDT lives in the
//! app (`model::richtext::RichDoc`); this module only renders and turns keystrokes into events.
use super::*;
use crate::components::popover_shell;
use crate::i18n;
use crate::theme::{Theme, avatar_color};
use gpui::{AnyElement, Font, FontStyle, FontWeight, Hsla, StrikethroughStyle};
use model::richtext::{Attrs, Block, Mark, Mention, MentionKind, Run};

/// Monospace family used for inline code in rich text.
pub const FONT_MONO: &str = if cfg!(target_family = "wasm") {
    // A browser has only the fonts the app brings.
    crate::theme::FONT_MONO
} else {
    "Menlo"
};

/// One shaped hard line with its block metrics.
pub struct LineBox {
    pub start: usize,
    /// Bytes of its text.
    pub len: usize,
    pub line: gpui::WrappedLine,
    /// A table row's texts, one per cell (`line` is then empty).
    pub cells: Vec<CellBox>,
    pub lh: Pixels,
    pub indent: Pixels,
    /// Top of the text area (after `pad_top`), relative to the element.
    pub y: Pixels,
    pub pad_top: Pixels,
    pub text_h: Pixels,
    /// Room under the text (cell padding, a card's caption, a diagram).
    pub extra: Pixels,
    /// Folded away with its collapsible section.
    pub hidden: bool,
    pub block: Block,
    pub ordinal: usize,
    pub size: Pixels,
    pub art: Art,
}

/// One cell of a table row.
pub struct CellBox {
    /// Byte of the line where the cell's text starts, and its length.
    pub at: usize,
    pub len: usize,
    /// Left edge of the text, and the width of the whole cell.
    pub x: Pixels,
    pub width: Pixels,
    pub line: gpui::WrappedLine,
}

/// What a line shows besides its text.
#[derive(Debug)]
pub enum Art {
    None,
    /// The chevron of a collapsible section.
    Toggle {
        section: usize,
        open: bool,
    },
    /// The picture above its description.
    Image {
        id: model::Uuid,
        percent: u8,
        width: Pixels,
        height: Pixels,
    },
    Card(model::embed::LinkCard),
    /// The card of a line that is a link to a file.
    File {
        id: model::Uuid,
        icon: &'static str,
        size: SharedString,
    },
    Row {
        header: bool,
        columns: usize,
        cell: Pixels,
    },
    /// The drawing under the last line of a diagram's source.
    Chart(std::rc::Rc<ChartArt>),
}

/// A collaborator's caret, drawn with a coloured label.
#[derive(Clone, Debug, PartialEq)]
pub struct RemoteCursor {
    /// Byte offset in the current text (clamped on draw).
    pub offset: usize,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MentionCandidate {
    pub label: String,
    pub sub: String,
    pub mention: Mention,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MenuKind {
    Slash,
    Mention,
    /// The menu of a table column, opened from its header.
    Table,
}

#[derive(Clone, Copy, Debug)]
pub struct MenuState {
    pub kind: MenuKind,
    /// Byte offset of the trigger char (`/` or `@`).
    pub anchor: usize,
    pub sel: usize,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SlashAction {
    Block(Block),
    NewTable,
    PickImage,
    /// Offered inside a table only.
    Table(TableOp),
    /// Offered on an image only.
    Width(u8),
}

const SLASH: &[(i18n::Msg, &str, &str, SlashAction)] = &[
    (
        i18n::MAC_UI_HEADING1,
        "#",
        "h1 title",
        SlashAction::Block(Block::H1),
    ),
    (
        i18n::MAC_UI_HEADING2,
        "##",
        "h2 subtitle",
        SlashAction::Block(Block::H2),
    ),
    (
        i18n::MAC_UI_HEADING3,
        "###",
        "h3 section",
        SlashAction::Block(Block::H3),
    ),
    (
        i18n::MAC_UI_BULLETED_LIST,
        "-",
        "bullet ul",
        SlashAction::Block(Block::Bullet),
    ),
    (
        i18n::MAC_UI_NUMBERED_LIST,
        "1.",
        "number ol",
        SlashAction::Block(Block::Numbered),
    ),
    (
        i18n::MAC_UI_TODO_LIST,
        "[]",
        "todo check task",
        SlashAction::Block(Block::Todo),
    ),
    (
        i18n::MAC_UI_QUOTE,
        ">",
        "blockquote",
        SlashAction::Block(Block::Quote),
    ),
    (
        i18n::MAC_UI_CODE_BLOCK,
        "```",
        "code pre",
        SlashAction::Block(Block::Code),
    ),
    (
        i18n::MAC_UI_DIVIDER,
        "---",
        "rule line hr",
        SlashAction::Block(Block::Divider),
    ),
    (
        i18n::MAC_UI_IMAGE,
        "![]",
        "picture file photo",
        SlashAction::PickImage,
    ),
    (
        i18n::MAC_UI_TABLE,
        "| |",
        "grid columns rows",
        SlashAction::NewTable,
    ),
    (
        i18n::MAC_UI_COLLAPSIBLE,
        ">>>",
        "toggle details fold",
        SlashAction::Block(Block::Toggle),
    ),
    (
        i18n::MAC_UI_DIAGRAM,
        "mermaid",
        "flowchart chart graph",
        SlashAction::Block(Block::Diagram),
    ),
    (
        i18n::MAC_UI_ROW_BELOW,
        "",
        "table row add",
        SlashAction::Table(TableOp::RowBelow),
    ),
    (
        i18n::MAC_UI_DELETE_ROW,
        "",
        "table row remove",
        SlashAction::Table(TableOp::DeleteRow),
    ),
    (
        i18n::MAC_UI_COLUMN_LEFT,
        "",
        "table column add",
        SlashAction::Table(TableOp::ColumnLeft),
    ),
    (
        i18n::MAC_UI_COLUMN_RIGHT,
        "",
        "table column add",
        SlashAction::Table(TableOp::ColumnRight),
    ),
    (
        i18n::MAC_UI_DELETE_COLUMN,
        "",
        "table column remove",
        SlashAction::Table(TableOp::DeleteColumn),
    ),
    (
        i18n::MAC_UI_IMAGE_WIDTH25,
        "",
        "size small",
        SlashAction::Width(25),
    ),
    (
        i18n::MAC_UI_IMAGE_WIDTH50,
        "",
        "size medium",
        SlashAction::Width(50),
    ),
    (
        i18n::MAC_UI_IMAGE_WIDTH75,
        "",
        "size large",
        SlashAction::Width(75),
    ),
    (
        i18n::MAC_UI_IMAGE_WIDTH100,
        "",
        "size full",
        SlashAction::Width(100),
    ),
];

pub(super) struct MenuItem {
    pub label: String,
    pub hint: String,
}

/// Block metrics: (font size, line height, weight, mono, top padding, indent).
fn metrics(block: Block, bs: Pixels, bl: Pixels) -> (Pixels, Pixels, f32, bool, Pixels, Pixels) {
    match block {
        Block::H1 => (bs * 1.55, bl * 1.45, 600., false, bl * 0.5, px(0.)),
        Block::H2 => (bs * 1.3, bl * 1.2, 600., false, bl * 0.4, px(0.)),
        Block::H3 => (bs * 1.12, bl * 1.08, 600., false, bl * 0.3, px(0.)),
        Block::Bullet | Block::Numbered | Block::Todo | Block::Done => {
            (bs, bl, 400., false, px(0.), px(22.))
        }
        Block::Quote => (bs, bl, 400., false, px(0.), px(14.)),
        Block::Code | Block::Diagram => (bs * 0.88, bl, 400., true, px(0.), px(12.)),
        Block::Toggle => (bs, bl, 600., false, px(6.), px(22.)),
        Block::Detail => (bs, bl, 400., false, px(0.), px(22.)),
        Block::Image => (bs * 0.88, bl, 400., false, px(4.), px(0.)),
        Block::Divider | Block::Paragraph | Block::Table => (bs, bl, 400., false, px(0.), px(0.)),
    }
}

fn font_for(base: &Font, attrs: &Attrs, weight: f32, mono: bool) -> Font {
    let mut f = base.clone();
    if mono || attrs.code {
        f.family = FONT_MONO.into();
    }
    // The weight of the block, or of the element around the editor if that is heavier.
    f.weight = FontWeight(if attrs.bold {
        700.
    } else {
        weight.max(base.weight.0)
    });
    if attrs.italic {
        f.style = FontStyle::Italic;
    }
    f
}

mod art;
mod blocks;
mod decorations;
mod geometry;
mod interact;
mod marks;
mod media;
mod menu;
mod presence;
mod read;
mod render;
mod setters;
mod shortcuts;
mod tables;

use art::{CELL_MENU, HANDLE, paint_chart};
pub use blocks::ChartArt;
use blocks::{CELL_PAD, CHART_PAD, around, image_size};
pub(in crate::input) use interact::Resizing;
pub use media::{Picture, RichFile, rich_file, rich_image, set_rich_file, set_rich_image};
pub use read::rich_read;
pub(in crate::input) use render::shape_lines;
use tables::TableOp;

/// True for a bare http(s) URL without whitespace (paste auto-link).
pub(in crate::input) fn looks_like_url(t: &str) -> bool {
    let t = t.trim();
    (t.starts_with("http://") || t.starts_with("https://")) && !t.contains(char::is_whitespace)
}
