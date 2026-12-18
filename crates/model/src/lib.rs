//! Pure domain model: entities, metadata, validation, schema hash. No IO.
pub mod avatar;
pub mod checkpoint;
pub mod compat;
pub mod csv;
pub mod cycle_plan;
pub mod embed;
pub mod entities;
pub mod flowchart;
pub mod fracindex;
pub mod git;
pub mod initiative;
pub mod link_preview;
pub mod markdown;
pub mod meta;
pub mod reaction;
pub mod recurrence;
pub mod richtext;
pub mod row;
pub mod template;
pub mod text_diff;
pub mod validate;
pub mod value;
pub mod workspace;

pub use avatar::*;
pub use checkpoint::*;
pub use compat::*;
pub use entities::*;
pub use git::*;
pub use initiative::*;
pub use meta::*;
pub use reaction::*;
pub use recurrence::{
    MAX_EVERY, RECUR_DAY, RECUR_MONTH, RECUR_WEEK, RECUR_YEAR, cadence_label, civil_date, iso_day,
    month_start, next_occurrence,
};
pub use row::*;
pub use template::*;
pub use uuid::Uuid;
pub use validate::*;
pub use value::*;
pub use workspace::*;

#[cfg(test)]
mod tests;
