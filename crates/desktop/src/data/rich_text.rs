//! Rich values as they are shown: read once per stored value instead of on every frame, and
//! formatted even when they were stored as unformatted markdown.
//!
//! Owns: `shown`. Not allowed: changing what is stored.
use model::markdown;
use model::richtext::{self, RichLayout};
use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::rc::Rc;

/// Values kept before the cache starts over.
const KEPT: usize = 2_000;

type Cache = HashMap<(u64, usize), Rc<RichLayout>>;

thread_local! {
    static CACHE: RefCell<Cache> = RefCell::new(Cache::new());
}

/// The text, marks and blocks to show for the stored `value`.
pub fn shown(value: &[u8]) -> Rc<RichLayout> {
    let mut hash = DefaultHasher::new();
    value.hash(&mut hash);
    let key = (hash.finish(), value.len());
    if let Some(found) = CACHE.with_borrow(|c| c.get(&key).cloned()) {
        return found;
    }
    let stored = richtext::layout_of(value);
    let layout = Rc::new(markdown::unformatted(&stored).unwrap_or(stored));
    CACHE.with_borrow_mut(|c| {
        if c.len() >= KEPT {
            c.clear();
        }
        c.insert(key, layout.clone());
    });
    layout
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unformatted_markdown_is_shown_formatted_and_read_once() {
        let value = richtext::from_plain("## Goal\n- ship");
        let first = shown(&value);
        assert_eq!(first.text, "Goal\nship");
        assert!(Rc::ptr_eq(&first, &shown(&value)));
        assert_eq!(shown(&richtext::from_plain("Ship it.")).text, "Ship it.");
    }
}
