//! "Start an agent on this issue": which tool, in which folder, with what it is told.
//! Owns: `Tracklet::{agent_tools, default_agent, start_agent, agent_brief, launch_agent}`.
//! Entry points: the button beside the identifier, `⌘⌥.`, `W O`, the command menu.
//! Depends on: `services::agent` (prompt, script, terminal), `Prefs::agents`.
//! Not allowed: rendering.
use crate::api_client::{ApiClient, rt};
use crate::app::Tracklet;
use crate::i18n;
use crate::services::agent::{self, Brief, Linked, Tool};
use gpui::{AppContext as _, Context, PathPromptOptions, Window};
use model::*;
use std::path::PathBuf;
use uuid::Uuid;
use web_time::Instant;

impl Tracklet {
    /// The tools switched on in preferences.
    pub(crate) fn agent_tools(&self) -> Vec<Tool> {
        let prefs = &self.settings.prefs.agents;
        Tool::ALL
            .into_iter()
            .filter(|t| match t {
                Tool::Claude => prefs.claude,
                Tool::Codex => prefs.codex,
            })
            .collect()
    }

    /// The tool `⌘⌥.` starts: the last one used, else the first one on.
    pub(crate) fn default_agent(&self) -> Option<Tool> {
        let tools = self.agent_tools();
        Tool::from_command(&self.settings.prefs.agents.last)
            .filter(|t| tools.contains(t))
            .or_else(|| tools.first().copied())
    }

    /// Start `tool` (or the default one) on the issue in front of the user, asking for the team's
    /// folder first when none is chosen.
    pub(crate) fn start_agent(
        &mut self,
        tool: Option<Tool>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(issue) = self.context_issue() else {
            return;
        };
        let Some(tool) = tool.or_else(|| self.default_agent()) else {
            self.say(i18n::t(i18n::MAC_AGENT_NO_CODING_AGENT), cx);
            return;
        };
        let Some(team) = self.sync.read(|c| {
            c.pool
                .get(ModelKind::Issue, issue)
                .and_then(|r| r.id_field("team_id"))
        }) else {
            return;
        };
        let folder = self.settings.prefs.agents.folders.get(&team.to_string());
        match folder.map(PathBuf::from).filter(|p| p.is_dir()) {
            Some(folder) => self.launch_agent(issue, tool, folder, cx),
            None => self.choose_agent_folder(team, Some((issue, tool)), cx),
        }
    }

    /// Ask for the repository folder of `team`, then start `then` in it.
    pub(crate) fn choose_agent_folder(
        &mut self,
        team: Uuid,
        then: Option<(Uuid, Tool)>,
        cx: &mut Context<Self>,
    ) {
        let name = self
            .lookup
            .team(team)
            .map_or(i18n::t(i18n::MAC_AGENT_THIS_TEAM), |t| &t.name);
        let asked = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some(i18n::fill(i18n::t(i18n::MAC_AGENT_CHOOSE_FOLDER), "team", name).into()),
        });
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(paths))) = asked.await else {
                return;
            };
            let Some(folder) = paths.into_iter().next() else {
                return;
            };
            this.update(cx, |this, cx| {
                this.set_agent_folder(team, folder.clone(), cx);
                if let Some((issue, tool)) = then {
                    this.launch_agent(issue, tool, folder, cx);
                }
            })
            .ok();
        })
        .detach();
    }

    pub(crate) fn set_agent_folder(&mut self, team: Uuid, folder: PathBuf, cx: &mut Context<Self>) {
        let path = folder.to_string_lossy().into_owned();
        self.settings_set_pref(
            |p| {
                p.agents.folders.insert(team.to_string(), path);
            },
            cx,
        );
    }

    /// What the agent is told about `issue`, from what this device holds.
    pub(crate) fn agent_brief(&self, issue: Uuid) -> Option<Brief> {
        let l = &self.lookup;
        let relations = self.relations_of(issue);
        self.sync.read(|c| {
            let r = c.pool.get(ModelKind::Issue, issue)?;
            let text = |row: &Row, field: &str| match row.get(field) {
                Some(Value::Bytes(b)) => model::markdown::markdown_of(b),
                _ => String::new(),
            };
            let linked = |relation: &str, id: Uuid| {
                let other = crate::data::live_issue(&c.pool, id)?;
                Some(Linked {
                    relation: relation.to_string(),
                    ident: l.identifier(other),
                    title: other.str("title").to_string(),
                })
            };
            let mut links: Vec<Linked> = r
                .id_field("parent_id")
                .and_then(|p| linked("Parent", p))
                .into_iter()
                .collect();
            let mut subs: Vec<&Row> = c
                .pool
                .by_index(ModelKind::Issue, "parent_id", issue)
                .collect();
            subs.sort_by_key(|s| (s.str("sort_key").to_string(), s.id));
            links.extend(subs.iter().filter_map(|s| linked("Sub-issue", s.id)));
            links.extend(
                relations
                    .iter()
                    .filter_map(|(_, kind, other)| linked(kind.label(), *other)),
            );
            let mut comments: Vec<&Row> = c
                .pool
                .by_index(ModelKind::Comment, "issue_id", issue)
                .collect();
            comments.sort_by_key(|x| (x.int("created_at"), x.id));
            let mut files: Vec<&Row> = c
                .pool
                .by_index(ModelKind::Attachment, "issue_id", issue)
                .collect();
            files.sort_by_key(|x| (x.int("created_at"), x.id));
            Some(Brief {
                ident: l.identifier(r),
                title: r.str("title").to_string(),
                status: r
                    .id_field("state_id")
                    .and_then(|s| l.states.get(&s))
                    .map_or_else(String::new, |s| s.name.clone()),
                description: text(r, "description"),
                comments: comments
                    .iter()
                    .map(|x| {
                        let who = x.id_field("author_id").unwrap_or_default();
                        (l.user_name(who), text(x, "body"))
                    })
                    .collect(),
                linked: links,
                files: files
                    .iter()
                    .map(|x| (x.str("filename").to_string(), None))
                    .collect(),
            })
        })
    }

    /// Write the prompt (with local copies of the files) and open the tool in the terminal.
    pub(crate) fn launch_agent(
        &mut self,
        issue: Uuid,
        tool: Tool,
        folder: PathBuf,
        cx: &mut Context<Self>,
    ) {
        let open = self.detail.as_ref().is_some_and(|d| d.id == issue);
        self.sync.want(ModelKind::Comment, "issue_id", issue);
        self.sync.want(ModelKind::Attachment, "issue_id", issue);
        self.settings_set_pref(|p| p.agents.last = tool.command().into(), cx);
        cx.spawn(async move |this, cx| {
            if !open {
                cx.background_executor().timer(ui::motion::LOAD_WAIT).await;
            }
            let Ok(Some((brief, files, api, instructions))) = this.update(cx, |this, _| {
                let brief = this.agent_brief(issue)?;
                let files: Vec<(Uuid, String)> = this.sync.read(|c| {
                    c.pool
                        .by_index(ModelKind::Attachment, "issue_id", issue)
                        .map(|r| (r.id, r.str("filename").to_string()))
                        .collect()
                });
                let api = ApiClient::from_sync(&this.sync);
                let instructions = this.settings.prefs.agents.instructions.clone();
                Some((brief, files, api, instructions))
            }) else {
                return;
            };
            let Some(dir) = crate::services::paths::cache_root()
                .map(|d| d.join("agent").join(issue.to_string()))
            else {
                return;
            };
            let written = write_session(dir, tool, folder, brief, files, api, instructions);
            let written = cx.background_spawn(written).await;
            this.update(cx, |this, cx| {
                let said = match written.and_then(|script| {
                    agent::open_in_terminal(&script)?;
                    Ok(script)
                }) {
                    Ok(script) => {
                        this.agent_started = Some(script);
                        let ident = this.identifier_of(issue);
                        i18n::fill(
                            &i18n::fill(i18n::t(i18n::MAC_AGENT_STARTED), "tool", tool.name()),
                            "issue",
                            ident,
                        )
                    }
                    Err(e) => i18n::fill(
                        &i18n::fill(i18n::t(i18n::MAC_AGENT_START_FAILED), "tool", tool.name()),
                        "error",
                        e,
                    ),
                };
                this.say(said, cx);
            })
            .ok();
        })
        .detach();
    }

    fn say(&mut self, what: impl Into<String>, cx: &mut Context<Self>) {
        self.toasts.push((what.into(), Instant::now()));
        cx.notify();
    }
}

/// Download the files (those that cannot be are only named), then write the prompt and script.
async fn write_session(
    dir: PathBuf,
    tool: Tool,
    folder: PathBuf,
    mut brief: Brief,
    files: Vec<(Uuid, String)>,
    api: ApiClient,
    instructions: String,
) -> Result<PathBuf, String> {
    let copies = dir.join("files");
    for (n, (id, name)) in files.into_iter().enumerate() {
        if crate::services::paths::sandboxed() {
            break;
        }
        let fetch = crate::services::attach::fetch_image(api.clone(), id);
        let Ok(Ok(bytes)) = rt().spawn(fetch).await else {
            continue;
        };
        if let Some(path) = keep_copy(&copies, n, &name, &bytes) {
            for file in brief.files.iter_mut().filter(|f| f.0 == name) {
                if file.1.is_none() {
                    file.1 = Some(path.clone());
                    break;
                }
            }
        }
    }
    let text = agent::prompt(&brief, &instructions);
    agent::prepare(&dir, tool, &folder, &text).map_err(|e| e.to_string())
}

/// A copy of an attachment for the session, marked as downloaded like any other. The name came
/// from the tracker.
#[cfg(not(target_family = "wasm"))]
fn keep_copy(dir: &std::path::Path, n: usize, name: &str, bytes: &[u8]) -> Option<PathBuf> {
    let safe = crate::services::attach::safe_file_name(name);
    let saved = crate::services::attach::save_download(dir, &format!("{n}-{safe}"), bytes);
    saved.ok().map(|(path, _)| path)
}

/// A browser has no folder to start a session in.
#[cfg(target_family = "wasm")]
fn keep_copy(_: &std::path::Path, _: usize, _: &str, _: &[u8]) -> Option<PathBuf> {
    None
}
