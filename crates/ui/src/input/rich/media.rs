//! The pictures editors and rich text can show. The app hands them over by attachment id as it
//! fetches them; a text never fetches anything itself.
//! Owns: `Picture`, `set_rich_image`, `rich_image`.
use gpui::{App, Global, Image};
use model::Uuid;
use std::collections::HashMap;
use std::sync::Arc;

#[derive(Clone)]
pub struct Picture {
    pub image: Arc<Image>,
    pub width: u32,
    pub height: u32,
}

#[derive(Default)]
struct RichMedia(HashMap<Uuid, Picture>);

impl Global for RichMedia {}

/// Make the picture of attachment `id` available to rich text.
pub fn set_rich_image(cx: &mut App, id: Uuid, picture: Picture) {
    cx.default_global::<RichMedia>().0.insert(id, picture);
}

pub fn rich_image(cx: &App, id: Uuid) -> Option<Picture> {
    cx.try_global::<RichMedia>()?.0.get(&id).cloned()
}
