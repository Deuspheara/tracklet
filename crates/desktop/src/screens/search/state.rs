//! Search screen state: tabs, hits (with the words of matching comments) and the `SearchUi` input
//! entity.
//! Owns: `SearchUi`, `SearchTab`, `Hit`.
//! Not allowed: rendering.
use super::*;
use crate::i18n;
use gpui::SharedString;
use std::collections::HashMap;

/// Result scope tab.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum SearchTab {
    #[default]
    All,
    Issues,
    Projects,
    Documents,
}

impl SearchTab {
    /// Every tab, in display order.
    pub const ALL: [SearchTab; 4] = [
        SearchTab::All,
        SearchTab::Issues,
        SearchTab::Projects,
        SearchTab::Documents,
    ];
    /// Display label.
    pub fn label(self) -> &'static str {
        match self {
            SearchTab::All => i18n::t(i18n::MAC_SEARCH_ALL),
            SearchTab::Issues => i18n::t(i18n::MAC_SEARCH_ISSUES),
            SearchTab::Projects => i18n::t(i18n::MAC_SEARCH_PROJECTS),
            SearchTab::Documents => i18n::t(i18n::MAC_SEARCH_DOCUMENTS),
        }
    }
}

/// A search result (issue, project, document, or an issue found by one of its comments).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Hit {
    Issue(Uuid),
    /// `(issue, comment)`: the words are in the comment, not in the title or description.
    Comment(Uuid, Uuid),
    Project(Uuid),
    Document(Uuid),
}

/// Search page state (input entity, tab, hits, recents).
pub struct SearchUi {
    pub input: Entity<TextInput>,
    pub tab: SearchTab,
    pub recent: Vec<String>,
    pub hits: Vec<Hit>,
    /// The matching words of each comment and document-body hit, by comment or document.
    pub snippets: HashMap<Uuid, SharedString>,
    pub sel: usize,
    /// Selection is only drawn once the keyboard moved it.
    pub nav: bool,
    /// The "Filter" operator menu is open.
    pub filter_menu: bool,
    /// View to return to on Esc.
    pub back: Option<View>,
    pub _sub: gpui::Subscription,
}

impl SearchUi {
    /// Build the state and its text-input subscriptions.
    pub fn new(window: &mut Window, cx: &mut Context<Tracklet>) -> SearchUi {
        let input = cx.new(|cx| TextInput::new(cx, i18n::t(i18n::MAC_SEARCH_SEARCH_HINT), false));
        let sub = cx.subscribe_in(
            &input,
            window,
            |this: &mut Tracklet, _, ev: &TextInputEvent, window, cx| match ev {
                TextInputEvent::Changed { .. } => this.search_run(cx),
                TextInputEvent::Submit => this.search_submit(window, cx),
                TextInputEvent::Cancel => this.search_escape(window, cx),
                TextInputEvent::Blur => {}
            },
        );
        SearchUi {
            input,
            tab: SearchTab::All,
            recent: vec![],
            hits: vec![],
            snippets: HashMap::new(),
            sel: 0,
            nav: false,
            filter_menu: false,
            back: None,
            _sub: sub,
        }
    }
}
