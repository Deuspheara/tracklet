//! The token vault's keys (`TOKEN_VAULT_KEYS_FILE`, `TOKEN_VAULT_KEYS`).
//!
//! Owns: reading the keys and saying why they could not be read. Must not: use them.

/// The vault's keys: from the file `TOKEN_VAULT_KEYS_FILE` names, else `TOKEN_VAULT_KEYS`.
pub(super) fn vault_keys(
    var: &impl Fn(&str) -> Option<String>,
) -> (Option<crate::vault::VaultKeys>, Option<String>) {
    let text = match var("TOKEN_VAULT_KEYS_FILE") {
        Some(path) => match std::fs::read_to_string(&path) {
            Ok(text) => Some(text),
            Err(_) => return (None, Some("TOKEN_VAULT_KEYS_FILE cannot be read".into())),
        },
        None => var("TOKEN_VAULT_KEYS"),
    };
    match text.map(|t| crate::vault::VaultKeys::parse(&t)) {
        None => (None, None),
        Some(Ok(keys)) => (Some(keys), None),
        Some(Err(why)) => (None, Some(format!("TOKEN_VAULT_KEYS: {why}"))),
    }
}
