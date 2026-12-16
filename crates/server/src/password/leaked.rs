//! Passwords known from leaks, refused without asking any outside service.
//!
//! Owns: the list in `leaked.bin` (see `leaked.LICENSE`) and the lookup in it.
use aws_lc_rs::digest;

const WIDTH: usize = 8;
static LIST: &[u8] = include_bytes!("leaked.bin");

/// Whether `password`, in any capitals, is on the list.
pub(super) fn contains(password: &str) -> bool {
    let hash = digest::digest(&digest::SHA256, password.to_lowercase().as_bytes());
    let (rows, _) = LIST.as_chunks::<WIDTH>();
    rows.binary_search_by(|row| row.as_slice().cmp(&hash.as_ref()[..WIDTH]))
        .is_ok()
}

#[cfg(test)]
mod tests {
    #[test]
    fn knows_common_ones_and_not_others() {
        assert!(super::contains("123456789012"));
        assert!(super::contains("QwertyUiop123"));
        assert!(!super::contains("a quiet heron at 5 past noon"));
    }
}
