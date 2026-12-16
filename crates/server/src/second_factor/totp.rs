//! The codes of authenticator apps (RFC 6238: HMAC-SHA1, 30 seconds, 6 digits).
//!
//! Owns: the arithmetic and the base32 an app is given. Not allowed: the database, the clock.
use aws_lc_rs::hmac;

const STEP: u64 = 30;
/// Steps accepted on either side of now, for a clock that is a little off.
const SKEW: u64 = 1;

fn code_at(secret: &[u8], step: u64) -> u32 {
    let key = hmac::Key::new(hmac::HMAC_SHA1_FOR_LEGACY_USE_ONLY, secret);
    let tag = hmac::sign(&key, &step.to_be_bytes());
    let tag = tag.as_ref();
    let at = usize::from(tag[tag.len() - 1] & 0x0f);
    let word = u32::from_be_bytes([tag[at], tag[at + 1], tag[at + 2], tag[at + 3]]);
    (word & 0x7fff_ffff) % 1_000_000
}

/// The time step `code` belongs to at `now` (seconds), when it is a code of `secret`.
pub(super) fn step_of(secret: &[u8], code: &str, now: u64) -> Option<i64> {
    let now = now / STEP;
    (now.saturating_sub(SKEW)..=now + SKEW)
        .find(|&step| format!("{:06}", code_at(secret, step)) == code)
        .map(|step| step as i64)
}

/// RFC 4648 base32 without padding, as apps read it.
pub(super) fn base32(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
    let mut out = String::new();
    let (mut held, mut bits) = (0u32, 0u32);
    for &b in bytes {
        held = ((held << 8) | u32::from(b)) & 0xfff;
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            out.push(ALPHABET[((held >> bits) & 31) as usize] as char);
        }
    }
    if bits > 0 {
        out.push(ALPHABET[((held << (5 - bits)) & 31) as usize] as char);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_match_the_rfc_vectors() {
        let secret = b"12345678901234567890";
        for (now, code) in [
            (59, "287082"),
            (1_111_111_109, "081804"),
            (2_000_000_000, "279037"),
        ] {
            assert_eq!(step_of(secret, code, now), Some((now / 30) as i64));
        }
        // One step of drift passes, two do not.
        assert_eq!(step_of(secret, "287082", 89), Some(1));
        assert_eq!(step_of(secret, "287082", 119), None);
    }

    #[test]
    fn base32_matches_the_rfc_vectors() {
        assert_eq!(base32(b"foobar"), "MZXW6YTBOI");
        assert_eq!(base32(b"fo"), "MZXQ");
    }
}
