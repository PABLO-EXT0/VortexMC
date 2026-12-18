//! Phase B boundary. Starting, stopping, the console and the supervisor for a hosted server go here.
//! Phase A runs nothing, so every server reads as stopped and can be deleted.

/// Is the server's process running? Phase B replaces this with the real process table.
pub fn is_running(_id: &str) -> bool {
    false
}
