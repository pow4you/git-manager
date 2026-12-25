//! Every way a sign-in can go, against a stub platform and git's own `store` helper.

use std::path::PathBuf;

use serde_json::json;

use super::*;
use crate::checks::test_git::{self, forge_api, sh};
use crate::commands::testing::TestRepo;
use crate::services::accounts::sign_in::with_token;

type Handler = Box<dyn FnMut(&str, &str) -> (u16, Value) + Send>;

/// A platform that answers each request with what `handler` says for its path and body, and the
/// variables that send the app there.
struct Stub {
    vars: Vec<String>,
    asked: Arc<Mutex<Vec<String>>>,
    _turn: std::sync::MutexGuard<'static, ()>,
}

impl Stub {
    fn new(id: &str, mut handler: Handler) -> Stub {
        let turn = forge_api();
        let server = TcpListener::bind("127.0.0.1:0").unwrap();
        let web = format!("http://{}", server.local_addr().unwrap());
        let asked = Arc::new(Mutex::new(Vec::new()));
        let log = asked.clone();
        std::thread::spawn(move || {
            for stream in server.incoming() {
                let mut stream = stream.unwrap();
                let (head, body) = request(&mut stream);
                let path = head.split(' ').nth(1).unwrap_or_default().to_string();
                log.lock().unwrap().push(format!("{path} {body}"));
                let (code, answer) = handler(&path, &body);
                let answer = answer.to_string();
                let head = format!(
                    "HTTP/1.1 {code} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close",
                    answer.len()
                );
                test_git::answer(stream, &format!("{head}\r\n\r\n{answer}"));
            }
        });
        let up = id.to_uppercase();
        let set = [("CLIENT_ID", "app-id".to_string()), ("LOGIN", web.clone()), ("API", web)];
        let vars = set.map(|(what, value)| {
            let name = format!("GIT_MANAGER_{up}_{what}");
            // SAFETY: one test at a time holds the turn; others only read other variables.
            unsafe { std::env::set_var(&name, value) };
            name
        });
        Stub { vars: vars.into(), asked, _turn: turn }
    }

    fn asked(&self, path: &str) -> Vec<String> {
        self.asked.lock().unwrap().iter().filter(|a| a.starts_with(path)).cloned().collect()
    }
}

impl Drop for Stub {
    fn drop(&mut self) {
        for v in &self.vars {
            // SAFETY: as above.
            unsafe { std::env::remove_var(v) };
        }
    }
}

fn request(stream: &mut TcpStream) -> (String, String) {
    let (mut text, mut part) = (Vec::new(), [0u8; 4096]);
    loop {
        let n = stream.read(&mut part).unwrap_or(0);
        text.extend_from_slice(&part[..n]);
        let all = String::from_utf8_lossy(&text).into_owned();
        if let Some((head, body)) = all.split_once("\r\n\r\n") {
            let len = head
                .lines()
                .find_map(|l| l.to_lowercase().strip_prefix("content-length:")?.trim().parse().ok())
                .unwrap_or(0);
            if body.len() >= len {
                return (head.to_string(), body.to_string());
            }
        }
        if n == 0 {
            return (all, String::new());
        }
    }
}

/// A repository whose sign-ins go to a file.
fn repo(name: &str) -> (TestRepo, RepoCtx, PathBuf) {
    let r = TestRepo::new(name);
    let file = r.dir.join(".git/kept");
    r.git(&["config", "credential.helper", ""]);
    r.git(&["config", "--add", "credential.helper", &format!("store --file='{}'", file.display())]);
    let ctx = RepoCtx::open(r.path());
    (r, ctx, file)
}

fn kept(file: &PathBuf) -> String {
    std::fs::read_to_string(file).unwrap_or_default()
}

/// GitHub, answering the questions for a token one after the other.
fn github(mut answers: Vec<Value>) -> Stub {
    answers.reverse();
    Stub::new("github", Box::new(move |path, _| match path {
        "/login/device/code" => (200, json!({
            "device_code": "dev", "user_code": "ABCD-1234", "interval": 0, "expires_in": 900,
            "verification_uri": "https://github.com/login/device",
        })),
        "/login/oauth/access_token" => (200, answers.pop().unwrap_or(json!({ "error": "expired_token" }))),
        "/user" => (200, json!({ "id": 7, "login": "lea", "name": "Lea" })),
        _ => (200, json!([])),
    }))
}

#[test]
fn a_code_entered_at_github_signs_in() {
    let stub = github(vec![
        json!({ "error": "authorization_pending" }),
        json!({ "access_token": "gho_new", "token_type": "bearer" }),
    ]);
    let (_r, ctx, file) = repo("login-code");
    let begun = start(&ctx, "github.com").unwrap();
    assert_eq!(begun.code.as_deref(), Some("ABCD-1234"));
    assert_eq!(begun.url, "https://github.com/login/device");
    let account = finish(&ctx, begun.id).unwrap();
    assert_eq!((account.login.as_str(), account.name.as_str()), ("lea", "Lea"));
    assert_eq!(kept(&file), "https://lea:gho_new@github.com\n");
    assert_eq!(stub.asked("/login/oauth/access_token").len(), 2);
    keep::sign_out(&ctx, "github.com", "lea");
    assert_eq!(kept(&file), "");
}

#[test]
fn a_code_that_is_declined_or_runs_out_says_so() {
    let _stub = github(vec![json!({ "error": "access_denied" }), json!({ "error": "expired_token" })]);
    let (_r, ctx, file) = repo("login-declined");
    let end = || finish(&ctx, start(&ctx, "github.com").unwrap().id).unwrap_err();
    assert_eq!(end(), Problem::Declined);
    assert_eq!(end(), Problem::Expired);
    assert_eq!(kept(&file), "");
}

#[test]
fn a_cancelled_sign_in_ends_at_once() {
    let _stub = github(vec![json!({ "error": "authorization_pending" }); 5000]);
    let (_r, ctx, _) = repo("login-cancel");
    let id = start(&ctx, "github.com").unwrap().id;
    std::thread::scope(|s| {
        let waiting = s.spawn(|| finish(&ctx, id));
        std::thread::sleep(Duration::from_millis(100));
        cancel(&ctx, id);
        assert_eq!(waiting.join().unwrap().unwrap_err(), Problem::Cancelled);
    });
    // One that was not waited for yet, and one that a newer one replaced.
    let id = start(&ctx, "github.com").unwrap().id;
    cancel(&ctx, id);
    assert_eq!(finish(&ctx, id).unwrap_err(), Problem::Cancelled);
    let old = start(&ctx, "github.com").unwrap().id;
    start(&ctx, "github.com").unwrap();
    assert_eq!(finish(&ctx, old).unwrap_err(), Problem::Cancelled);
}

/// Codeberg, which gives the token `one`, and `two` for its renewal; then no more.
fn codeberg(lasts: u64) -> Stub {
    let mut renewed = false;
    Stub::new("codeberg", Box::new(move |path, body| match path {
        "/login/oauth/access_token" if body.contains("grant_type=authorization_code") => {
            (200, json!({ "access_token": "one", "refresh_token": "r-one", "expires_in": lasts }))
        }
        "/login/oauth/access_token" if !renewed && body.contains("refresh_token=r-one") => {
            renewed = true;
            (200, json!({ "access_token": "two", "refresh_token": "r-two", "expires_in": lasts }))
        }
        "/login/oauth/access_token" => (400, json!({ "error": "invalid_grant" })),
        "/api/v1/user" => (200, json!({ "login": "lea", "full_name": "Lea", "email": "lea@example.invalid" })),
        _ => (404, json!({})),
    }))
}

fn visit(redirect: &str, query: &str) -> String {
    let mut s = TcpStream::connect(redirect.trim_start_matches("http://").trim_end_matches('/')).unwrap();
    write!(s, "GET /?{query} HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
    let mut out = String::new();
    s.read_to_string(&mut out).unwrap();
    out
}

/// Signs in to Codeberg as a browser would, after a page that made its answer up.
fn in_the_browser(ctx: &RepoCtx, stub: &Stub) -> Result<NewAccount, Problem> {
    let begun = start(ctx, "codeberg.org").unwrap();
    assert_eq!(begun.code, None);
    let query = begun.url.split_once('?').unwrap().1.to_string();
    let value = |name: &str| {
        decoded(query.split('&').find_map(|kv| kv.strip_prefix(name)?.strip_prefix('=')).unwrap())
    };
    let (redirect, state) = (value("redirect_uri"), value("state"));
    let done = std::thread::scope(|s| {
        let waiting = s.spawn(|| finish(ctx, begun.id));
        assert!(visit(&redirect, "code=evil&state=guess").starts_with("HTTP/1.1 404"));
        assert!(visit(&redirect, &format!("code=a%2Bb&state={state}")).contains("You are signed in"));
        waiting.join().unwrap()
    });
    let sent = stub.asked("/login/oauth/access_token").pop().unwrap();
    assert!(sent.contains("code=a%2Bb") && !sent.contains("evil"), "{sent}");
    let verifier = sent.split("code_verifier=").nth(1).unwrap().split('&').next().unwrap();
    assert_eq!(value("code_challenge"), URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes())));
    done
}

#[test]
fn the_browser_comes_back_and_the_sign_in_is_renewed_before_a_fetch() {
    let stub = codeberg(60);
    let (r, ctx, file) = repo("login-browser");
    let account = in_the_browser(&ctx, &stub).unwrap();
    assert_eq!((account.login.as_str(), account.noreply.as_str()), ("lea", "lea@example.invalid"));
    assert!(kept(&file).contains("https://lea:one@codeberg.org\n"));

    r.git(&["remote", "add", "origin", "https://codeberg.org/lea/x.git"]);
    r.git(&["config", &crate::services::forge::auth::credential_key("codeberg.org"), "lea"]);
    // A call that talks to no remote renews nothing.
    keep::before_network(&RepoCtx::open(std::env::temp_dir()), &["fetch", "https://example.invalid/x"]);
    keep::before_network(&ctx, &["fetch", "origin"]);
    assert!(kept(&file).contains("https://lea:two@codeberg.org\n"), "{}", kept(&file));
    assert!(kept(&file).contains("https://lea:r-two@oauth-refresh.codeberg.org\n"));
    assert!(!kept(&file).contains("one"));

    // The platform ends it: nothing is left that git would try in vain.
    keep::fresh(&ctx, "codeberg.org", "lea");
    assert_eq!(kept(&file), "");
}

#[test]
fn a_sign_in_that_still_holds_is_not_renewed() {
    let stub = codeberg(7200);
    let (_r, ctx, file) = repo("login-holds");
    in_the_browser(&ctx, &stub).unwrap();
    keep::fresh(&ctx, "codeberg.org", "lea");
    assert!(kept(&file).contains("https://lea:one@codeberg.org\n"));
    // After a restart it is not known how long it holds.
    keep::fresh(&RepoCtx::open(ctx.path()), "codeberg.org", "lea");
    assert!(kept(&file).contains("https://lea:two@codeberg.org\n"));
}

#[test]
fn without_a_network_the_old_sign_in_stays() {
    let (_r, ctx, file) = repo("login-offline");
    {
        let stub = codeberg(60);
        in_the_browser(&ctx, &stub).unwrap();
        // SAFETY: the stub holds the turn.
        unsafe { std::env::set_var("GIT_MANAGER_CODEBERG_LOGIN", "http://127.0.0.1:9") };
        keep::fresh(&ctx, "codeberg.org", "lea");
        let token = with_token(&ctx, "codeberg.org", "", "tok", "");
        assert!(matches!(token, Err(Problem::Offline(_))), "{token:?}");
    }
    assert!(kept(&file).contains("https://lea:one@codeberg.org\n"));
}

#[test]
fn an_access_token_signs_in_unless_the_platform_refuses_it() {
    let _stub = Stub::new("codeberg", Box::new(|path, _| match path {
        "/api/v1/user" => (200, json!({ "login": "lea", "full_name": "", "email": "" })),
        _ => (404, json!({})),
    }));
    let (_r, ctx, file) = repo("login-token");
    let account = with_token(&ctx, " https://Codeberg.org/ ", "", " tok ", "").unwrap();
    assert_eq!((account.host.as_str(), account.name.as_str()), ("codeberg.org", "lea"));
    assert_eq!(kept(&file), "https://lea:tok@codeberg.org\n");
    assert_eq!(with_token(&ctx, "codeberg.org", "", "two words", "").unwrap_err(), Problem::BadToken);
    assert!(matches!(with_token(&ctx, "x.org/a?b", "gitea", "t", ""), Err(Problem::Other(_))));
    assert!(matches!(with_token(&ctx, "x.example.invalid", "", "t", ""), Err(Problem::NoWay(_))));
}

#[test]
fn a_refused_token_and_a_missing_helper_are_told_apart() {
    let _stub = Stub::new("codeberg", Box::new(|_, _| (401, json!({ "message": "no" }))));
    let (r, ctx, _) = repo("login-refused");
    assert_eq!(with_token(&ctx, "codeberg.org", "", "tok", "").unwrap_err(), Problem::BadToken);
    sh(&r.dir, &["config", "--unset-all", "credential.helper"]);
    sh(&r.dir, &["config", "credential.helper", ""]);
    let grant = Grant { token: "t".into(), refresh: None, expires_in: None };
    assert_eq!(keep::keep(&ctx, "codeberg.org", "lea", &grant).unwrap_err(), Problem::NotKept);
}

#[test]
fn a_platform_without_a_client_id_and_errors_as_text() {
    let _turn = forge_api();
    let (_r, ctx, _) = repo("login-no-way");
    assert_eq!(start(&ctx, "example.invalid").unwrap_err(), Problem::NoWay("example.invalid".into()));
    assert_eq!(String::from(Problem::Expired), "login-expired: ");
    assert_eq!(String::from(Problem::Offline("why".into())), "login-offline: why");
}

#[test]
fn a_bitbucket_token_gives_the_user_name_and_the_confirmed_addresses() {
    let _stub = Stub::new("bitbucket", Box::new(|path, _| match path {
        "/user" => (200, json!({ "username": "lea", "display_name": "Lea", "account_id": "1:2" })),
        "/user/emails" => (200, json!({ "values": [
            { "email": "old@example.invalid", "is_primary": false, "is_confirmed": true },
            { "email": "new@example.invalid", "is_primary": false, "is_confirmed": false },
            { "email": "lea@example.invalid", "is_primary": true, "is_confirmed": true },
        ] })),
        _ => (404, json!({})),
    }));
    let (_r, ctx, file) = repo("login-bitbucket");
    let account = with_token(&ctx, "bitbucket.org", "", "tok", "").unwrap();
    assert_eq!((account.login.as_str(), account.name.as_str()), ("lea", "Lea"));
    assert_eq!(account.emails, ["lea@example.invalid", "old@example.invalid"]);
    assert_eq!(kept(&file), "https://lea:tok@bitbucket.org\n");
}

#[test]
fn an_azure_token_is_for_an_organization_and_not_for_nobody() {
    let _stub = Stub::new("azure", Box::new(|path, _| match path {
        "/fabrikam/_apis/connectionData" => (200, json!({ "authenticatedUser": {
            "descriptor": "Microsoft.IdentityModel.Claims.ClaimsIdentity;x",
            "providerDisplayName": "Lea",
            "properties": { "Account": { "$value": "lea@example.invalid" } },
        } })),
        "/public/_apis/connectionData" => (200, json!({ "authenticatedUser": {
            "descriptor": "System:PublicAccess;aaaaaaaa", "providerDisplayName": "Anonymous",
        } })),
        "/closed/_apis/connectionData" => (401, json!({})),
        "/down/_apis/connectionData" => (503, json!({})),
        _ => (404, json!({})),
    }));
    let (_r, ctx, file) = repo("login-azure");
    let sign_in = |organization: &str| with_token(&ctx, "dev.azure.com", "", "tok", organization);
    let account = sign_in(" fabrikam ").unwrap();
    assert_eq!((account.login.as_str(), account.name.as_str()), ("fabrikam", "Lea"));
    assert_eq!(account.emails, ["lea@example.invalid"]);
    assert_eq!(kept(&file), "https://fabrikam:tok@dev.azure.com\n");
    assert_eq!(sign_in("public").unwrap_err(), Problem::BadToken);
    assert_eq!(sign_in("closed").unwrap_err(), Problem::BadToken);
    assert!(matches!(sign_in("missing"), Err(Problem::Other(why)) if why.contains("missing")));
    assert!(matches!(sign_in("down"), Err(Problem::Other(why)) if why.contains("503")));
    assert!(matches!(sign_in("a/b"), Err(Problem::Other(_))));
}

#[test]
fn an_account_is_signed_in_until_it_is_signed_out() {
    let stub = codeberg(60);
    let (_r, ctx, file) = repo("login-state");
    assert!(!keep::signed_in(&ctx, "codeberg.org", "lea"));
    in_the_browser(&ctx, &stub).unwrap();
    assert!(keep::signed_in(&ctx, "codeberg.org", "lea"));
    assert!(!keep::signed_in(&ctx, "codeberg.org", "someone"));
    keep::sign_out(&ctx, "codeberg.org", "lea");
    assert!(!keep::signed_in(&ctx, "codeberg.org", "lea"));
    assert!(!kept(&file).contains("lea"));
}
