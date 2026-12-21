//! The first administrator, signing in and out, and the member's language.

use crate::secret::{
    hash_password, in_groups, password_matches, random, random_text, read_code, sha256,
};
use crate::{AccessLevel, Caller, Permission, Refusal, Services};
use jiff::{SignedDuration, Timestamp};
use std::sync::LazyLock;
use steadyinvest_store as store;
use tokio::sync::OwnedSemaphorePermit;
use uuid::Uuid;

/// A session ends when nobody used it for this long.
pub const SESSION_DAYS: i64 = 30;
/// How often the last use of a session is written.
const SESSION_MARK: SignedDuration = SignedDuration::from_mins(10);
const ATTEMPTS: usize = 10;
const ATTEMPTS_WINDOW: SignedDuration = SignedDuration::from_mins(15);
const NAME_MAX: usize = 60;
const PASSWORD_MIN: usize = 12;
const PASSWORD_MAX: usize = 200;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Language {
    English,
    French,
}

impl Language {
    pub fn code(self) -> &'static str {
        match self {
            Self::English => "en",
            Self::French => "fr",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "en" => Some(Self::English),
            "fr" => Some(Self::French),
            _ => None,
        }
    }
}

/// How a member reads numbers (E03-REQ-29), apart from the language.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum NumberFormat {
    /// 1'234.56
    #[default]
    Apostrophe,
    /// 1,234.56
    Comma,
    /// 1 234,56
    Space,
}

impl NumberFormat {
    pub const ALL: [Self; 3] = [Self::Apostrophe, Self::Comma, Self::Space];

    pub fn code(self) -> &'static str {
        match self {
            Self::Apostrophe => "apostrophe",
            Self::Comma => "comma",
            Self::Space => "space",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|f| f.code() == code)
    }
}

/// How the growth chart of a study draws its values (story 3.11, E03-REQ-147): one semi-log axis,
/// as on the NAIC form, or sales on the left and the per-share values on the right.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ChartAxes {
    #[default]
    One,
    Separate,
}

impl ChartAxes {
    pub const ALL: [Self; 2] = [Self::One, Self::Separate];

    pub fn code(self) -> &'static str {
        match self {
            Self::One => "one",
            Self::Separate => "separate",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|a| a.code() == code)
    }
}

#[derive(Debug, Clone)]
pub struct Member {
    pub id: Uuid,
    pub name: String,
    pub access_level: AccessLevel,
    pub language: Language,
    /// The password is a temporary one.
    pub must_change_password: bool,
    pub number_format: NumberFormat,
    pub chart_axes: ChartAxes,
}

impl TryFrom<store::Member> for Member {
    type Error = Refusal;

    fn try_from(m: store::Member) -> Result<Self, Refusal> {
        let unknown = |what: &str| Refusal::Internal(format!("unknown {what} in the database"));
        Ok(Self {
            id: m.id,
            access_level: AccessLevel::from_code(&m.access_level)
                .ok_or_else(|| unknown("access level"))?,
            language: Language::from_code(&m.language).ok_or_else(|| unknown("language"))?,
            number_format: NumberFormat::from_code(&m.number_format)
                .ok_or_else(|| unknown("number format"))?,
            chart_axes: ChartAxes::from_code(&m.chart_axes)
                .ok_or_else(|| unknown("chart axes"))?,
            name: m.name,
            must_change_password: m.password_temporary,
        })
    }
}

/// A new session: the browser keeps the token, the database only its hash.
#[derive(Debug)]
pub struct Session {
    pub token: String,
    pub member: Member,
}

/// Written in the server's log when there is no account, and asked for on the first page. Without
/// it, whoever opens the page first could take the installation.
pub struct SetupCode(String);

impl SetupCode {
    pub(crate) fn random() -> Result<Self, Refusal> {
        Ok(Self(random_text()?))
    }

    pub fn shown(&self) -> String {
        in_groups(&self.0)
    }

    /// Hashes are compared, so the time taken tells nothing.
    fn is(&self, typed: &str) -> bool {
        sha256(&read_code(typed)) == sha256(&self.0)
    }
}

/// The name as kept, and the key that makes it unique whatever its case.
pub(crate) fn checked_name(name: &str) -> Result<(String, String), Refusal> {
    let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
    if name.is_empty() || name.chars().count() > NAME_MAX || name.chars().any(char::is_control) {
        return Err(Refusal::InvalidName { max: NAME_MAX });
    }
    let key = name.to_lowercase();
    Ok((name, key))
}

fn check_new_password(password: &str) -> Result<(), Refusal> {
    match password.chars().count() {
        n if n < PASSWORD_MIN => Err(Refusal::PasswordTooShort { min: PASSWORD_MIN }),
        n if n > PASSWORD_MAX => Err(Refusal::PasswordTooLong { max: PASSWORD_MAX }),
        _ => Ok(()),
    }
}

/// When the latest failures (newest first) block a new attempt, the end of the block: one window
/// after the last of ten failures that happened within one window.
fn blocked_until(failures: &[Timestamp], now: Timestamp) -> Option<Timestamp> {
    let (last, tenth) = (failures.first()?, failures.get(ATTEMPTS - 1)?);
    let end = *last + ATTEMPTS_WINDOW;
    (last.duration_since(*tenth) <= ATTEMPTS_WINDOW && now < end).then_some(end)
}

/// Whole minutes until `end`, rounded up: "in 1 minute" is never too early.
fn minutes_until(end: Timestamp, now: Timestamp) -> i64 {
    (end.duration_since(now).as_secs() + 59) / 60
}

/// Checked when the name is unknown, so that the answer takes the same time.
static NOBODY: LazyLock<Option<String>> =
    LazyLock::new(|| hash_password("no account has this password").ok());

impl Services {
    /// Password work runs apart, at most two at once. The work holds its slot, and the `place` in the
    /// queue, until it ends: it goes on when the client disconnects, and must still count then.
    pub(crate) async fn password_work<T: Send + 'static>(
        &self,
        place: Option<OwnedSemaphorePermit>,
        work: impl FnOnce() -> T + Send + 'static,
    ) -> Result<T, Refusal> {
        let slot = self
            .password_slots
            .clone()
            .acquire_owned()
            .await
            .map_err(|e| Refusal::Internal(e.to_string()))?;
        tokio::task::spawn_blocking(move || {
            let _held = (slot, place);
            work()
        })
        .await
        .map_err(|e| Refusal::Internal(e.to_string()))
    }

    /// The code to write in the log, while the installation has no account.
    pub async fn setup_code(&self) -> Result<Option<&SetupCode>, Refusal> {
        Ok((!self.store.has_members().await?).then_some(&self.setup_code))
    }

    pub async fn needs_setup(&self) -> Result<bool, Refusal> {
        Ok(!self.store.has_members().await?)
    }

    /// Create the first administrator and sign them in.
    pub async fn set_up(
        &self,
        code: &str,
        name: &str,
        password: String,
        language: Language,
    ) -> Result<Session, Refusal> {
        if !self.needs_setup().await? {
            return Err(Refusal::AlreadySetUp);
        }
        if !self.setup_code.is(code) {
            return Err(Refusal::WrongSetupCode);
        }
        let (name, name_key) = checked_name(name)?;
        check_new_password(&password)?;
        let password_hash = self
            .password_work(None, move || hash_password(&password))
            .await??;
        let token = new_token()?;
        let member = Member {
            id: Uuid::now_v7(),
            name: name.clone(),
            access_level: AccessLevel::Administrator,
            language,
            must_change_password: false,
            number_format: NumberFormat::default(),
            chart_axes: Default::default(),
        };
        let new = store::NewMember {
            id: member.id,
            name,
            name_key,
            password_hash,
            access_level: member.access_level.code(),
            language: language.code(),
        };
        let now = self.clock.now();
        if !self
            .store
            .add_first_member(&new, &sha256(&token), now)
            .await?
        {
            return Err(Refusal::AlreadySetUp);
        }
        Ok(Session { token, member })
    }

    pub async fn sign_in(&self, name: &str, password: String) -> Result<Session, Refusal> {
        // A name or a password that no account can have is a wrong one, not a special case.
        let (_, name_key) = checked_name(name).map_err(|_| Refusal::WrongSignIn)?;
        if password.chars().count() > PASSWORD_MAX {
            return Err(Refusal::WrongSignIn);
        }
        let place = self.queue_place()?;
        self.count_attempt(&name_key).await?;
        let (member, hash) = match self.store.member_to_sign_in(&name_key).await? {
            Some((member, hash)) => (Some(member), Some(hash)),
            None => (None, None),
        };
        let kept_hash = hash.clone();
        // A temporary password is a code that someone copied by hand.
        let password = match &member {
            Some(member) if member.password_temporary => read_code(&password),
            _ => password,
        };
        let matches = self
            .password_work(Some(place), move || {
                match (hash.as_ref(), NOBODY.as_ref()) {
                    (Some(hash), _) => password_matches(&password, hash),
                    (None, Some(nobody)) => {
                        password_matches(&password, nobody);
                        false
                    }
                    (None, None) => false,
                }
            })
            .await?;
        let Some((member, hash)) = member.zip(kept_hash).filter(|_| matches) else {
            return Err(Refusal::WrongSignIn);
        };
        let token = new_token()?;
        if !self
            .store
            .open_session(
                member.id,
                &name_key,
                &hash,
                &sha256(&token),
                self.clock.now(),
            )
            .await?
        {
            return Err(Refusal::WrongSignIn);
        }
        Ok(Session {
            token,
            member: member.try_into()?,
        })
    }

    fn queue_place(&self) -> Result<OwnedSemaphorePermit, Refusal> {
        let queue = self.sign_in_queue.clone();
        queue.try_acquire_owned().map_err(|_| Refusal::Busy)
    }

    /// Count one attempt at the password of this name.
    async fn count_attempt(&self, name_key: &str) -> Result<(), Refusal> {
        let now = self.clock.now();
        let forget_before = now - ATTEMPTS_WINDOW - ATTEMPTS_WINDOW;
        if let Some(end) = self
            .store
            .record_attempt(name_key, now, forget_before, |f| blocked_until(f, now))
            .await?
        {
            return Err(Refusal::TooManyAttempts {
                minutes: minutes_until(end, now),
            });
        }
        Ok(())
    }

    fn sessions_used_since(&self) -> Timestamp {
        self.clock.now() - SignedDuration::from_hours(24 * SESSION_DAYS)
    }

    /// The member behind a session token, read from the database at every request.
    pub async fn session(&self, token: &str) -> Result<Option<Caller>, Refusal> {
        let hash = sha256(token);
        let Some((member, last_used)) = self
            .store
            .session_member(&hash, self.sessions_used_since())
            .await?
        else {
            return Ok(None);
        };
        let now = self.clock.now();
        if now.duration_since(last_used) >= SESSION_MARK {
            self.store.mark_session_used(&hash, now).await?;
        }
        Ok(Some(Caller::Member(member.try_into()?)))
    }

    pub async fn sign_out(&self, token: &str) -> Result<(), Refusal> {
        Ok(self
            .store
            .close_session(&sha256(token), self.sessions_used_since())
            .await?)
    }

    pub async fn set_language(&self, caller: &Caller, language: Language) -> Result<(), Refusal> {
        let member = caller.allowed(Permission::OwnSettings)?;
        Ok(self.store.set_language(member.id, language.code()).await?)
    }

    /// E03-REQ-147 — one's own choice of axes for the growth chart, on the page and in the PDF.
    pub async fn set_chart_axes(&self, caller: &Caller, axes: ChartAxes) -> Result<(), Refusal> {
        let member = caller.allowed(Permission::OwnSettings)?;
        Ok(self.store.set_chart_axes(member.id, axes.code()).await?)
    }

    pub async fn set_number_format(
        &self,
        caller: &Caller,
        format: NumberFormat,
    ) -> Result<(), Refusal> {
        let member = caller.allowed(Permission::OwnSettings)?;
        Ok(self
            .store
            .set_number_format(member.id, format.code())
            .await?)
    }
}

impl Services {
    /// Replace one's own password. The other sessions of the member end; the one of `token` goes on.
    /// `current` is asked for unless the password is a temporary one, just typed at sign-in.
    pub async fn change_password(
        &self,
        caller: &Caller,
        token: &str,
        current: Option<String>,
        new: String,
    ) -> Result<(), Refusal> {
        let member = caller.allowed(Permission::OwnSettings)?;
        check_new_password(&new)?;
        let Some((name_key, old_hash)) = self.store.own_password(member.id).await? else {
            return Err(Refusal::SessionEnded);
        };
        let place = self.queue_place()?;
        let temporary = member.must_change_password;
        if !temporary {
            self.count_attempt(&name_key).await?;
        }
        let hash = old_hash.clone();
        let new_hash = self
            .password_work(Some(place), move || {
                if temporary {
                    if password_matches(&read_code(&new), &hash) {
                        return Err(Refusal::SamePassword);
                    }
                } else if !current.is_some_and(|c| password_matches(&c, &hash)) {
                    return Err(Refusal::WrongPassword);
                }
                hash_password(&new)
            })
            .await??;
        let now = self.clock.now();
        let changed = self
            .store
            .change_password(member.id, &old_hash, &new_hash, &sha256(token), now)
            .await?;
        changed.then_some(()).ok_or(Refusal::SessionEnded)
    }
}

/// 256 random bits, in hexadecimal.
fn new_token() -> Result<String, Refusal> {
    Ok(random::<32>()?.iter().map(|b| format!("{b:02x}")).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, mpsc};
    use std::time::Duration;
    use steadyinvest_store::testing::TestDatabase;

    #[tokio::test]
    async fn a_client_who_disconnects_does_not_free_the_slot_of_running_work() {
        let db = TestDatabase::create().await;
        let services = Services::new(
            db.store().await,
            Arc::new(crate::SystemClock),
            db.private_folder.clone(),
            "http://127.0.0.1:9",
        )
        .unwrap();
        let place = services.sign_in_queue.clone().try_acquire_owned().unwrap();
        let queue = services.sign_in_queue.available_permits();
        let (finish, wait) = mpsc::channel::<()>();
        let (started, running) = tokio::sync::oneshot::channel();
        let request = services.password_work(Some(place), move || {
            started.send(()).unwrap();
            wait.recv().unwrap();
        });
        tokio::select! {
            _ = request => panic!("the work waits"),
            _ = running => {} // the request is dropped here, as after a disconnection
        }
        assert_eq!(services.password_slots.available_permits(), 1);
        assert_eq!(services.sign_in_queue.available_permits(), queue);
        finish.send(()).unwrap();
        while services.password_slots.available_permits() < 2 {
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
        assert_eq!(services.sign_in_queue.available_permits(), queue + 1);
        db.remove().await;
    }

    #[test]
    fn ten_failures_within_the_window_block_for_one_window() {
        let t = |min: i64| Timestamp::UNIX_EPOCH + SignedDuration::from_mins(min);
        let one_a_minute: Vec<_> = (0..10).rev().map(t).collect();
        let blocked = |f: &[Timestamp], now| blocked_until(f, now).is_some();
        assert!(!blocked(&one_a_minute[1..], t(9)), "nine do not block");
        assert!(blocked(&one_a_minute, t(9)));
        assert!(blocked(&one_a_minute, t(23)));
        assert!(!blocked(&one_a_minute, t(24)), "15 minutes after the tenth");
        let slow: Vec<_> = (0..10).rev().map(|i| t(i * 2)).collect();
        assert!(!blocked(&slow, t(18)), "ten in 18 minutes do not block");
        assert_eq!(minutes_until(t(24), t(9)), 15);
        let second = SignedDuration::from_secs(1);
        assert_eq!(minutes_until(t(24), t(23) + second), 1);
        assert_eq!(minutes_until(t(24), t(24) - second), 1);
    }

    #[test]
    fn names_are_unique_whatever_their_case_and_spaces() {
        let (name, key) = checked_name("  Anna   Müller ").unwrap();
        assert_eq!(
            (name.as_str(), key.as_str()),
            ("Anna Müller", "anna müller")
        );
        for bad in ["", "   ", &"x".repeat(61), "a\u{0}b"] {
            assert!(checked_name(bad).is_err(), "{bad:?}");
        }
        assert!(
            checked_name(&"é".repeat(60)).is_ok(),
            "characters, not bytes"
        );
    }

    #[test]
    fn the_setup_code_is_easy_to_copy_and_exact() {
        let code = SetupCode::random().unwrap();
        let shown = code.shown();
        assert_eq!(shown.len(), 23);
        assert!(code.is(&shown));
        assert!(code.is(&shown.to_lowercase().replace('-', " ")));
        assert!(!code.is(&shown[1..]));
        assert!(!code.is(""));
        assert_ne!(shown, SetupCode::random().unwrap().shown());
    }
}
