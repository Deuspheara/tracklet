//! Every integration test of `sync_server` in one binary: one link instead of 31, and nextest
//! still runs each test in a process of its own. Add a file here and a `mod` line below.
#[macro_use]
mod common;

mod activity;
mod automations;
mod cycle_add;
mod cycle_archive;
mod cycle_preview;
mod dashboards;
mod description_versions;
mod documents;
mod duplicates;
mod expect;
mod external_links;
mod favorite;
mod git_links;
mod initiative_plans;
mod initiatives;
mod isolation;
mod issue_workspaces;
mod label_names;
mod last_owner;
mod moves;
mod pg;
mod pipeline;
mod project_plans;
mod reactions;
mod recurring;
mod reminders;
mod repair;
mod restore_pg;
mod roles;
mod sub_teams;
mod team_estimate;
mod templates;
mod triage;
mod wave_d;
