use std::fmt::Write as _;
use std::time::Duration;

use crate::SameSite;

const DEFAULT_COOKIE_NAME: &str = "session_id";
const DEFAULT_COOKIE_PATH: &str = "/";
const DEFAULT_SESSION_TTL_SECS: u64 = 7 * 24 * 60 * 60;

/// Configuration controlling cookie attributes and session lifetime.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CookieConfig {
    /// Name of the HTTP cookie (default: `"session_id"`).
    pub name: String,
    /// Cookie `Path` attribute (default: `"/"`).
    pub path: String,
    /// Optional cookie `Domain` attribute.
    pub domain: Option<String>,
    /// Sets the `HttpOnly` flag to prevent JavaScript access (default: `true`).
    pub http_only: bool,
    /// Sets the `Secure` flag to restrict transmission to HTTPS (default: `true`).
    pub secure: bool,
    /// Sets the `SameSite` policy (default: [`SameSite::Lax`]).
    pub same_site: SameSite,
    /// Lifetime for newly issued sessions and cookie `Max-Age` (default: 7 days).
    pub ttl: Duration,
}

impl Default for CookieConfig {
    fn default() -> Self {
        Self {
            name: DEFAULT_COOKIE_NAME.to_owned(),
            path: DEFAULT_COOKIE_PATH.to_owned(),
            domain: None,
            http_only: true,
            secure: true,
            same_site: SameSite::Lax,
            ttl: Duration::from_secs(DEFAULT_SESSION_TTL_SECS),
        }
    }
}

impl CookieConfig {
    /// Creates a [`CookieConfig`] with custom cookie `name` and `ttl`, keeping secure defaults.
    #[must_use]
    pub fn new(name: impl Into<String>, ttl: Duration) -> Self {
        Self {
            name: name.into(),
            ttl,
            ..Self::default()
        }
    }

    /// Sets whether the `Secure` cookie attribute is emitted (disable only for local HTTP dev).
    #[must_use]
    pub const fn with_secure(mut self, secure: bool) -> Self {
        self.secure = secure;
        self
    }

    /// Sets whether the `HttpOnly` cookie attribute is emitted.
    #[must_use]
    pub const fn with_http_only(mut self, http_only: bool) -> Self {
        self.http_only = http_only;
        self
    }

    /// Sets the `SameSite` policy.
    #[must_use]
    pub const fn with_same_site(mut self, same_site: SameSite) -> Self {
        self.same_site = same_site;
        self
    }

    /// Sets the `Path` attribute.
    #[must_use]
    pub fn with_path(mut self, path: impl Into<String>) -> Self {
        self.path = path.into();
        self
    }

    /// Sets the optional `Domain` attribute.
    #[must_use]
    pub fn with_domain(mut self, domain: impl Into<String>) -> Self {
        self.domain = Some(domain.into());
        self
    }

    /// Formats a `Set-Cookie` header value storing `raw_token`.
    #[must_use]
    pub fn build_set_cookie_header(&self, raw_token: &str) -> String {
        let mut header = String::with_capacity(128);
        let _ = write!(header, "{}={raw_token}", self.name);
        self.append_common_attributes(&mut header);
        let _ = write!(header, "; Max-Age={}", self.ttl.as_secs());
        header
    }

    /// Formats a `Set-Cookie` header value that immediately clears/expires the cookie.
    ///
    /// Useful for session logout as well as clearing JWT cookies.
    #[must_use]
    pub fn build_clear_cookie_header(&self) -> String {
        let mut header = String::with_capacity(128);
        let _ = write!(header, "{}=", self.name);
        self.append_common_attributes(&mut header);
        header.push_str("; Max-Age=0; Expires=Thu, 01 Jan 1970 00:00:00 GMT");
        header
    }

    fn append_common_attributes(&self, header: &mut String) {
        if !self.path.is_empty() {
            let _ = write!(header, "; Path={}", self.path);
        }
        if let Some(domain) = &self.domain {
            let _ = write!(header, "; Domain={domain}");
        }
        if self.http_only {
            header.push_str("; HttpOnly");
        }
        if self.secure {
            header.push_str("; Secure");
        }
        let _ = write!(header, "; SameSite={}", self.same_site.as_str());
    }
}
