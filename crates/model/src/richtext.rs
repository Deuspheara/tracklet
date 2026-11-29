//! Loro-backed rich text helpers. A rich field is stored as a Loro snapshot and
//! synced as incremental update bytes (commutative, idempotent).
use loro::{
    ExpandType, ExportMode, LoroDoc, LoroText, LoroValue, StyleConfig, StyleConfigMap, UndoManager,
    VersionVector,
};
use std::ops::Range;
use std::time::Duration;
use uuid::Uuid;
use web_time::Instant;

pub const TEXT_KEY: &str = "text";

thread_local! {
    /// Simulation hook: deterministic Loro peer ids (otherwise random per document).
    static PEER_SEED: std::cell::Cell<Option<u64>> = const { std::cell::Cell::new(None) };
}

/// Make Loro peer ids on this thread deterministic, starting at `seed` (tests and simulation).
pub fn seed_peer_ids(seed: u64) {
    PEER_SEED.with(|c| c.set(Some(seed.wrapping_mul(1_000_003).wrapping_add(1))));
}

fn new_doc() -> LoroDoc {
    let doc = LoroDoc::new();
    configure_styles(&doc);
    PEER_SEED.with(|c| {
        if let Some(n) = c.get() {
            let _ = doc.set_peer_id(n);
            c.set(Some(n.wrapping_add(1)));
        }
    });
    doc
}

fn doc_from(snapshot: &[u8]) -> LoroDoc {
    let doc = new_doc();
    if !snapshot.is_empty() {
        let _ = doc.import(snapshot);
    }
    doc
}

/// Merge `update` (or a snapshot) into a stored snapshot; returns the new snapshot.
pub fn merge(snapshot: &[u8], update: &[u8]) -> Vec<u8> {
    let doc = doc_from(snapshot);
    let _ = doc.import(update);
    doc.export(ExportMode::Snapshot).unwrap_or_default()
}

/// The text of a deleted row brought back: `inserted` (what the restoring client last saw)
/// together with everything in `buried` (what the server last held). Documents that share no
/// history are not the same text written twice, so then `inserted` stands alone.
pub fn revive(buried: &[u8], inserted: &[u8]) -> Vec<u8> {
    let theirs = doc_from(buried).oplog_vv();
    let mine = doc_from(inserted).oplog_vv();
    if !mine.is_empty() && !mine.keys().any(|peer| theirs.contains_key(peer)) {
        return inserted.to_vec();
    }
    merge(buried, inserted)
}

pub fn to_plain(snapshot: &[u8]) -> String {
    doc_from(snapshot).get_text(TEXT_KEY).to_string()
}

/// Build a snapshot containing `text` (used for seeding and tests).
pub fn from_plain(text: &str) -> Vec<u8> {
    let doc = new_doc();
    let t: LoroText = doc.get_text(TEXT_KEY);
    let _ = t.insert(0, text);
    doc.commit();
    doc.export(ExportMode::Snapshot).unwrap_or_default()
}

/// Edit helper: replace `len` chars at `pos` with `ins`, returning the *update bytes*
/// relative to `snapshot` and the new snapshot.
pub fn edit(snapshot: &[u8], pos: usize, len: usize, ins: &str) -> (Vec<u8>, Vec<u8>) {
    let doc = doc_from(snapshot);
    let before = doc.oplog_vv();
    let t = doc.get_text(TEXT_KEY);
    if len > 0 {
        let _ = t.delete(pos, len);
    }
    if !ins.is_empty() {
        let _ = t.insert(pos, ins);
    }
    doc.commit();
    let upd = doc.export(ExportMode::updates(&before)).unwrap_or_default();
    (upd, doc.export(ExportMode::Snapshot).unwrap_or_default())
}

// ======================================================================================
// Rich text: marks and blocks (ADR 0014)
// ======================================================================================

/// Mark keys stored in the Loro text container.
pub const K_BOLD: &str = "bold";
pub const K_ITALIC: &str = "italic";
pub const K_STRIKE: &str = "strike";
pub const K_CODE: &str = "code";
pub const K_LINK: &str = "link";
pub const K_MENTION: &str = "mention";
pub const K_BLOCK: &str = "block";

/// Every document gets the same expand behaviour for a key (Loro requires this): inline
/// styles keep growing while typing at their end; links, mentions and blocks never expand.
fn configure_styles(doc: &LoroDoc) {
    let mut m = StyleConfigMap::new();
    for k in [K_BOLD, K_ITALIC, K_STRIKE, K_CODE] {
        m.insert(
            k.into(),
            StyleConfig {
                expand: ExpandType::After,
            },
        );
    }
    for k in [K_LINK, K_MENTION, K_BLOCK] {
        m.insert(
            k.into(),
            StyleConfig {
                expand: ExpandType::None,
            },
        );
    }
    doc.config_text_style(m);
}

/// Line-level formatting. Stored as a `block` mark covering the whole line including its
/// trailing newline, so concurrent edits inside the line merge with it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Hash)]
pub enum Block {
    #[default]
    Paragraph,
    H1,
    H2,
    H3,
    Bullet,
    Numbered,
    Todo,
    Done,
    Quote,
    Code,
    /// Horizontal rule (an empty line).
    Divider,
    /// An image of an attached file: the line is its description and carries its link
    /// (`embed::parse_image_url`).
    Image,
    /// A table row, cells separated by tabs; the first of a run of rows is its header.
    Table,
    /// The summary line of a collapsible section.
    Toggle,
    /// A line inside the collapsible section above it.
    Detail,
    /// Source of a diagram (`flowchart`), shown with its drawing.
    Diagram,
}

impl Block {
    pub fn as_str(self) -> &'static str {
        match self {
            Block::Paragraph => "p",
            Block::H1 => "h1",
            Block::H2 => "h2",
            Block::H3 => "h3",
            Block::Bullet => "ul",
            Block::Numbered => "ol",
            Block::Todo => "todo",
            Block::Done => "done",
            Block::Quote => "quote",
            Block::Code => "code",
            Block::Divider => "hr",
            Block::Image => "img",
            Block::Table => "table",
            Block::Toggle => "toggle",
            Block::Detail => "detail",
            Block::Diagram => "diagram",
        }
    }
    pub fn parse(s: &str) -> Block {
        match s {
            "h1" => Block::H1,
            "h2" => Block::H2,
            "h3" => Block::H3,
            "ul" => Block::Bullet,
            "ol" => Block::Numbered,
            "todo" => Block::Todo,
            "done" => Block::Done,
            "quote" => Block::Quote,
            "code" => Block::Code,
            "hr" => Block::Divider,
            "img" => Block::Image,
            "table" => Block::Table,
            "toggle" => Block::Toggle,
            "detail" => Block::Detail,
            "diagram" => Block::Diagram,
            _ => Block::Paragraph,
        }
    }
    pub fn is_list(self) -> bool {
        matches!(
            self,
            Block::Bullet | Block::Numbered | Block::Todo | Block::Done
        )
    }
    pub fn is_heading(self) -> bool {
        matches!(self, Block::H1 | Block::H2 | Block::H3)
    }
    /// The block a new line gets when Enter is pressed in a line of this block.
    pub fn continued(self) -> Block {
        match self {
            Block::H1 | Block::H2 | Block::H3 => Block::Paragraph,
            Block::Done => Block::Todo,
            Block::Divider | Block::Image => Block::Paragraph,
            Block::Toggle => Block::Detail,
            b => b,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MentionKind {
    User,
    Issue,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Mention {
    pub kind: MentionKind,
    pub id: Uuid,
}

impl Mention {
    pub fn encode(&self) -> String {
        let k = match self.kind {
            MentionKind::User => 'u',
            MentionKind::Issue => 'i',
        };
        format!("{k}:{}", self.id)
    }
    pub fn decode(s: &str) -> Option<Mention> {
        let (k, id) = s.split_once(':')?;
        let kind = match k {
            "u" => MentionKind::User,
            "i" => MentionKind::Issue,
            _ => return None,
        };
        Some(Mention {
            kind,
            id: Uuid::parse_str(id).ok()?,
        })
    }
}

/// An inline mark to apply or remove.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Mark {
    Bold,
    Italic,
    Strike,
    Code,
    Link(String),
}

impl Mark {
    fn key(&self) -> &'static str {
        match self {
            Mark::Bold => K_BOLD,
            Mark::Italic => K_ITALIC,
            Mark::Strike => K_STRIKE,
            Mark::Code => K_CODE,
            Mark::Link(_) => K_LINK,
        }
    }
}

/// Inline attributes of a run of text.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Attrs {
    pub bold: bool,
    pub italic: bool,
    pub strike: bool,
    pub code: bool,
    pub link: Option<String>,
    pub mention: Option<Mention>,
}

/// A run of identically styled text; `range` is in bytes of the plain text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Run {
    pub range: Range<usize>,
    pub attrs: Attrs,
}

/// Everything a renderer needs: plain text, inline runs and one block per hard line.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct RichLayout {
    pub text: String,
    pub runs: Vec<Run>,
    pub blocks: Vec<Block>,
}

fn is_true(v: Option<&LoroValue>) -> bool {
    matches!(v, Some(LoroValue::Bool(true)))
}
fn as_str(v: Option<&LoroValue>) -> Option<String> {
    match v {
        Some(LoroValue::String(s)) => Some(s.to_string()),
        _ => None,
    }
}

/// Layout of a stored snapshot (read-only rendering of comments, previews).
pub fn layout_of(snapshot: &[u8]) -> RichLayout {
    RichDoc::from_snapshot(snapshot).layout()
}

/// Write `layout` (text, inline runs and one block per line) into an empty text container.
fn write_layout(doc: &LoroDoc, layout: &RichLayout) {
    let t = doc.get_text(TEXT_KEY);
    // A block is a mark on its line's characters: a last line that is empty needs its break.
    let mut text = layout.text.clone();
    let lines: Vec<&str> = layout.text.split('\n').collect();
    let last_is_marked = lines.last().is_some_and(|l| l.is_empty())
        && layout
            .blocks
            .get(lines.len() - 1)
            .is_some_and(|b| *b != Block::Paragraph);
    if last_is_marked {
        text.push('\n');
    }
    let _ = t.insert(0, &text);
    let chars = |byte: usize| layout.text[..byte].chars().count();
    for run in &layout.runs {
        let range = chars(run.range.start)..chars(run.range.end);
        if range.is_empty() {
            continue;
        }
        let a = &run.attrs;
        for (on, key) in [
            (a.bold, K_BOLD),
            (a.italic, K_ITALIC),
            (a.strike, K_STRIKE),
            (a.code, K_CODE),
        ] {
            if on {
                let _ = t.mark(range.clone(), key, true);
            }
        }
        if let Some(url) = &a.link {
            let _ = t.mark(range.clone(), K_LINK, url.as_str());
        }
        if let Some(m) = &a.mention {
            let _ = t.mark(range.clone(), K_MENTION, m.encode().as_str());
        }
    }
    let total = text.chars().count();
    let mut start = 0;
    for (n, line) in lines.iter().enumerate() {
        let end = (start + line.chars().count() + 1).min(total);
        match layout.blocks.get(n) {
            Some(b) if *b != Block::Paragraph && start < end => {
                let _ = t.mark(start..end, K_BLOCK, b.as_str());
            }
            _ => {}
        }
        start = end;
    }
}

/// A snapshot holding `layout`.
pub fn from_layout(layout: &RichLayout) -> Vec<u8> {
    let doc = new_doc();
    write_layout(&doc, layout);
    doc.commit();
    doc.export(ExportMode::Snapshot).unwrap_or_default()
}

/// The update bytes that turn the text of `snapshot` into `layout`, replacing all of it.
pub fn replace_with_layout(snapshot: &[u8], layout: &RichLayout) -> Vec<u8> {
    let doc = doc_from(snapshot);
    let before = doc.oplog_vv();
    let t = doc.get_text(TEXT_KEY);
    let len = t.len_unicode();
    if len > 0 {
        let _ = t.delete(0, len);
    }
    write_layout(&doc, layout);
    doc.commit();
    doc.export(ExportMode::updates(&before)).unwrap_or_default()
}

/// All mentions in a stored value (deduplicated, document order).
pub fn mentions(snapshot: &[u8]) -> Vec<Mention> {
    let mut out: Vec<Mention> = vec![];
    for r in layout_of(snapshot).runs {
        if let Some(m) = r.attrs.mention
            && !out.contains(&m)
        {
            out.push(m);
        }
    }
    out
}

/// Mentions present in `new` but not in `old`: what a commit should notify (a server hook
/// calls this on the merged value before and after applying an update).
pub fn new_mentions(old: &[u8], new: &[u8]) -> Vec<Mention> {
    let before = mentions(old);
    mentions(new)
        .into_iter()
        .filter(|m| !before.contains(m))
        .collect()
}

fn char_to_byte(text: &str, chars: usize) -> usize {
    text.char_indices()
        .nth(chars)
        .map(|(i, _)| i)
        .unwrap_or(text.len())
}

/// A live rich-text replica: a Loro document plus an undo stack scoped to local edits.
pub struct RichDoc {
    doc: LoroDoc,
    undo: UndoManager,
    /// Block of a trailing empty line (it has no character to carry a mark; not synced).
    tail: Block,
    /// Typing burst bookkeeping: consecutive plain inserts (or deletes) form one undo step.
    burst: Option<u8>,
    burst_at: Instant,
    in_group: bool,
}

impl RichDoc {
    pub fn from_snapshot(snapshot: &[u8]) -> RichDoc {
        let doc = doc_from(snapshot);
        let undo = UndoManager::new(&doc);
        RichDoc {
            doc,
            undo,
            tail: Block::Paragraph,
            burst: None,
            burst_at: Instant::now(),
            in_group: false,
        }
    }

    /// Group consecutive typing into one undo step; anything else closes the group.
    fn set_burst(&mut self, kind: Option<u8>) {
        let now = Instant::now();
        let continuing = kind.is_some()
            && self.burst == kind
            && now.duration_since(self.burst_at) < Duration::from_millis(800);
        if self.in_group && !continuing {
            self.undo.group_end();
            self.in_group = false;
        }
        if kind.is_some() && !self.in_group {
            let _ = self.undo.group_start();
            self.in_group = true;
        }
        self.burst = kind;
        self.burst_at = now;
    }

    pub fn snapshot(&self) -> Vec<u8> {
        self.doc.export(ExportMode::Snapshot).unwrap_or_default()
    }

    fn text_c(&self) -> LoroText {
        self.doc.get_text(TEXT_KEY)
    }

    pub fn text(&self) -> String {
        self.text_c().to_string()
    }

    pub fn len_chars(&self) -> usize {
        self.text_c().len_unicode()
    }

    /// Merge remote bytes (update or snapshot). Local undo history is kept.
    pub fn import(&mut self, bytes: &[u8]) {
        let _ = self.doc.import(bytes);
    }

    /// Run `f` and return the Loro update bytes it produced.
    pub fn record(&mut self, f: impl FnOnce(&mut RichDoc)) -> Vec<u8> {
        let before: VersionVector = self.doc.oplog_vv();
        f(self);
        self.doc.commit();
        self.doc
            .export(ExportMode::updates(&before))
            .unwrap_or_default()
    }

    pub fn layout(&self) -> RichLayout {
        let t = self.text_c();
        let text = t.to_string();
        let mut runs = vec![];
        let mut blocks: Vec<Block> = vec![];
        let mut at_line_start = true;
        let mut pos = 0usize;
        let segs = match t.get_richtext_value() {
            LoroValue::List(l) => l.iter().cloned().collect::<Vec<_>>(),
            _ => vec![],
        };
        for seg in segs {
            let LoroValue::Map(m) = seg else { continue };
            let Some(LoroValue::String(s)) = m.get("insert") else {
                continue;
            };
            let attrs_map = match m.get("attributes") {
                Some(LoroValue::Map(a)) => Some(a.clone()),
                _ => None,
            };
            let get = |k: &str| attrs_map.as_ref().and_then(|a| a.get(k));
            let attrs = Attrs {
                bold: is_true(get(K_BOLD)),
                italic: is_true(get(K_ITALIC)),
                strike: is_true(get(K_STRIKE)),
                code: is_true(get(K_CODE)),
                link: as_str(get(K_LINK)),
                mention: as_str(get(K_MENTION)).and_then(|s| Mention::decode(&s)),
            };
            let block = as_str(get(K_BLOCK))
                .map(|s| Block::parse(&s))
                .unwrap_or_default();
            for c in s.chars() {
                if at_line_start {
                    blocks.push(block);
                    at_line_start = false;
                }
                if c == '\n' {
                    at_line_start = true;
                }
            }
            let end = pos + s.len();
            if attrs != Attrs::default() {
                runs.push(Run {
                    range: pos..end,
                    attrs,
                });
            }
            pos = end;
        }
        if at_line_start {
            blocks.push(self.tail);
        }
        RichLayout { text, runs, blocks }
    }

    /// Char ranges (including the trailing newline) of each hard line.
    fn lines(text: &str) -> Vec<Range<usize>> {
        let mut out = vec![];
        let mut start = 0;
        let mut n = 0;
        for c in text.chars() {
            n += 1;
            if c == '\n' {
                out.push(start..n);
                start = n;
            }
        }
        out.push(start..n);
        out
    }

    fn line_of(lines: &[Range<usize>], pos: usize) -> usize {
        lines
            .iter()
            .position(|r| pos < r.end || r.end == r.start)
            .unwrap_or(lines.len() - 1)
            .min(lines.len() - 1)
    }

    /// Set a line's block mark (or clear it for paragraphs). A trailing empty line is kept
    /// in `tail`.
    fn mark_line(&mut self, range: Range<usize>, block: Block) {
        let t = self.text_c();
        if range.start == range.end {
            self.tail = block;
            return;
        }
        if block == Block::Paragraph {
            let _ = t.unmark(range, K_BLOCK);
        } else {
            let _ = t.mark(range, K_BLOCK, block.as_str());
        }
    }

    /// Block of the line holding char position `pos`.
    pub fn block_at(&self, pos: usize) -> Block {
        let l = self.layout();
        let lines = Self::lines(&l.text);
        let i = Self::line_of(&lines, pos);
        l.blocks.get(i).copied().unwrap_or_default()
    }

    /// Replace `len` chars at `pos` with `ins`; new lines inherit the line's block
    /// (headings continue as paragraphs, done checks as open ones). `hint` overrides the
    /// block of the edited line (a trailing empty line shown with a block).
    /// Returns the update bytes.
    pub fn edit(&mut self, pos: usize, len: usize, ins: &str, hint: Option<Block>) -> Vec<u8> {
        self.set_burst(match (len, ins.is_empty(), ins.contains('\n')) {
            (0, false, false) => Some(0),
            (_, true, _) if len > 0 => Some(1),
            _ => None,
        });
        self.record(|d| {
            let l = d.layout();
            let lines = Self::lines(&l.text);
            let first = Self::line_of(&lines, pos);
            let orig = hint.unwrap_or_else(|| l.blocks.get(first).copied().unwrap_or_default());
            let at_start = pos == lines[first].start;
            let t = d.text_c();
            if len > 0 {
                let _ = t.delete(pos, len);
            }
            if !ins.is_empty() {
                let _ = t.insert(pos, ins);
            }
            let text = d.text();
            let lines = Self::lines(&text);
            let added = ins.chars().filter(|c| *c == '\n').count();
            let last = first + added;
            #[allow(clippy::needless_range_loop)]
            for i in first..=last.min(lines.len() - 1) {
                let want = if i == first || (i == last && at_start) {
                    orig
                } else {
                    orig.continued()
                };
                let have = {
                    let l = d.layout();
                    l.blocks.get(i).copied().unwrap_or_default()
                };
                if have != want || lines[i].start == lines[i].end {
                    d.mark_line(lines[i].clone(), want);
                }
            }
        })
    }

    /// Apply or remove an inline mark on a char range.
    pub fn format(&mut self, range: Range<usize>, mark: &Mark, on: bool) -> Vec<u8> {
        self.set_burst(None);
        self.record(|d| {
            if range.is_empty() {
                return;
            }
            let t = d.text_c();
            let key = mark.key();
            let _ = if on {
                match mark {
                    Mark::Link(url) => t.mark(range, key, url.as_str()),
                    _ => t.mark(range, key, true),
                }
            } else {
                t.unmark(range, key)
            };
        })
    }

    /// Turn a char range into a mention chip.
    pub fn mention(&mut self, range: Range<usize>, m: Mention) -> Vec<u8> {
        self.set_burst(None);
        self.record(|d| {
            if !range.is_empty() {
                let _ = d.text_c().mark(range, K_MENTION, m.encode().as_str());
            }
        })
    }

    /// Set the block of the line holding `pos`.
    pub fn set_block(&mut self, pos: usize, block: Block) -> Vec<u8> {
        self.set_burst(None);
        self.record(|d| {
            let text = d.text();
            let lines = Self::lines(&text);
            let i = Self::line_of(&lines, pos);
            d.mark_line(lines[i].clone(), block);
        })
    }

    /// Replace the whole text with `layout`, as one undo step. Returns the update bytes.
    pub fn rewrite(&mut self, layout: &RichLayout) -> Vec<u8> {
        self.set_burst(None);
        self.record(|d| {
            let t = d.text_c();
            let len = t.len_unicode();
            if len > 0 {
                let _ = t.delete(0, len);
            }
            write_layout(&d.doc, layout);
        })
    }

    pub fn undo(&mut self) -> Option<Vec<u8>> {
        self.set_burst(None);
        if !self.undo.can_undo() {
            return None;
        }
        Some(self.record(|d| {
            let _ = d.undo.undo();
        }))
    }

    pub fn redo(&mut self) -> Option<Vec<u8>> {
        self.set_burst(None);
        Some(self.record(|d| {
            let _ = d.undo.redo();
        }))
    }

    pub fn can_undo(&self) -> bool {
        self.undo.can_undo()
    }

    pub fn undo_count(&self) -> usize {
        self.undo.undo_count()
    }

    /// Force the undo stack to start a new step (after a pause or a structural change).
    pub fn checkpoint(&mut self) {
        self.set_burst(None);
    }

    /// Byte range -> char range in the current text (UI inputs speak bytes, Loro chars).
    fn chars_of(&self, r: &Range<usize>) -> Range<usize> {
        let text = self.text();
        let c = |b: usize| text[..b.min(text.len())].chars().count();
        c(r.start)..c(r.end)
    }

    /// `edit` with a byte range of the current text.
    pub fn edit_bytes(&mut self, replaced: Range<usize>, with: &str) -> Vec<u8> {
        let r = self.chars_of(&replaced);
        self.edit(r.start, r.len(), with, None)
    }

    pub fn format_bytes(&mut self, range: Range<usize>, mark: &Mark, on: bool) -> Vec<u8> {
        let r = self.chars_of(&range);
        self.format(r, mark, on)
    }

    pub fn mention_bytes(&mut self, range: Range<usize>, m: Mention) -> Vec<u8> {
        let r = self.chars_of(&range);
        self.mention(r, m)
    }

    pub fn set_block_bytes(&mut self, at: usize, block: Block) -> Vec<u8> {
        let r = self.chars_of(&(at..at));
        self.set_block(r.start, block)
    }

    /// Chars -> bytes in the current text.
    pub fn byte_of(&self, chars: usize) -> usize {
        char_to_byte(&self.text(), chars)
    }
}

// ---- Markdown shortcuts ---------------------------------------------------------------

/// `prefix` is the text before the caret on the current line, `space` was just typed.
/// Returns the block to apply (the prefix is deleted).
pub fn block_shortcut(prefix: &str) -> Option<Block> {
    match prefix {
        "#" => Some(Block::H1),
        "##" => Some(Block::H2),
        "###" => Some(Block::H3),
        "-" | "*" => Some(Block::Bullet),
        "[]" | "[ ]" => Some(Block::Todo),
        "[x]" | "[X]" => Some(Block::Done),
        ">" => Some(Block::Quote),
        ">>>" => Some(Block::Toggle),
        p if p.len() >= 2
            && p.ends_with('.')
            && p[..p.len() - 1].chars().all(|c| c.is_ascii_digit()) =>
        {
            Some(Block::Numbered)
        }
        _ => None,
    }
}

/// Typing the third backtick on an otherwise empty line starts a code block.
pub fn code_fence_shortcut(prefix: &str) -> bool {
    prefix == "``"
}

/// An inline Markdown shortcut that fires when the closing delimiter is typed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InlineMatch {
    /// Byte range of the opening delimiter in the text before the caret.
    pub open: Range<usize>,
    /// Byte range of already-typed closing delimiter chars (the typed char is not inserted).
    pub close: Range<usize>,
    pub mark: Mark,
}

/// `before` is the text before the caret on the line; `typed` is the char being typed.
pub fn inline_shortcut(before: &str, typed: char) -> Option<InlineMatch> {
    let n = before.len();
    let content_ok = |s: &str| !s.is_empty() && !s.starts_with(' ') && !s.ends_with(' ');
    match typed {
        '*' => {
            // **bold* + *
            if let Some(body) = before.strip_suffix('*')
                && let Some(open) = body.rfind("**")
            {
                let content = &body[open + 2..];
                if content_ok(content) && !content.contains('*') {
                    return Some(InlineMatch {
                        open: open..open + 2,
                        close: n - 1..n,
                        mark: Mark::Bold,
                    });
                }
            }
            // *italic + *
            if let Some(open) = before.rfind('*') {
                let content = &before[open + 1..];
                let prev_ok = open == 0 || before[..open].ends_with(' ');
                if prev_ok && content_ok(content) && !before[..open].ends_with('*') {
                    return Some(InlineMatch {
                        open: open..open + 1,
                        close: n..n,
                        mark: Mark::Italic,
                    });
                }
            }
            None
        }
        '_' => {
            let open = before.rfind('_')?;
            let content = &before[open + 1..];
            let prev_ok = open == 0 || before[..open].ends_with(' ');
            (prev_ok && content_ok(content)).then_some(InlineMatch {
                open: open..open + 1,
                close: n..n,
                mark: Mark::Italic,
            })
        }
        '`' => {
            let open = before.rfind('`')?;
            let content = &before[open + 1..];
            (!content.is_empty() && !content.contains('`') && open + 1 < n).then_some(InlineMatch {
                open: open..open + 1,
                close: n..n,
                mark: Mark::Code,
            })
        }
        '~' => {
            let body = before.strip_suffix('~')?;
            let open = body.rfind("~~")?;
            let content = &body[open + 2..];
            (content_ok(content) && !content.contains('~')).then_some(InlineMatch {
                open: open..open + 2,
                close: n - 1..n,
                mark: Mark::Strike,
            })
        }
        _ => None,
    }
}
