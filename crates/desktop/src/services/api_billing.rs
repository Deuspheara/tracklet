//! The person's plan, credits and storage (`GET /me/billing`).
//! Read only: paying happens on the web app's pages.
//!
//! Owns: `Billing`, `ApiClient::billing`.
//! Not allowed: rendering, or wording what is shown; anything that pays.
use crate::api_client::ApiClient;
use crate::i18n;
use reqwest::Method;
use serde_json::Value;
use std::future::Future;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Billing {
    /// Off: the server limits nothing, and the other fields say nothing.
    pub enabled: bool,
    pub plan: bool,
    /// A workspace's seat gives the plan.
    pub seat: bool,
    pub credits_left: i64,
    pub monthly_credits: i64,
    pub storage_used_bytes: i64,
    /// `None`: no limit.
    pub storage_limit_bytes: Option<i64>,
}

fn parse(v: &Value) -> Option<Billing> {
    let enabled = v["enabled"].as_bool()?;
    if !enabled {
        return Some(Billing::default());
    }
    Some(Billing {
        enabled,
        plan: v["plan"].as_bool()?,
        seat: v["seat"].as_bool().unwrap_or(false),
        credits_left: v["credits_left"].as_i64()?,
        monthly_credits: v["monthly_credits"].as_i64()?,
        storage_used_bytes: v["storage_used_bytes"].as_i64()?,
        storage_limit_bytes: v["storage_limit_bytes"].as_i64(),
    })
}

impl ApiClient {
    /// `GET /me/billing`. `Ok(None)`: an older server, which has no such address.
    pub fn billing(&self) -> impl Future<Output = Result<Option<Billing>, String>> + use<> {
        let me = self.clone();
        async move {
            let path = "/me/billing".to_string();
            let Some(j) = me.call_if_known(Method::GET, path).await? else {
                return Ok(None);
            };
            parse(&j)
                .map(Some)
                .ok_or_else(|| i18n::t(i18n::MAC_SERVICES_UNEXPECTED_ANSWER).into())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn reads_the_status_and_nothing_of_a_server_that_does_not_bill() {
        let j = json!({
            "enabled": true, "plan": true, "seat": false, "credits_left": 10,
            "monthly_credits": 400, "storage_used_bytes": 5, "storage_limit_bytes": null,
        });
        let billing = parse(&j).unwrap();
        assert_eq!((billing.credits_left, billing.monthly_credits), (10, 400));
        assert_eq!(billing.storage_limit_bytes, None);
        assert_eq!(parse(&json!({"enabled": false})), Some(Billing::default()));
        assert_eq!(parse(&json!({})), None);
    }
}
