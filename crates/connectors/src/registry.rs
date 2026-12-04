//! A connector as the server holds it: its description and the abilities it has here. An
//! ability is missing when the server was not given its settings, or when the connector has no
//! such thing (the stand-in has no webhook).
//!
//! Owns: `Registered`.
//! Not allowed: deciding what is done with what a connector reads (the server's appliers).
use crate::{
    Ability, Connect, ConnectorGateway, Description, SyncSource, TokenConnect, Webhook, Write,
};
use std::sync::Arc;

#[derive(Clone)]
pub struct Registered {
    description: Description,
    pub connect: Option<Arc<dyn Connect>>,
    pub sync: Option<Arc<dyn SyncSource>>,
    pub webhook: Option<Arc<dyn Webhook>>,
    pub write: Option<Arc<dyn Write>>,
    /// Connecting with a token handed over, where the connector takes one.
    pub token: Option<Arc<dyn TokenConnect>>,
}

impl Registered {
    /// Known, but without any ability on this server: connections made before are still shown,
    /// and can be forgotten.
    pub fn bare(description: Description) -> Self {
        Self {
            description,
            connect: None,
            sync: None,
            webhook: None,
            write: None,
            token: None,
        }
    }

    /// With every ability.
    pub fn full<G: ConnectorGateway + 'static>(description: Description, gateway: Arc<G>) -> Self {
        Self {
            description,
            connect: Some(gateway.clone()),
            sync: Some(gateway.clone()),
            webhook: Some(gateway.clone()),
            write: Some(gateway),
            token: None,
        }
    }

    pub fn id(&self) -> &str {
        self.description.id.name()
    }

    /// Whether this server can connect it: it was given what it needs, to sign in or to take a
    /// token.
    pub fn configured(&self) -> bool {
        self.connect.is_some() || self.token.is_some()
    }

    pub fn has(&self, ability: Ability) -> bool {
        match ability {
            Ability::Connect => self.connect.is_some(),
            Ability::Sync => self.sync.is_some(),
            Ability::Webhook => self.webhook.is_some(),
            Ability::Write => self.write.is_some(),
        }
    }

    /// What it is, with the abilities it has here.
    pub fn description(&self) -> Description {
        let all = [
            Ability::Connect,
            Ability::Sync,
            Ability::Webhook,
            Ability::Write,
        ];
        Description {
            abilities: all.into_iter().filter(|a| self.has(*a)).collect(),
            ..self.description.clone()
        }
    }
}

impl std::fmt::Debug for Registered {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Registered")
            .field("id", &self.id())
            .field("abilities", &self.description().abilities)
            .finish()
    }
}
