//! User persistence trait and repository implementations.

mod in_memory_user_repository;
#[cfg(test)]
mod in_memory_user_repository_test;
mod traits;

pub use in_memory_user_repository::InMemoryUserRepository;
pub use traits::UserRepository;
