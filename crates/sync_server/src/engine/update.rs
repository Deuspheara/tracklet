//! `Op::Update`, `Op::LoroUpdate`, `Op::Archive`, `Op::Unarchive`.
//!
//! Owns: `update`, `loro`, `archive`.
//! Must not: write before `authz::can_write` has passed.
use super::*;

impl Work<'_> {
    pub(super) async fn update(
        &mut self,
        model: ModelKind,
        id: Uuid,
        fields: &Fields,
    ) -> Result<(), Reject> {
        let Some(old) = self.tx.get(model, id).await? else {
            return Ok(());
        }; // delete wins
        validate_fields(model, fields, false)?;
        let mut diff = Fields::new();
        for (k, v) in fields {
            let fm = meta(model)
                .field(k)
                .ok_or_else(|| Reject::Msg(format!("unknown field {k}")))?;
            if fm.ty == FieldType::Loro {
                return rej("rich-text fields change through LoroUpdate");
            }
            if old.fields.get(k) != Some(v) {
                if never_changes(model, k) {
                    return rej(format!("`{k}` is immutable"));
                }
                diff.insert(k.clone(), v.clone());
            }
        }
        if diff.is_empty() {
            return Ok(());
        }
        let mut new = old.clone();
        new.fields.extend(diff.clone());
        self.check_refs(model, &new.fields, Some(&old), Some(&diff))
            .await?;
        self.check_template(model, &new.fields).await?;
        let g_old = old.groups.clone();
        let g_new = groups_for(model, self.ws, id, &new.fields);
        new.groups = g_new.clone();
        authz::can_write(
            self.p,
            Kind::Update,
            model,
            Some(&old),
            Some(&new),
            &g_old,
            &g_new,
        )?;
        // The apps delete an initiative by archiving it.
        if model == ModelKind::Initiative && diff.get("archived_at").is_some_and(|v| !v.is_null()) {
            self.may_delete(&old).await?;
        }
        if model == ModelKind::Membership
            && let Some(u) = old.id_field("user_id")
        {
            self.touch_user(u).await?;
            // Made a guest: the agents they added cannot keep writing.
            if old.id_field("team_id").is_none() && new.int("role") < ROLE_MEMBER {
                self.limit_agents(&old).await?;
            } else if old.id_field("team_id").is_none() && new.int("role") < old.int("role") {
                self.cap_agents(u, new.int("role")).await?;
            }
        }
        self.tx.put(new.clone()).await?;
        if g_old == g_new {
            self.draft(model, id, Action::Update, diff.clone(), g_new, vec![]);
        } else {
            // The row changes audience (a view was shared or unshared): the old one drops it
            // without learning the new values, the new one receives the whole row.
            self.draft(model, id, Action::Delete, Fields::new(), g_old, vec![]);
            self.draft(model, id, Action::Insert, new.fields.clone(), g_new, vec![]);
        }
        self.note_update(&new, &diff).await?;
        self.mirror_written(&new).await?;
        if model == ModelKind::Document && diff.contains_key("title") {
            self.note_document(id, &[]).await?;
        }
        if model == ModelKind::Issue && diff.contains_key("state_id") {
            self.join_current_cycle(id).await?;
        }
        if model == ModelKind::Issue {
            for (k, v) in &diff {
                if HISTORY_FIELDS.contains(&k.as_str()) {
                    self.history(&new, k, old.fields.get(k), Some(v)).await?;
                }
            }
            if let Some(Value::Id(a)) = diff.get("assignee_id") {
                self.notify(*a, NOTIF_ASSIGNED, Some(id)).await?;
            }
            if diff.contains_key("state_id") {
                self.leave_triage(id).await?;
                for u in self.audience(&new).await? {
                    self.notify(u, NOTIF_STATUS, Some(id)).await?;
                }
            }
        }
        Ok(())
    }

    pub(super) async fn loro(
        &mut self,
        model: ModelKind,
        id: Uuid,
        field: &str,
        update: &[u8],
    ) -> Result<(), Reject> {
        let fm = meta(model)
            .field(field)
            .ok_or_else(|| Reject::Msg(format!("unknown field {field}")))?;
        if fm.ty != FieldType::Loro {
            return rej(format!("`{field}` is not a rich-text field"));
        }
        if update.len() > MAX_RICH_BYTES {
            return rej("rich text update too large");
        }
        let Some(old) = self.tx.get(model, id).await? else {
            return self.edit_buried(model, id, field, update).await;
        };
        authz::can_write(
            self.p,
            Kind::Update,
            model,
            Some(&old),
            Some(&old),
            &old.groups,
            &old.groups,
        )?;
        let cur = match old.fields.get(field) {
            Some(Value::Bytes(b)) => b.clone(),
            _ => vec![],
        };
        let merged = richtext::merge(&cur, update);
        if merged.len() > MAX_RICH_BYTES {
            return rej("rich text too large");
        }
        let mentioned = richtext::new_mentions(&cur, &merged);
        let mut new = old.clone();
        new.fields.insert(field.to_string(), Value::Bytes(merged));
        self.tx.put(new.clone()).await?;
        if model == ModelKind::Issue && field == "description" {
            self.note_description(&new, &cur).await?;
        }
        let issue = match model {
            ModelKind::Issue => Some(id),
            ModelKind::Comment => old.id_field("issue_id"),
            _ => None,
        };
        self.notify_mentions(&mentioned, issue).await?;
        self.note_text(issue).await?;
        if model == ModelKind::Document {
            self.note_document(id, &mentioned).await?;
        }
        let mut data = Fields::new();
        data.insert(field.to_string(), Value::Bytes(update.to_vec()));
        self.draft(model, id, Action::Update, data, old.groups.clone(), vec![]);
        Ok(())
    }

    pub(super) async fn archive(
        &mut self,
        model: ModelKind,
        id: Uuid,
        archive: bool,
    ) -> Result<(), Reject> {
        if meta(model).field("archived_at").is_none() {
            return rej(format!("{} cannot be archived", model.name()));
        }
        let Some(old) = self.tx.get(model, id).await? else {
            return Ok(());
        };
        authz::can_write(
            self.p,
            Kind::Update,
            model,
            Some(&old),
            Some(&old),
            &old.groups,
            &old.groups,
        )?;
        if model == ModelKind::Initiative && archive {
            self.may_delete(&old).await?;
        }
        let v = if archive {
            Value::Int(self.ts)
        } else {
            Value::Null
        };
        if old
            .fields
            .get("archived_at")
            .is_some_and(|c| c.is_null() != archive)
        {
            return Ok(()); // already in the requested state
        }
        let mut new = old.clone();
        new.fields.insert("archived_at".into(), v.clone());
        self.tx.put(new).await?;
        if model == ModelKind::Issue {
            self.touch_issue(id, false).await?;
        }
        let mut data = Fields::new();
        data.insert("archived_at".into(), v);
        self.draft(
            model,
            id,
            if archive {
                Action::Archive
            } else {
                Action::Unarchive
            },
            data,
            old.groups.clone(),
            vec![],
        );
        Ok(())
    }
}
