//! Why a sign-in failed, as a code the page has words and a button for. It crosses to the
//! frontend as `login-<code>: <details>`; the details are what the platform or git said.

/// Why a sign-in failed.
#[derive(Debug, Clone, PartialEq)]
pub enum Problem {
    /// Nothing on this computer can sign in to the host.
    NoWay(String),
    /// The code or the page was not used in time.
    Expired,
    /// The user said no in the browser.
    Declined,
    /// The host did not answer.
    Offline(String),
    /// The platform does not accept the access token.
    BadToken,
    /// Git has no credential helper that keeps the sign-in.
    NotKept,
    /// The user stopped it here.
    Cancelled,
    /// Anything else.
    Other(String),
}

impl From<Problem> for String {
    fn from(p: Problem) -> String {
        let (code, details) = match p {
            Problem::NoWay(d) => ("no-way", d),
            Problem::Expired => ("expired", String::new()),
            Problem::Declined => ("declined", String::new()),
            Problem::Offline(d) => ("offline", d),
            Problem::BadToken => ("bad-token", String::new()),
            Problem::NotKept => ("not-kept", String::new()),
            Problem::Cancelled => ("cancelled", String::new()),
            Problem::Other(d) => ("other", d),
        };
        format!("login-{code}: {details}")
    }
}
