//! The pictures and files editors and rich text can show. The app hands them over by
//! attachment id; a text never fetches or opens anything itself.
//! Owns: `Picture`, `set_rich_image`, `rich_image`, `RichFile`, `set_rich_file`, `rich_file`,
//! `file_line`.
use gpui::{App, Global, Image, SharedString};
use model::Uuid;
use model::embed::parse_image_url;
use model::richtext::RichLayout;
use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;
use std::sync::Arc;

#[derive(Clone)]
pub struct Picture {
    pub image: Arc<Image>,
    pub width: u32,
    pub height: u32,
}

/// A file that is not shown as a picture: what its card says, and what opening it does.
#[derive(Clone)]
pub struct RichFile {
    pub name: SharedString,
    pub content_type: SharedString,
    pub size: i64,
    pub open: Rc<dyn Fn(&mut App)>,
}

#[derive(Default)]
struct RichMedia(HashMap<Uuid, Picture>);

#[derive(Default)]
struct RichFiles(HashMap<Uuid, RichFile>);

impl Global for RichFiles {}

impl Global for RichMedia {}

/// Make the picture of attachment `id` available to rich text.
pub fn set_rich_image(cx: &mut App, id: Uuid, picture: Picture) {
    cx.default_global::<RichMedia>().0.insert(id, picture);
}

pub fn rich_image(cx: &App, id: Uuid) -> Option<Picture> {
    cx.try_global::<RichMedia>()?.0.get(&id).cloned()
}

/// Make attachment `id` available to rich text as a file.
pub fn set_rich_file(cx: &mut App, id: Uuid, file: RichFile) {
    cx.default_global::<RichFiles>().0.insert(id, file);
}

pub fn rich_file(cx: &App, id: Uuid) -> Option<RichFile> {
    cx.try_global::<RichFiles>()?.0.get(&id).cloned()
}

/// The attachment a line stands for: a line that is one link to it and nothing else.
pub(super) fn file_of<'a>(
    mut links: impl Iterator<Item = (&'a Range<usize>, &'a str)>,
    line: Range<usize>,
) -> Option<Uuid> {
    let (id, _) = links.find_map(|(range, url)| {
        (range.start <= line.start && range.end >= line.end && !line.is_empty())
            .then(|| parse_image_url(url))?
    })?;
    Some(id)
}

/// [`file_of`] for a read-only layout.
pub(super) fn file_line(layout: &RichLayout, line: Range<usize>) -> Option<Uuid> {
    let links = layout
        .runs
        .iter()
        .filter_map(|r| Some((&r.range, r.attrs.link.as_deref()?)));
    file_of(links, line)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_is_a_line_that_is_only_its_link() {
        let id = Uuid::from_u128(7);
        let url = format!("attachment:{id}");
        let found = |link: Range<usize>, line: Range<usize>| {
            file_of([(&link, url.as_str())].into_iter(), line)
        };
        assert_eq!(found(4..12, 4..12), Some(id));
        assert_eq!(found(4..8, 4..12), None);
        assert_eq!(found(0..4, 4..4), None);
        let web = 0..3;
        assert_eq!(
            file_of([(&web, "https://a.example")].into_iter(), 0..3),
            None
        );
    }
}
