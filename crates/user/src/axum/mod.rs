//! Axum middleware and extractors for authenticating requests.

mod auth_rejection;
mod auth_user;
mod jwt_middleware;
mod session_cookie;
mod session_middleware;

pub use auth_rejection::AuthRejection;
pub use auth_user::AuthUser;
pub use jwt_middleware::jwt_auth_middleware;
pub use session_cookie::{clear_cookie_header, extract_cookie, logout_session, set_cookie_header};
pub use session_middleware::session_auth_middleware;
