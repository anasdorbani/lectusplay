//! The backup of this app, locked with a password the way a copy of Home is.

/// Takes about half a second. None for a password with less than 8 characters.
pub fn lock_copy(password: String, text: String) -> Option<Vec<u8>> {
    lectusplay_home::locked(&password, text.as_bytes())
}
/// None for a wrong password, or a damaged file.
pub fn open_copy(password: String, file: Vec<u8>) -> Option<String> {
    String::from_utf8(lectusplay_home::opened(&password, &file)?).ok()
}
