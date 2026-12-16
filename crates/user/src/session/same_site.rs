/// `SameSite` attribute values for HTTP session cookies.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum SameSite {
    /// Cookie is never sent on cross-site requests.
    Strict,
    /// Cookie is sent on top-level cross-site navigations (recommended default).
    #[default]
    Lax,
    /// Cookie is sent on all cross-site requests (requires `Secure`).
    None,
}

impl SameSite {
    /// Returns the standard `Set-Cookie` attribute string representation.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Strict => "Strict",
            Self::Lax => "Lax",
            Self::None => "None",
        }
    }
}
