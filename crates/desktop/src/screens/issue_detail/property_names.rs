//! What a screen reader calls a row of the issue's properties.
use crate::i18n;

/// `label` names the row in code and stays English.
pub(super) fn property_name(label: &str) -> &'static str {
    i18n::t(match label {
        "Status" => i18n::MAC_ONBOARDING_PROP_STATUS,
        "Priority" => i18n::MAC_ONBOARDING_PROP_PRIORITY,
        "Assignee" => i18n::MAC_ONBOARDING_PROP_ASSIGNEE,
        "Delegate" => i18n::MAC_ONBOARDING_PROP_DELEGATE,
        "Labels" => i18n::MAC_ONBOARDING_PROP_LABELS,
        "Project" => i18n::MAC_ONBOARDING_PROP_PROJECT,
        "Cycle" => i18n::MAC_ONBOARDING_PROP_CYCLE,
        "Milestone" => i18n::MAC_ONBOARDING_PROP_MILESTONE,
        "Estimate" => i18n::MAC_ONBOARDING_PROP_ESTIMATE,
        "Parent" => i18n::MAC_ONBOARDING_PROP_PARENT,
        "Team" => i18n::MAC_ONBOARDING_PROP_TEAM,
        _ => i18n::MAC_ONBOARDING_PROP_DUE,
    })
}
