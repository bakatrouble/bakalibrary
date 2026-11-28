//! Web UI access: the forward-auth user header.
//!
//! The app has no login of its own. It listens on the internal network and the
//! reverse proxy in front runs the forward auth; when the proxy passes a user
//! header, the app records the name on each action in the activity log. It
//! never uses that header for authorization (PLAN section 9, decision 9).

use serde::{Deserialize, Serialize};

/// Web UI access.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct WebConfig {
    /// Header the reverse proxy passes the authenticated user name in.
    ///
    /// `x-auth-request-user` is what nginx/authentik and Traefik's forward-auth
    /// middlewares send. The value is only logged; a request without it is an
    /// action without an actor.
    pub user_header: String,
}

impl Default for WebConfig {
    fn default() -> Self {
        Self {
            user_header: "x-auth-request-user".to_owned(),
        }
    }
}
