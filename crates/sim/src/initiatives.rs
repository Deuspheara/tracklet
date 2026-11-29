//! Initiative churn: devices create the same few initiatives, put projects in them (often the
//! same pair at once), take them out, delete and restore, and remove projects. Invariant: no
//! membership or update outlives its initiative or project, and each membership is the one row
//! of its pair.
//! Owns: `Sim::initiative_action`, `Sim::verify_initiatives`.
use super::*;

/// The `n`th shared initiative of a workspace: a tiny set, so devices collide often.
fn shared_id(ws: Uuid, n: u8) -> Uuid {
    Uuid::new_v5(&NS, format!("{ws}/sim-initiative/{n}").as_bytes())
}

impl Sim {
    /// One step of a client on the planning rows above projects.
    pub(super) fn initiative_action(
        &mut self,
        ci: usize,
        now: i64,
    ) -> Result<Uuid, ValidationError> {
        let user = self.clients[ci].user;
        let id = shared_id(self.world.ws, self.rng.random_range(0..3));
        let model = ModelKind::Initiative;
        let here = self.clients[ci].core.pool.get(model, id).is_some();
        if !here {
            let row = Initiative {
                id,
                name: "sim initiative".into(),
                summary: String::new(),
                description: String::new(),
                status: INITIATIVE_ACTIVE,
                owner_id: Some(user),
                target_date: None,
                color: "#fff".into(),
                created_at: now,
                archived_at: None,
            };
            let insert = Op::Insert {
                model,
                id,
                fields: row.to_fields(),
            };
            return self.clients[ci].core.mutate(vec![insert], now);
        }
        let mut projects: Vec<Uuid> = self.clients[ci]
            .core
            .pool
            .all(ModelKind::Project)
            .map(|r| r.id)
            .collect();
        projects.sort();
        let project = self.pick(&projects);
        let op = match (self.rng.random_range(0..12), project) {
            (0, _) => Op::Delete { model, id },
            (1, _) => Op::Archive { model, id },
            (2, _) => Op::Unarchive { model, id },
            (3, Some(p)) => Op::Delete {
                model: ModelKind::Project,
                id: p,
            },
            (4, _) => return Ok(self.clients[ci].core.undo(now).unwrap_or_default()),
            (5, _) => {
                let update = self.uuid();
                Op::Insert {
                    model: ModelKind::InitiativeUpdate,
                    id: update,
                    fields: InitiativeUpdate {
                        id: update,
                        initiative_id: id,
                        author_id: user,
                        health: 1,
                        body: "sim update".into(),
                        created_at: now,
                    }
                    .to_fields(),
                }
            }
            (_, Some(p)) => {
                let link = initiative_project_id(id, p);
                let model = ModelKind::InitiativeProject;
                if self.clients[ci].core.pool.get(model, link).is_some() {
                    Op::Delete { model, id: link }
                } else {
                    Op::Insert {
                        model,
                        id: link,
                        fields: InitiativeProject {
                            id: link,
                            initiative_id: id,
                            project_id: p,
                        }
                        .to_fields(),
                    }
                }
            }
            (_, None) => return Ok(Uuid::nil()),
        };
        self.clients[ci].core.mutate(vec![op], now)
    }

    /// The server's rows keep the invariants of this module.
    pub(super) fn verify_initiatives(&self, rows: &[Row]) -> Result<(), String> {
        let has =
            |model, id: Option<Uuid>| rows.iter().any(|r| r.model == model && Some(r.id) == id);
        for r in rows {
            let child = matches!(
                r.model,
                ModelKind::InitiativeProject | ModelKind::InitiativeUpdate
            );
            if !child {
                continue;
            }
            if !has(ModelKind::Initiative, r.id_field("initiative_id")) {
                return Err(format!("{} outlived its initiative", r.id));
            }
            if r.model == ModelKind::InitiativeProject {
                let (i, p) = (r.id_field("initiative_id"), r.id_field("project_id"));
                if !has(ModelKind::Project, p) {
                    return Err(format!("membership {} outlived its project", r.id));
                }
                if i.zip(p).map(|(i, p)| initiative_project_id(i, p)) != Some(r.id) {
                    return Err(format!("membership {} has a foreign id", r.id));
                }
            }
        }
        Ok(())
    }
}
