//! Tests of the settings: reading, defaults and the checks that refuse an unsafe server.
use super::*;

fn config(vars: &[(&str, &str)]) -> Config {
    Config::from_vars(|k| {
        vars.iter()
            .find(|(n, _)| *n == k)
            .map(|(_, v)| v.to_string())
    })
}

#[test]
fn dev_auth_refuses_a_network_bind() {
    for bind in ["0.0.0.0:8080", "[::]:8080", "192.168.1.10:8080", "nonsense"] {
        let c = config(&[("DEV_AUTH", "1"), ("BIND_ADDR", bind)]);
        assert!(c.validate().unwrap_err().contains("DEV_AUTH"), "{bind}");
    }
}

#[test]
fn dev_auth_is_fine_on_loopback_or_with_the_override() {
    for bind in ["127.0.0.1:8090", "[::1]:8090", "localhost:8080"] {
        let c = config(&[("DEV_AUTH", "1"), ("BIND_ADDR", bind)]);
        assert_eq!(c.validate(), Ok(()), "{bind}");
    }
    // Without BIND_ADDR a dev server listens on loopback only.
    let c = config(&[("DEV_AUTH", "1")]);
    assert_eq!(c.bind_addr, "127.0.0.1:8080");
    assert_eq!(c.validate(), Ok(()));
    let c = config(&[
        ("DEV_AUTH", "1"),
        ("BIND_ADDR", "0.0.0.0:8080"),
        ("DEV_AUTH_ALLOW_PUBLIC_BIND", "1"),
    ]);
    assert_eq!(c.validate(), Ok(()));
}

#[test]
fn a_production_server_listens_everywhere_without_dev_auth() {
    let c = config(&[("PUBLIC_URL", "https://tracklet.example")]);
    assert_eq!(c.bind_addr, "0.0.0.0:8080");
    assert!(!c.dev_auth);
    assert_eq!(c.validate(), Ok(()));
}

#[test]
fn a_production_server_needs_its_https_address() {
    for url in [
        None,
        Some("http://tracklet.example"),
        Some("tracklet.example"),
    ] {
        let vars: Vec<(&str, &str)> = url.map(|u| ("PUBLIC_URL", u)).into_iter().collect();
        let err = config(&vars).validate().unwrap_err();
        assert!(err.contains("PUBLIC_URL"), "{url:?}");
    }
    let dev = config(&[("DEV_AUTH", "1")]);
    assert_eq!(dev.validate(), Ok(()), "a development server stays on http");
}

#[test]
fn smtp_tls_follows_the_port_unless_set() {
    let tls = |vars: &[(&str, &str)]| config(vars).smtp.tls;
    assert_eq!(tls(&[]), SmtpTls::None, "local mailpit");
    assert_eq!(tls(&[("SMTP_HOST", "mailpit")]), SmtpTls::None);
    let host = ("SMTP_HOST", "smtp.example.com");
    assert_eq!(tls(&[host, ("SMTP_PORT", "587")]), SmtpTls::StartTls);
    assert_eq!(tls(&[host, ("SMTP_PORT", "465")]), SmtpTls::Implicit);
    assert_eq!(tls(&[host, ("SMTP_PORT", "25")]), SmtpTls::StartTls);
    assert_eq!(tls(&[host]), SmtpTls::StartTls);
    assert_eq!(
        tls(&[host, ("SMTP_PORT", "2525"), ("SMTP_TLS", "tls")]),
        SmtpTls::Implicit
    );
    // Credentials are never left to a guess.
    assert_eq!(tls(&[("SMTP_USERNAME", "u")]), SmtpTls::StartTls);
}

#[test]
fn smtp_credentials_must_be_complete_and_encrypted() {
    let half = config(&[("SMTP_USERNAME", "u")]);
    assert!(half.validate().unwrap_err().contains("SMTP_PASSWORD"));
    let clear = config(&[
        ("SMTP_USERNAME", "u"),
        ("SMTP_PASSWORD", "p"),
        ("SMTP_TLS", "none"),
    ]);
    assert!(clear.validate().unwrap_err().contains("unencrypted"));
    let bad = config(&[("SMTP_FROM", "not an address")]);
    assert!(bad.validate().unwrap_err().contains("SMTP_FROM"));
}

#[test]
fn the_fallback_mail_server_is_off_until_named() {
    let unnamed = config(&[("SMTP_FALLBACK_USERNAME", "u")]);
    assert!(unnamed.smtp_fallback.is_none());
    let main = ("SMTP_FROM", "Tracklet <no-reply@example.com>");
    let named = config(&[main, ("SMTP_FALLBACK_HOST", "smtp.other.test")]);
    let fallback = named.smtp_fallback.clone().unwrap();
    assert_eq!((fallback.port, fallback.tls), (587, SmtpTls::StartTls));
    assert_eq!(fallback.from, main.1);
    let half = config(&[
        ("SMTP_FALLBACK_HOST", "smtp.other.test"),
        ("SMTP_FALLBACK_USERNAME", "u"),
    ]);
    assert!(
        half.validate()
            .unwrap_err()
            .contains("SMTP_FALLBACK_PASSWORD")
    );
}

#[test]
fn the_webhook_key_must_be_long_and_its_listener_its_own() {
    let short = config(&[("SECRET_KEY", "short")]);
    assert!(short.validate().unwrap_err().contains("SECRET_KEY"));
    let long = "k".repeat(MIN_SECRET_KEY);
    let dev = config(&[
        ("DEV_AUTH", "1"),
        ("SECRET_KEY", &long),
        ("WEBHOOK_BIND_ADDR", "0.0.0.0:8091"),
        ("WEBHOOK_PUBLIC_URL", "https://hooks.example.com/"),
    ]);
    assert_eq!(dev.validate(), Ok(()), "only webhooks listen publicly");
    assert_eq!(
        dev.webhook_public_url.as_deref(),
        Some("https://hooks.example.com")
    );
    let same = config(&[("DEV_AUTH", "1"), ("WEBHOOK_BIND_ADDR", "127.0.0.1:8080")]);
    assert!(same.validate().unwrap_err().contains("WEBHOOK_BIND_ADDR"));
}

#[test]
fn signup_list_is_normalised() {
    let c = config(&[("SIGNUP_ALLOWED", " Ada@Example.com, @acme.test ;")]);
    assert_eq!(c.signup_allowed, ["ada@example.com", "@acme.test"]);
}

#[test]
fn review_sign_in_is_off_unless_wholly_set_and_its_code_is_not_plain() {
    let with = |code: Option<&'static str>, workspace: Option<&'static str>| {
        Config::from_vars(move |k| match k {
            "REVIEW_EMAIL" => Some(" Review@Example.test ".into()),
            "REVIEW_CODE" => code.map(Into::into),
            "REVIEW_WORKSPACE" => workspace.map(Into::into),
            _ => None,
        })
    };
    assert!(Config::from_vars(|_| None).review.is_none());
    let review = with(Some("481920"), Some("demo")).review.unwrap();
    assert_eq!(review.email, "review@example.test");
    assert!(!format!("{review:?}").contains("481920"));
    assert_eq!(review.check(), Ok(()));
    assert!(with(Some("481920"), None).validate().is_err());
    assert!(with(None, Some("demo")).validate().is_err());
    for code in ["000000", "123456", "654321", "48192", "4819200", "48192a"] {
        let refused = with(Some(code), Some("demo")).validate();
        assert!(refused.is_err(), "{code}");
    }
}

#[test]
fn the_web_dsn_gives_its_envelope_address() {
    let dsn = WebDsn::parse("https://abc123@o42.ingest.de.sentry.io/4507").unwrap();
    assert_eq!(
        dsn.envelope_url,
        "https://o42.ingest.de.sentry.io/api/4507/envelope/?sentry_key=abc123&sentry_version=7"
    );
    let local = WebDsn::parse("http://k@127.0.0.1:9000/sentry/7/").unwrap();
    assert_eq!(
        local.envelope_url,
        "http://127.0.0.1:9000/sentry/api/7/envelope/?sentry_key=k&sentry_version=7"
    );
    for bad in [
        "o42.ingest.sentry.io/4507",
        "https://o42.ingest.sentry.io/4507",
        "https://k@o42.ingest.sentry.io/",
        "https://k@o42.ingest.sentry.io/web",
        "ftp://k@host/1",
    ] {
        assert!(WebDsn::parse(bad).is_err(), "{bad}");
    }
    let refused = config(&[("SENTRY_WEB_DSN", "nonsense")]).validate();
    assert!(refused.is_err());
    let on = config(&[("SENTRY_WEB_DSN", "https://k@host/1")]);
    assert!(on.web_dsn.is_some());
    assert_eq!(on.sentry_environment, "production");
}
