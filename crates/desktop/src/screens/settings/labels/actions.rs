//! Label mutations: save, relabel issues, delete, merge. Writes go through `Tracklet::mutate`.
//!
//! Owns: `label_save`, `relabel`, `label_delete`, `label_merge`.
//! Entry points: called by the label dialogs and rows.
//! Depends on: `Tracklet::mutate`.
use super::*;
use crate::i18n;

impl Tracklet {
    /// Label save.
    pub(crate) fn save_label(&mut self, id: Option<Uuid>, color: String, cx: &mut Context<Self>) {
        let name = self.settings.name.input.read(cx).text().trim().to_string();
        if name.is_empty() {
            self.settings.error = Some(i18n::t(i18n::MAC_SETTINGS_NAME_IS_REQUIRED).into());
            cx.notify();
            return;
        }
        if name.chars().count() > MAX_NAME_LEN {
            self.settings.error = Some(i18n::fill(
                i18n::t(i18n::MAC_SETTINGS_NAME_TOO_LONG),
                "count",
                MAX_NAME_LEN,
            ));
            cx.notify();
            return;
        }
        if self
            .lookup
            .labels
            .values()
            .any(|l| Some(l.id) != id && l.name.eq_ignore_ascii_case(&name))
        {
            self.settings.error =
                Some(i18n::t(i18n::MAC_SETTINGS_A_LABEL_WITH_THIS_NAME_ALREADY).into());
            cx.notify();
            return;
        }
        let mut f = Fields::new();
        f.insert("name".into(), Value::Str(name.clone()));
        f.insert("color".into(), Value::Str(color));
        match id {
            Some(id) => self.mutate(
                vec![Op::Update {
                    model: ModelKind::Label,
                    id,
                    fields: f,
                }],
                cx,
            ),
            None => {
                let nid = self.sync.with_core(|c| c.new_id());
                let fields = Label {
                    id: nid,
                    team_id: None,
                    name: name.clone(),
                    color: match f.get("color") {
                        Some(Value::Str(c)) => c.clone(),
                        _ => hex_string(COLOR_CHOICES[0]),
                    },
                }
                .to_fields();
                self.mutate(
                    vec![Op::Insert {
                        model: ModelKind::Label,
                        id: nid,
                        fields,
                    }],
                    cx,
                );
            }
        }
        self.settings.dialog = None;
        self.settings_toast(if id.is_some() {
            i18n::t(i18n::MAC_SETTINGS_LABEL_SAVED)
        } else {
            i18n::t(i18n::MAC_SETTINGS_LABEL_CREATED)
        });
        cx.notify();
    }

    fn issues_with_label(&self, label: Uuid) -> Vec<(Uuid, Vec<Uuid>)> {
        self.sync.read(|c| {
            c.pool
                .all(ModelKind::Issue)
                .filter(|r| r.ids("label_ids").contains(&label))
                .map(|r| (r.id, r.ids("label_ids").to_vec()))
                .collect()
        })
    }

    fn relabel(&mut self, from: Uuid, to: Option<Uuid>, cx: &mut Context<Self>) {
        let mut ops: Vec<Op> = self
            .issues_with_label(from)
            .into_iter()
            .map(|(id, mut ls)| {
                ls.retain(|l| *l != from);
                if let Some(t) = to
                    && !ls.contains(&t)
                    && self
                        .sync
                        .read(|c| c.pool.get(ModelKind::Issue, id)?.id_field("team_id"))
                        .is_some_and(|team| self.lookup.label_fits(t, team))
                {
                    ls.push(t);
                }
                let mut f = Fields::new();
                f.insert("label_ids".into(), Value::Ids(ls));
                Op::Update {
                    model: ModelKind::Issue,
                    id,
                    fields: f,
                }
            })
            .collect();
        ops.push(Op::Delete {
            model: ModelKind::Label,
            id: from,
        });
        while !ops.is_empty() {
            let rest = ops.split_off(ops.len().min(CHUNK));
            let chunk = std::mem::replace(&mut ops, rest);
            self.mutate(chunk, cx);
        }
    }

    /// Label delete.
    pub(crate) fn delete_label(&mut self, id: Uuid, cx: &mut Context<Self>) {
        self.relabel(id, None, cx);
        self.settings_toast(i18n::t(i18n::MAC_SETTINGS_LABEL_DELETED));
    }

    /// Label merge.
    pub(crate) fn merge_labels(&mut self, from: Uuid, to: Uuid, cx: &mut Context<Self>) {
        self.relabel(from, Some(to), cx);
        self.settings.dialog = None;
        self.settings_toast(i18n::t(i18n::MAC_SETTINGS_LABELS_MERGED));
        cx.notify();
    }
}
