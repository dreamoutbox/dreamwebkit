use std::fmt;

/// Username and password credentials for MQTT broker authentication.
#[derive(Clone, PartialEq, Eq)]
pub struct MqttCredentials {
    /// Username sent in the MQTT `CONNECT` packet.
    pub username: String,
    /// Password sent in the MQTT `CONNECT` packet (redacted in `Debug` output).
    pub password: String,
}

impl MqttCredentials {
    /// Creates new MQTT credentials for the given `username` and `password`.
    #[must_use]
    pub fn new(username: impl Into<String>, password: impl Into<String>) -> Self {
        Self {
            username: username.into(),
            password: password.into(),
        }
    }
}

impl fmt::Debug for MqttCredentials {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MqttCredentials")
            .field("username", &self.username)
            .field("password", &"[REDACTED]")
            .finish()
    }
}
