//! Member mutations: change role, remove, export CSV.
//!
//! Owns: `member_set_role`, `member_remove`, `members_export`.
//! Entry points: called by the members table rows.
//! Depends on: `Tracklet::mutate`.
use super::*;
use crate::i18n;

impl Tracklet {
    /// Member set role.
    pub(crate) fn set_member_role(
        &mut self,
        user: Uuid,
        membership: Option<Uuid>,
        role: i64,
        cx: &mut Context<Self>,
    ) {
        let op = match membership {
            Some(id) => {
                let mut f = Fields::new();
                f.insert("role".into(), Value::Int(role));
                Op::Update {
                    model: ModelKind::Membership,
                    id,
                    fields: f,
                }
            }
            None => {
                let id = self.sync.with_core(|c| c.new_id());
                Op::Insert {
                    model: ModelKind::Membership,
                    id,
                    fields: Membership {
                        id,
                        user_id: user,
                        team_id: None,
                        role,
                    }
                    .to_fields(),
                }
            }
        };
        self.mutate(vec![op], cx);
        self.settings_toast(i18n::fill(
            &i18n::fill(
                i18n::t(i18n::MAC_SETTINGS_IS_NOW),
                "name",
                self.lookup.user_name(user),
            ),
            "role",
            role_label(role).to_lowercase(),
        ));
    }

    /// Member remove.
    pub(crate) fn remove_member(&mut self, user: Uuid, cx: &mut Context<Self>) {
        let ids: Vec<Uuid> = self.sync.read(|c| {
            c.pool
                .by_index(ModelKind::Membership, "user_id", user)
                .map(|r| r.id)
                .collect()
        });
        let ops = ids
            .into_iter()
            .map(|id| Op::Delete {
                model: ModelKind::Membership,
                id,
            })
            .collect::<Vec<_>>();
        if !ops.is_empty() {
            self.mutate(ops, cx);
            self.settings_toast(i18n::t(i18n::MAC_SETTINGS_MEMBER_REMOVED));
        }
    }

    /// Members export.
    pub(crate) fn export_members(&mut self, cx: &mut Context<Self>) {
        let mut out = String::from("name,email,role,joined\n");
        let rows = self.member_rows();
        for m in &rows {
            out.push_str(&format!(
                "\"{}\",{},{},{}\n",
                m.name.replace('"', "\"\""),
                m.email,
                role_name(m.role),
                fmt_day(m.joined / 86_400_000)
            ));
        }
        let dir = crate::services::paths::download_dir();
        let path = dir.join("tracklet-members.csv");
        #[cfg(target_family = "wasm")]
        let (written, path) = (
            crate::platform::download("tracklet-members.csv", "text/csv", out.as_bytes()),
            std::path::PathBuf::from("tracklet-members.csv"),
        );
        #[cfg(not(target_family = "wasm"))]
        let written = std::fs::write(&path, out);
        match written {
            Ok(()) => self.settings_toast(i18n::fill(
                &i18n::fill(i18n::t(i18n::MAC_SETTINGS_EXPORTED), "count", rows.len()),
                "path",
                path.display(),
            )),
            Err(e) => self.settings_toast(i18n::fill(
                i18n::t(i18n::MAC_SETTINGS_EXPORT_FAILED),
                "error",
                e,
            )),
        }
        cx.notify();
    }
}
