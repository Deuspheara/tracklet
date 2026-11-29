//! Signed tokens that say who is sending: ES256 for Apple, RS256 for Google, from the keys the
//! server was given. Owns: `Key`, `signed`.
use anyhow::{Context, anyhow};
use aws_lc_rs::rand::SystemRandom;
use aws_lc_rs::signature::{
    ECDSA_P256_SHA256_FIXED_SIGNING, EcdsaKeyPair, RSA_PKCS1_SHA256, RsaKeyPair,
};
use base64::Engine;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use serde_json::Value;

pub enum Key {
    Es256(EcdsaKeyPair),
    Rs256(RsaKeyPair),
}

/// The bytes between the lines of a PEM `PRIVATE KEY`.
fn pkcs8(pem: &str) -> anyhow::Result<Vec<u8>> {
    let body: String = pem
        .lines()
        .map(str::trim)
        .skip_while(|l| !l.starts_with("-----BEGIN"))
        .skip(1)
        .take_while(|l| !l.starts_with("-----END"))
        .collect();
    if body.is_empty() {
        return Err(anyhow!("no PEM private key"));
    }
    STANDARD.decode(body).context("the key is not base64")
}

impl Key {
    pub fn es256(pem: &str) -> anyhow::Result<Key> {
        EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, &pkcs8(pem)?)
            .map(Key::Es256)
            .map_err(|e| anyhow!("not a P-256 key: {e}"))
    }

    pub fn rs256(pem: &str) -> anyhow::Result<Key> {
        RsaKeyPair::from_pkcs8(&pkcs8(pem)?)
            .map(Key::Rs256)
            .map_err(|e| anyhow!("not an RSA key: {e}"))
    }

    fn sign(&self, message: &[u8]) -> anyhow::Result<Vec<u8>> {
        let random = SystemRandom::new();
        match self {
            Key::Es256(key) => Ok(key
                .sign(&random, message)
                .map_err(|_| anyhow!("signing failed"))?
                .as_ref()
                .to_vec()),
            Key::Rs256(key) => {
                let mut signature = vec![0; key.public_modulus_len()];
                key.sign(&RSA_PKCS1_SHA256, &random, message, &mut signature)
                    .map_err(|_| anyhow!("signing failed"))?;
                Ok(signature)
            }
        }
    }
}

/// `header` and `claims`, signed with `key`.
pub fn signed(key: &Key, header: &Value, claims: &Value) -> anyhow::Result<String> {
    let part = |v: &Value| URL_SAFE_NO_PAD.encode(v.to_string());
    let message = format!("{}.{}", part(header), part(claims));
    let signature = URL_SAFE_NO_PAD.encode(key.sign(message.as_bytes())?);
    Ok(format!("{message}.{signature}"))
}

/// Keys made for a test, as the files Apple and Google hand out would be.
#[cfg(test)]
pub mod testing {
    use super::*;
    use aws_lc_rs::encoding::AsDer;
    use aws_lc_rs::rsa::KeySize;
    use aws_lc_rs::signature::{
        ECDSA_P256_SHA256_FIXED, KeyPair, RSA_PKCS1_2048_8192_SHA256, UnparsedPublicKey,
    };

    fn pem(der: &[u8]) -> String {
        let body = STANDARD.encode(der);
        let lines: Vec<&str> = body
            .as_bytes()
            .chunks(64)
            .map(|c| std::str::from_utf8(c).unwrap())
            .collect();
        format!(
            "-----BEGIN PRIVATE KEY-----\n{}\n-----END PRIVATE KEY-----\n",
            lines.join("\n")
        )
    }

    /// A key file and the public half of it.
    pub fn es256() -> (String, Vec<u8>) {
        let random = SystemRandom::new();
        let der = EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, &random).unwrap();
        let key = EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, der.as_ref()).unwrap();
        (pem(der.as_ref()), key.public_key().as_ref().to_vec())
    }

    pub fn rs256() -> (String, Vec<u8>) {
        let key = RsaKeyPair::generate(KeySize::Rsa2048).unwrap();
        let der = key.as_der().unwrap();
        (pem(der.as_ref()), key.public_key().as_ref().to_vec())
    }

    /// The claims of `token`, whose signature `public` must verify.
    pub fn verified(token: &str, public: &[u8], rsa: bool) -> Value {
        let (message, signature) = token.rsplit_once('.').unwrap();
        let signature = URL_SAFE_NO_PAD.decode(signature).unwrap();
        let ok = if rsa {
            UnparsedPublicKey::new(&RSA_PKCS1_2048_8192_SHA256, public)
                .verify(message.as_bytes(), &signature)
        } else {
            UnparsedPublicKey::new(&ECDSA_P256_SHA256_FIXED, public)
                .verify(message.as_bytes(), &signature)
        };
        ok.expect("the signature verifies");
        let claims = message.split_once('.').unwrap().1;
        serde_json::from_slice(&URL_SAFE_NO_PAD.decode(claims).unwrap()).unwrap()
    }
}
