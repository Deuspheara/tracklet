//! Picker popover state: `PickerKind`, `Opt`, `Picker`.
//! Owns: plain data types (no rendering).
use crate::i18n;
use gpui::{Entity, Subscription};
use model::Value;
use ui::TextInput;
use uuid::Uuid;

/// Width of the date popover.
pub const DATE_W: f32 = 292.;

#[derive(Clone, Debug)]
pub enum PickerKind {
    Status,
    Priority,
    Assignee,
    Delegate,
    Label,
    Project,
    Cycle,
    /// Milestone of the issue's project.
    Milestone,
    /// Due date: month grid plus type-to-parse (see `rules::date`).
    Due,
    /// Estimate points of the team's scale.
    Estimate,
    /// Parent issue search (set / convert to sub-issue).
    Parent,
    /// Move to another team (new number).
    Team,
    /// Start (or restart) a new issue from a template.
    Template,
    /// Whom a new template belongs to: the workspace or one team.
    TemplateScope,
    /// First step of adding a relation: pick the relation type.
    RelationType,
    /// Second step: search the issue to relate to.
    Relation(RelKind),
    /// Not a property: jump to another project, cycle or saved view.
    GoTo(GoKind),
    /// Not a property: the coding agent to start on the issue.
    Agent,
    /// How often the issue repeats.
    Recurrence,
    /// When to be reminded of the issue.
    Reminder,
}

/// What the "go to" dropdown lists.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GoKind {
    Project,
    Initiative,
    Cycle,
    View,
}

/// A relation as the user states it. Stored as one `IssueRelation` row (`blocks`, `related`,
/// `duplicate`); "blocked by" is the reverse of `blocks` and is stored with the roles swapped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RelKind {
    Blocks,
    BlockedBy,
    Related,
    Duplicate,
    /// Reverse display of `Duplicate`; never picked, only shown.
    DuplicatedBy,
}

impl PickerKind {
    /// What the picker's search field asks for.
    pub fn placeholder(&self) -> &'static str {
        match self {
            PickerKind::Status => i18n::t(i18n::MAC_SHELL_CHANGE_STATUS),
            PickerKind::Priority => i18n::t(i18n::MAC_SHELL_SET_PRIORITY_TO),
            PickerKind::Assignee => i18n::t(i18n::MAC_SHELL_ASSIGN_TO),
            PickerKind::Delegate => i18n::t(i18n::MAC_SHELL_DELEGATE_TO_AGENT),
            PickerKind::Label => i18n::t(i18n::MAC_SHELL_CHANGE_OR_ADD_LABELS),
            PickerKind::Project => i18n::t(i18n::MAC_SHELL_SET_PROJECT),
            PickerKind::Cycle => i18n::t(i18n::MAC_SHELL_SET_CYCLE),
            PickerKind::Milestone => i18n::t(i18n::MAC_SHELL_SET_MILESTONE),
            PickerKind::Due => i18n::t(i18n::MAC_SHELL_TYPE_ADATE_FRI_NEXT_MONTH),
            PickerKind::Team => i18n::t(i18n::MAC_SHELL_MOVE_TO_TEAM2),
            PickerKind::Template => i18n::t(i18n::MAC_SHELL_USE_TEMPLATE),
            PickerKind::TemplateScope => i18n::t(i18n::MAC_SHELL_TEMPLATE_OF),
            PickerKind::Estimate => i18n::t(i18n::MAC_SHELL_SET_ESTIMATE2),
            PickerKind::Parent => i18n::t(i18n::MAC_SHELL_SET_PARENT_ISSUE),
            PickerKind::RelationType => i18n::t(i18n::MAC_SHELL_ADD_RELATION),
            PickerKind::Relation(RelKind::Blocks) => i18n::t(i18n::MAC_SHELL_BLOCKS_WHICH_ISSUE),
            PickerKind::Relation(RelKind::BlockedBy) => {
                i18n::t(i18n::MAC_SHELL_BLOCKED_BY_WHICH_ISSUE)
            }
            PickerKind::Relation(RelKind::Related) => {
                i18n::t(i18n::MAC_SHELL_RELATED_TO_WHICH_ISSUE)
            }
            PickerKind::Relation(_) => i18n::t(i18n::MAC_SHELL_DUPLICATE_OF_WHICH_ISSUE),
            PickerKind::GoTo(_) => i18n::t(i18n::MAC_SHELL_GO_TO),
            PickerKind::Agent => i18n::t(i18n::MAC_SHELL_START_WHICH_AGENT),
            PickerKind::Recurrence => i18n::t(i18n::MAC_SHELL_REPEAT),
            PickerKind::Reminder => i18n::t(i18n::MAC_SHELL_REMIND_ME2),
        }
    }
}

impl RelKind {
    pub const ALL: [RelKind; 4] = [
        RelKind::Blocks,
        RelKind::BlockedBy,
        RelKind::Related,
        RelKind::Duplicate,
    ];
    /// Stored `IssueRelation.kind` value.
    pub fn stored(self) -> i64 {
        match self {
            RelKind::Blocks | RelKind::BlockedBy => 0,
            RelKind::Related => 1,
            RelKind::Duplicate | RelKind::DuplicatedBy => 2,
        }
    }
    /// Section label ("Blocks", "Blocked by", "Related", "Duplicate of").
    pub fn label(self) -> &'static str {
        match self {
            RelKind::Blocks => "Blocks",
            RelKind::BlockedBy => "Blocked by",
            RelKind::Related => "Related to",
            RelKind::Duplicate => "Duplicate of",
            RelKind::DuplicatedBy => "Duplicated by",
        }
    }
    /// The label as shown; `label` stays English for agent prompts.
    pub fn shown_label(self) -> &'static str {
        i18n::t(match self {
            RelKind::Blocks => i18n::MAC_ISSUES_BLOCKS,
            RelKind::BlockedBy => i18n::MAC_ISSUES_BLOCKED_BY,
            RelKind::Related => i18n::MAC_ISSUES_RELATED_TO,
            RelKind::Duplicate => i18n::MAC_ISSUES_DUPLICATE_OF,
            RelKind::DuplicatedBy => i18n::MAC_ISSUES_DUPLICATED_BY,
        })
    }
    /// Lucide icon of the relation.
    pub fn icon(self) -> &'static str {
        match self {
            RelKind::Blocks => "relation-blocks",
            RelKind::BlockedBy => "relation-blocked-by",
            RelKind::Related => "link",
            RelKind::Duplicate | RelKind::DuplicatedBy => "copy",
        }
    }
}

/// Date picker cursor: the highlighted day and the month on show.
#[derive(Clone, Debug)]
pub struct DateUi {
    /// Day currently set on the issue(s).
    pub current: Option<i64>,
    /// Keyboard cursor (day number); the visible month follows it.
    pub cursor: i64,
}

#[derive(Clone, Debug)]
pub struct Opt {
    pub label: String,
    pub value: Value,
    pub kind: i64,
    pub color: Option<gpui::Hsla>,
    pub active: bool,
    pub toggle: Option<Uuid>,
}

pub struct Picker {
    pub kind: PickerKind,
    pub targets: Vec<Uuid>,
    pub input: Entity<TextInput>,
    pub all: Vec<Opt>,
    pub shown: Vec<Opt>,
    pub sel: usize,
    /// Opened from the create modal: edits the draft instead of issues.
    pub for_create: bool,
    /// Opened from the palette: renders as the palette's next page.
    pub in_palette: bool,
    /// Window-space top-left of the popover (None: centred fallback).
    pub anchor: Option<gpui::Point<gpui::Pixels>>,
    /// Date picker state (`PickerKind::Due` only).
    pub date: Option<DateUi>,
    /// The search text the rows were last filtered with.
    pub query: String,
    pub _sub: Subscription,
}

/// The number shown beside row `i` of a picker: typing it, before any search text, picks that
/// row. `None` where rows carry no number (their digits search).
pub fn number_hint(kind: &PickerKind, i: usize, opt: &Opt) -> Option<String> {
    let n = match kind {
        PickerKind::Status | PickerKind::RelationType => i as i64 + 1,
        PickerKind::Priority => opt.kind,
        PickerKind::Assignee if i == 0 => 0,
        PickerKind::Estimate => i as i64,
        _ => return None,
    };
    // One key press: a two-digit number could never be typed.
    (0..=9).contains(&n).then(|| n.to_string())
}

/// What "copy" puts on the clipboard for an issue.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum CopyField {
    Id,
    Url,
    Branch,
    Title,
}

/// Estimate scale of a team. Points are stored as plain integers; the scale only decides which
/// values are offered and how they read (t-shirt sizes are 1..=5 shown as XS..XL).
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum EstimateScale {
    #[default]
    Fibonacci,
    Linear,
    TShirt,
}

impl EstimateScale {
    pub const ALL: [EstimateScale; 3] = [
        EstimateScale::Fibonacci,
        EstimateScale::Linear,
        EstimateScale::TShirt,
    ];
    /// Name shown in Settings.
    pub fn name(self) -> &'static str {
        match self {
            EstimateScale::Fibonacci => "Fibonacci",
            // English keeps the name in code: the words kept out of `i18n/` include it.
            EstimateScale::Linear if i18n::code() == "en" => "Linear",
            EstimateScale::Linear => i18n::t(i18n::MAC_SETTINGS_SCALE_LINEAR),
            EstimateScale::TShirt => "T-shirt",
        }
    }
    /// The synced `TeamEstimate.scale` value; unknown values (newer clients) read as the default.
    pub fn from_model(v: i64) -> EstimateScale {
        match v {
            model::ESTIMATE_LINEAR => EstimateScale::Linear,
            model::ESTIMATE_TSHIRT => EstimateScale::TShirt,
            _ => EstimateScale::Fibonacci,
        }
    }
    pub fn to_model(self) -> i64 {
        match self {
            EstimateScale::Fibonacci => model::ESTIMATE_FIBONACCI,
            EstimateScale::Linear => model::ESTIMATE_LINEAR,
            EstimateScale::TShirt => model::ESTIMATE_TSHIRT,
        }
    }
    /// `TRACKLET_ESTIMATE_SCALE`, which overrides every team's setting when present.
    pub fn from_env() -> Option<EstimateScale> {
        std::env::var("TRACKLET_ESTIMATE_SCALE")
            .ok()
            .map(|s| EstimateScale::parse(&s))
    }
    /// `fibonacci`, `linear` or `tshirt` (any case); anything else is the default.
    pub fn parse(s: &str) -> EstimateScale {
        match s.trim().to_lowercase().as_str() {
            "linear" => EstimateScale::Linear,
            "tshirt" | "t-shirt" => EstimateScale::TShirt,
            _ => EstimateScale::Fibonacci,
        }
    }
    /// The values the picker offers (besides "No estimate").
    pub fn values(self) -> &'static [i64] {
        match self {
            EstimateScale::Fibonacci => &[1, 2, 3, 5, 8, 13],
            EstimateScale::Linear => &[1, 2, 3, 4, 5],
            EstimateScale::TShirt => &[1, 2, 3, 4, 5],
        }
    }
    /// Short label for chips and rows ("5", "M").
    pub fn short(self, v: i64) -> String {
        match (self, v) {
            (EstimateScale::TShirt, 1) => "XS".into(),
            (EstimateScale::TShirt, 2) => "S".into(),
            (EstimateScale::TShirt, 3) => "M".into(),
            (EstimateScale::TShirt, 4) => "L".into(),
            (EstimateScale::TShirt, 5) => "XL".into(),
            _ => v.to_string(),
        }
    }
    /// Row label ("5 points", "1 point", "M").
    pub fn long(self, v: i64) -> String {
        match self {
            EstimateScale::TShirt => self.short(v),
            _ if v == 1 => i18n::t(i18n::MAC_ISSUES_POINT_ONE).into(),
            _ => i18n::fill(i18n::t(i18n::MAC_ISSUES_POINT_MANY), "n", v),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scales_offer_their_values_and_label_them() {
        assert_eq!(EstimateScale::Fibonacci.values(), &[1, 2, 3, 5, 8, 13]);
        assert_eq!(EstimateScale::TShirt.short(4), "L");
        assert_eq!(EstimateScale::Linear.long(1), "1 point");
        assert_eq!(EstimateScale::Fibonacci.long(8), "8 points");
        assert_eq!(EstimateScale::default(), EstimateScale::Fibonacci);
        assert_eq!(EstimateScale::parse("T-Shirt"), EstimateScale::TShirt);
        assert_eq!(EstimateScale::parse("linear"), EstimateScale::Linear);
        assert_eq!(EstimateScale::parse("?"), EstimateScale::Fibonacci);
        for s in EstimateScale::ALL {
            assert_eq!(EstimateScale::from_model(s.to_model()), s);
        }
        assert_eq!(EstimateScale::from_model(42), EstimateScale::Fibonacci);
    }

    #[test]
    fn rows_carry_single_key_numbers_only_where_they_are_shown() {
        let opt = |kind| Opt {
            label: String::new(),
            value: Value::Null,
            kind,
            color: None,
            active: false,
            toggle: None,
        };
        let hint = |k, i, o: i64| number_hint(&k, i, &opt(o));
        assert_eq!(hint(PickerKind::Status, 3, 2).as_deref(), Some("4"));
        assert_eq!(hint(PickerKind::Priority, 0, 3).as_deref(), Some("3"));
        assert_eq!(hint(PickerKind::Assignee, 0, -1).as_deref(), Some("0"));
        assert_eq!(hint(PickerKind::Assignee, 1, -2), None);
        assert_eq!(hint(PickerKind::Estimate, 0, -1).as_deref(), Some("0"));
        assert_eq!(hint(PickerKind::Status, 9, 0), None, "no key types 10");
        assert_eq!(hint(PickerKind::Project, 0, -1), None);
    }

    #[test]
    fn relation_kinds_store_blocks_for_both_directions() {
        assert_eq!(RelKind::Blocks.stored(), RelKind::BlockedBy.stored());
        assert_eq!(RelKind::Duplicate.stored(), 2);
    }
}
