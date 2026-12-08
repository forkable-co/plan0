//! Outbound email, configurable per instance and per tenant.
//!
//! - **Transport** is an instance concern (the self-host admin): `EMAIL_BACKEND`
//!   picks `log` (default — prints, sends nothing, so the app boots with no
//!   config), `smtp` (a real `SMTP_URL`), or `memory` (tests capture messages).
//! - **Sender identity** has an instance default (`EMAIL_FROM`, `APP_NAME`,
//!   `APP_BASE_URL`) and per-tenant overrides (display name, reply-to) stored in
//!   the `tenants` table and applied by callers.
//!
//! Defaults point at forkable.co but are all env-driven, so an open-source
//! deployment is generic by changing env — nothing here is hard-coded to us.

use std::sync::{Arc, Mutex};

use anyhow::Context;
use lettre::message::{Mailbox, header::ContentType};
use lettre::transport::smtp::AsyncSmtpTransport;
use lettre::{AsyncTransport, Message, Tokio1Executor};

/// Instance-wide sender defaults.
#[derive(Clone)]
pub struct EmailConfig {
    /// Product name, used in subjects/bodies. Env `APP_NAME` (default "plan0").
    pub app_name: String,
    /// Default sender. Env `EMAIL_FROM` (default `plan0 <noreply@forkable.co>`).
    pub from: Mailbox,
    /// Base URL for links in emails. Env `APP_BASE_URL`.
    pub base_url: String,
}

impl EmailConfig {
    pub fn from_env() -> anyhow::Result<Self> {
        let app_name = std::env::var("APP_NAME").unwrap_or_else(|_| "plan0".into());
        let from_raw =
            std::env::var("EMAIL_FROM").unwrap_or_else(|_| "plan0 <noreply@forkable.co>".into());
        let from = from_raw
            .parse::<Mailbox>()
            .with_context(|| format!("EMAIL_FROM is not a valid mailbox: {from_raw:?}"))?;
        let base_url =
            std::env::var("APP_BASE_URL").unwrap_or_else(|_| "http://localhost:8080".into());
        Ok(Self { app_name, from, base_url })
    }
}

/// A captured message (memory backend, for tests).
#[derive(Clone, Debug)]
pub struct SentEmail {
    pub to: String,
    pub from: String,
    pub reply_to: Option<String>,
    pub subject: String,
    pub body: String,
}

/// What to send. The address comes from [`EmailConfig::from`]; a tenant may
/// override the display name and reply-to.
pub struct Outgoing {
    pub to: Mailbox,
    pub from_name: Option<String>,
    pub reply_to: Option<Mailbox>,
    pub subject: String,
    pub body: String,
}

/// The configured transport, cheap to clone.
#[derive(Clone)]
pub enum Mailer {
    /// Logs each message; sends nothing. Default, and handy in dev.
    Log,
    /// Real SMTP (also works with Mailpit/MailHog in dev).
    Smtp(AsyncSmtpTransport<Tokio1Executor>),
    /// Captures messages in memory for assertions in tests.
    Memory(Arc<Mutex<Vec<SentEmail>>>),
}

impl Mailer {
    pub fn from_env() -> anyhow::Result<Self> {
        let backend = std::env::var("EMAIL_BACKEND").unwrap_or_else(|_| "log".into());
        let mailer = match backend.as_str() {
            "log" => Mailer::Log,
            "memory" => Mailer::Memory(Arc::new(Mutex::new(Vec::new()))),
            "smtp" => {
                let url = std::env::var("SMTP_URL")
                    .context("SMTP_URL must be set when EMAIL_BACKEND=smtp")?;
                let transport = AsyncSmtpTransport::<Tokio1Executor>::from_url(&url)
                    .context("invalid SMTP_URL")?
                    .build();
                Mailer::Smtp(transport)
            }
            other => anyhow::bail!("unknown EMAIL_BACKEND {other:?} (expected log, smtp, memory)"),
        };
        tracing::info!(backend, "email transport configured");
        Ok(mailer)
    }

    /// In-memory capture, for tests. Panics on a non-memory backend.
    #[cfg(test)]
    pub fn captured(&self) -> Vec<SentEmail> {
        match self {
            Mailer::Memory(store) => store.lock().unwrap().clone(),
            _ => panic!("captured() on a non-memory mailer"),
        }
    }

    /// Send (or log/capture) one message, using the instance sender address with
    /// the tenant's optional display-name / reply-to overrides.
    pub async fn send(&self, cfg: &EmailConfig, out: Outgoing) -> anyhow::Result<()> {
        let from = Mailbox::new(
            out.from_name.or_else(|| cfg.from.name.clone()),
            cfg.from.email.clone(),
        );

        let mut builder = Message::builder()
            .from(from.clone())
            .to(out.to.clone())
            .subject(&out.subject);
        if let Some(rt) = out.reply_to.clone() {
            builder = builder.reply_to(rt);
        }
        let message = builder
            .header(ContentType::TEXT_PLAIN)
            .body(out.body.clone())
            .context("building email")?;

        match self {
            Mailer::Log => {
                tracing::info!(
                    to = %out.to, from = %from, subject = %out.subject,
                    "email (log backend — not sent)"
                );
            }
            Mailer::Memory(store) => {
                store.lock().unwrap().push(SentEmail {
                    to: out.to.to_string(),
                    from: from.to_string(),
                    reply_to: out.reply_to.as_ref().map(|m| m.to_string()),
                    subject: out.subject.clone(),
                    body: out.body.clone(),
                });
            }
            Mailer::Smtp(transport) => {
                transport.send(message).await.context("sending email over SMTP")?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg() -> EmailConfig {
        EmailConfig {
            app_name: "plan0".into(),
            from: "plan0 <noreply@forkable.co>".parse().unwrap(),
            base_url: "http://localhost:8080".into(),
        }
    }

    #[tokio::test]
    async fn memory_backend_captures_with_tenant_overrides() {
        let m = Mailer::Memory(Arc::new(Mutex::new(Vec::new())));
        m.send(
            &cfg(),
            Outgoing {
                to: "dev@example.test".parse().unwrap(),
                from_name: Some("Acme NGO".into()),
                reply_to: Some("team@acme.test".parse().unwrap()),
                subject: "Welcome".into(),
                body: "hello".into(),
            },
        )
        .await
        .unwrap();

        let sent = m.captured();
        assert_eq!(sent.len(), 1);
        // Address stays the instance's; the display name is the tenant override.
        assert!(sent[0].from.contains("Acme NGO"));
        assert!(sent[0].from.contains("noreply@forkable.co"));
        assert_eq!(sent[0].to, "dev@example.test");
        assert_eq!(sent[0].reply_to.as_deref(), Some("team@acme.test"));
        assert_eq!(sent[0].subject, "Welcome");
    }
}
