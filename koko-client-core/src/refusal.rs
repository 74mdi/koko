//! What the app says when the server refuses something.
//!
//! The server answers a refusal with a short code and a short message: `forbidden`, `not found`,
//! `internal error`, `slow down`, `invalid username or password`. Those are log lines, not sentences for
//! someone who pressed a button - "not found" does not say what is not found, and "internal error" does not
//! say whether trying again could work. Every refusal is mapped here to a sentence that says what happened
//! to the action, and the server's own words are kept by the caller for the log.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    BadInput,
    Forbidden,
    NotFound,
    Conflict,
    RateLimited,
    Internal,
    Auth,
    Unknown,
}

impl Refusal {
    pub fn sentence(self) -> &'static str {
        match self {
            Refusal::BadInput => "The server would not accept that.",
            Refusal::Forbidden => "You are not allowed to do that here.",
            Refusal::NotFound => "That is no longer there.",
            Refusal::Conflict => "That name is already taken.",
            Refusal::RateLimited => "Too fast. Wait a moment and try again.",
            Refusal::Internal => "The server had a problem. Try again in a moment.",
            Refusal::Auth => "Your session ended. Sign in again.",
            Refusal::Unknown => "That did not go through.",
        }
    }

    /// The status a REST call came back with.
    pub fn from_status(status: u16) -> Self {
        match status {
            400 | 422 => Refusal::BadInput,
            401 => Refusal::Auth,
            403 => Refusal::Forbidden,
            404 => Refusal::NotFound,
            409 => Refusal::Conflict,
            429 => Refusal::RateLimited,
            500..=599 => Refusal::Internal,
            _ => Refusal::Unknown,
        }
    }

    /// The code the server puts in an error frame or a message rejection.
    pub fn from_code(code: &str) -> Self {
        match code {
            "invalid" => Refusal::BadInput,
            "auth" => Refusal::Auth,
            "forbidden" => Refusal::Forbidden,
            "not_found" => Refusal::NotFound,
            "conflict" => Refusal::Conflict,
            "limited" | "rate_limited" => Refusal::RateLimited,
            "internal" => Refusal::Internal,
            _ => Refusal::Unknown,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The server's own wording, one fragment per refusal it can send. None of these may be what a person
    /// reads: this is the test that fails when a raw server string creeps back into a notice.
    const SERVER_WORDS: [&str; 8] = [
        "forbidden",
        "not found",
        "internal error",
        "slow down",
        "invalid username or password",
        "role must be admin or member",
        "not signed in",
        "invalid or revoked token",
    ];

    fn says_nothing_from_the_server(s: &str) -> bool {
        let s = s.to_lowercase();
        !SERVER_WORDS.iter().any(|w| s.contains(w))
    }

    #[test]
    fn every_refusal_has_a_sentence_of_its_own() {
        for r in [Refusal::BadInput, Refusal::Forbidden, Refusal::NotFound, Refusal::Conflict, Refusal::RateLimited, Refusal::Internal, Refusal::Auth, Refusal::Unknown] {
            let s = r.sentence();
            assert!(!s.is_empty(), "{r:?} has no sentence");
            assert!(s.ends_with('.'), "{r:?} is not a sentence: {s}");
            assert!(says_nothing_from_the_server(s), "{r:?} repeats the server's words: {s}");
        }
    }

    #[test]
    fn every_status_the_server_uses_maps_to_a_refusal() {
        for (status, want) in [(400, Refusal::BadInput), (401, Refusal::Auth), (403, Refusal::Forbidden), (404, Refusal::NotFound), (409, Refusal::Conflict), (429, Refusal::RateLimited), (500, Refusal::Internal), (503, Refusal::Internal)] {
            assert_eq!(Refusal::from_status(status), want, "status {status}");
        }
    }

    #[test]
    fn every_code_the_server_sends_maps_to_a_refusal() {
        for (code, want) in [("invalid", Refusal::BadInput), ("auth", Refusal::Auth), ("forbidden", Refusal::Forbidden), ("not_found", Refusal::NotFound), ("conflict", Refusal::Conflict), ("internal", Refusal::Internal)] {
            assert_eq!(Refusal::from_code(code), want, "code {code}");
        }
    }

    #[test]
    fn a_code_nobody_has_seen_still_says_something() {
        assert_eq!(Refusal::from_code("some_new_code"), Refusal::Unknown);
        assert_eq!(Refusal::from_status(418), Refusal::Unknown);
        assert!(says_nothing_from_the_server(Refusal::Unknown.sentence()));
    }
}
