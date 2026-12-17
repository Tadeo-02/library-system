//! The app lock (`docs/negocio/access.md`): one shared password per PC, against people from outside the
//! shop. There are no users or roles. The app opens locked, and every command but these refuses to run
//! until the password is typed. The sync thread never goes through a command, so it keeps sending.

use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

use argon2::Argon2;
use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};

/// Next to the database, not in it: restoring a backup or going online never changes the password (rule 2).
const FILE: &str = "access.json";
/// Rule 3.
const MIN_CHARS: usize = 6;
/// Rule 6: after this many wrong tries in a row, wait this many seconds.
const MAX_TRIES: u32 = 5;
const WAIT_SECS: u64 = 30;
/// No 0/O or 1/I, which are easy to mix up on paper.
const CODE_ALPHABET: &[u8; 32] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";

pub const LOCKED: &str = "La sesión está cerrada. Escribí la contraseña para entrar.";
const BROKEN: &str =
    "No se pudo leer la contraseña de esta PC (access.json). Pedí ayuda a quien mantiene la app.";

/// What `access.json` keeps: only hashes, never the password or the code (rule 2).
#[derive(Serialize, Deserialize, Clone)]
struct Stored {
    password: String,
    recovery: String,
    /// Wrong tries in a row (rule 6). In the file, so closing the app doesn't start the count again.
    #[serde(default)]
    failures: u32,
    /// Unix seconds before the next try is allowed.
    #[serde(default)]
    wait_until: Option<u64>,
}

impl Stored {
    fn new(password: &str, code: &str) -> Result<Self> {
        Ok(Stored {
            password: hash(password)?,
            recovery: hash(&normalize_code(code))?,
            failures: 0,
            wait_until: None,
        })
    }

    /// A wait longer than the wait itself means the clock was set back: then there is no wait, so the
    /// app is never stuck for hours.
    fn wait_left(&self, now: u64) -> u64 {
        match self.wait_until.map(|until| until.saturating_sub(now)) {
            Some(left) if left <= WAIT_SECS => left,
            _ => 0,
        }
    }
}

pub struct Lock {
    dir: PathBuf,
    state: Mutex<State>,
}

struct State {
    /// `Ok(None)`: no password yet. `Err`: the file is there but can't be read; the app stays locked.
    stored: std::result::Result<Option<Stored>, ()>,
    unlocked: bool,
}

#[derive(Serialize, Debug, PartialEq)]
pub struct Status {
    pub has_password: bool,
    pub locked: bool,
    /// Seconds left before the next try is allowed (rule 6).
    pub wait_seconds: u64,
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

impl Lock {
    /// Always opens locked (rule 1).
    pub fn new(dir: PathBuf) -> Self {
        let stored = match std::fs::read_to_string(dir.join(FILE)) {
            Ok(text) => serde_json::from_str(&text).map(Some).map_err(|e| {
                log::error!("{FILE}: {e}");
            }),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => {
                log::error!("{FILE}: {e}");
                Err(())
            }
        };
        Lock {
            dir,
            state: Mutex::new(State {
                stored,
                unlocked: false,
            }),
        }
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        // Plain values: a panic can't leave them half-written.
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn status(&self) -> Status {
        self.status_at(now_secs())
    }

    fn status_at(&self, now: u64) -> Status {
        let s = self.lock();
        Status {
            has_password: !matches!(s.stored, Ok(None)),
            locked: !s.unlocked,
            wait_seconds: match &s.stored {
                Ok(Some(st)) => st.wait_left(now),
                _ => 0,
            },
        }
    }

    /// Every command that shows or changes data calls this first.
    pub fn check(&self) -> Result<()> {
        if self.lock().unlocked {
            Ok(())
        } else {
            Err(Error::Invalid(LOCKED.into()))
        }
    }

    /// The first time the app opens (rule 3). Returns the recovery code, shown once (rule 8).
    pub fn create(&self, password: &str) -> Result<String> {
        let mut s = self.lock();
        match s.stored {
            Ok(None) => {}
            Ok(Some(_)) => return Err(Error::Invalid("Esta PC ya tiene contraseña.".into())),
            Err(()) => return Err(Error::Invalid(BROKEN.into())),
        }
        check_new(password)?;
        let code = new_code();
        self.save(&mut s, Stored::new(password, &code)?)?;
        s.unlocked = true;
        Ok(code)
    }

    pub fn unlock(&self, password: &str) -> Result<()> {
        self.unlock_at(password, now_secs())
    }

    fn unlock_at(&self, password: &str, now: u64) -> Result<()> {
        let mut s = self.lock();
        self.try_hash(
            &mut s,
            now,
            password,
            |h| &h.password,
            "Contraseña incorrecta.",
        )?;
        s.unlocked = true;
        Ok(())
    }

    /// "Cerrar sesión" (rule 4). The screens stay as they are underneath, cart included (rule 5).
    pub fn close(&self) {
        self.lock().unlocked = false;
    }

    /// Needs the current password (rule 7).
    pub fn change(&self, current: &str, new: &str) -> Result<()> {
        self.change_at(current, new, now_secs())
    }

    fn change_at(&self, current: &str, new: &str, now: u64) -> Result<()> {
        self.check()?;
        check_new(new)?;
        let mut s = self.lock();
        let mut st = self.try_hash(
            &mut s,
            now,
            current,
            |h| &h.password,
            "La contraseña actual no es correcta.",
        )?;
        st.password = hash(new)?;
        self.save(&mut s, st)
    }

    /// Forgotten password (rule 8): the code sets a new password and stops working. Returns the new code.
    pub fn recover(&self, code: &str, new: &str) -> Result<String> {
        self.recover_at(code, new, now_secs())
    }

    fn recover_at(&self, code: &str, new: &str, now: u64) -> Result<String> {
        check_new(new)?;
        let mut s = self.lock();
        self.try_hash(
            &mut s,
            now,
            &normalize_code(code),
            |h| &h.recovery,
            "El código no es correcto.",
        )?;
        let next = new_code();
        self.save(&mut s, Stored::new(new, &next)?)?;
        s.unlocked = true;
        Ok(next)
    }

    /// Check a password or a code against one of the hashes, counting wrong tries (rule 6). Returns what is
    /// stored when it matches; a wrong one is an error with `wrong` as its message.
    fn try_hash(
        &self,
        s: &mut State,
        now: u64,
        typed: &str,
        pick: fn(&Stored) -> &String,
        wrong: &str,
    ) -> Result<Stored> {
        let mut st = match &s.stored {
            Ok(Some(st)) => st.clone(),
            Ok(None) => {
                return Err(Error::Invalid(
                    "Esta PC todavía no tiene contraseña.".into(),
                ));
            }
            Err(()) => return Err(Error::Invalid(BROKEN.into())),
        };
        let left = st.wait_left(now);
        if left > 0 {
            return Err(Error::Invalid(wait_message(left)));
        }
        if verify(typed, pick(&st)) {
            if st.failures > 0 || st.wait_until.is_some() {
                st.failures = 0;
                st.wait_until = None;
                // A right password still opens the app if the count can't be written.
                if let Err(e) = self.save(s, st.clone()) {
                    log::error!("{FILE}: {e}");
                }
            }
            return Ok(st);
        }
        st.failures += 1;
        let message = if st.failures >= MAX_TRIES {
            st.failures = 0;
            st.wait_until = Some(now + WAIT_SECS);
            format!("{wrong} {}", wait_message(WAIT_SECS))
        } else {
            wrong.to_string()
        };
        // If the count can't be written, the wrong try still fails and still counts until the app closes.
        if let Err(e) = self.save(s, st.clone()) {
            log::error!("{FILE}: {e}");
            s.stored = Ok(Some(st));
        }
        Err(Error::Invalid(message))
    }

    fn save(&self, s: &mut State, stored: Stored) -> Result<()> {
        let path = self.dir.join(FILE);
        let tmp = self.dir.join(format!("{FILE}.tmp"));
        let text =
            serde_json::to_string_pretty(&stored).map_err(|e| Error::Invalid(e.to_string()))?;
        // Written whole or not at all.
        std::fs::write(&tmp, text)?;
        std::fs::rename(&tmp, &path)?;
        s.stored = Ok(Some(stored));
        Ok(())
    }
}

fn wait_message(secs: u64) -> String {
    format!("Hubo 5 intentos mal seguidos: esperá {secs} segundos para probar de nuevo.")
}

fn check_new(password: &str) -> Result<()> {
    if password.chars().count() < MIN_CHARS {
        return Err(Error::Invalid(format!(
            "La contraseña tiene que tener al menos {MIN_CHARS} caracteres."
        )));
    }
    Ok(())
}

fn hash(text: &str) -> Result<String> {
    // A v4 UUID is 122 random bits from the OS, plenty for a salt.
    let salt = SaltString::encode_b64(uuid::Uuid::new_v4().as_bytes())
        .map_err(|e| Error::Invalid(e.to_string()))?;
    Argon2::default()
        .hash_password(text.as_bytes(), &salt)
        .map(|h| h.to_string())
        .map_err(|e| Error::Invalid(e.to_string()))
}

fn verify(text: &str, stored: &str) -> bool {
    PasswordHash::new(stored).is_ok_and(|h| {
        Argon2::default()
            .verify_password(text.as_bytes(), &h)
            .is_ok()
    })
}

/// 16 characters in groups of 4, like `ABCD-EFGH-JKLM-NPQR`: about 80 random bits.
fn new_code() -> String {
    let mut out = String::new();
    for (i, b) in uuid::Uuid::new_v4().as_bytes().iter().enumerate() {
        if i > 0 && i % 4 == 0 {
            out.push('-');
        }
        // The low 5 bits of every byte of a v4 UUID are random except one bit of byte 6.
        out.push(CODE_ALPHABET[(b & 31) as usize] as char);
    }
    out
}

/// What was written on paper may come back in lower case, with spaces or without dashes.
fn normalize_code(code: &str) -> String {
    code.chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_uppercase())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct Dir(PathBuf);
    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn setup() -> (Dir, PathBuf) {
        static N: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "libsys-lock-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        (Dir(dir.clone()), dir)
    }

    fn message(r: Result<impl std::fmt::Debug>) -> String {
        r.unwrap_err().to_string()
    }

    #[test]
    fn opens_locked_and_asks_for_a_first_password() {
        let (_d, dir) = setup();
        let lock = Lock::new(dir);
        let st = lock.status();
        assert!(!st.has_password && st.locked);
        assert_eq!(message(lock.check()), LOCKED);
    }

    #[test]
    fn first_password_needs_six_characters_and_unlocks() {
        let (_d, dir) = setup();
        let lock = Lock::new(dir);
        assert!(message(lock.create("12345")).contains("al menos 6"));
        // Six characters, not six bytes.
        let code = lock.create("ñandú!").unwrap();
        assert_eq!(code.len(), 19);
        assert!(lock.check().is_ok());
        assert!(message(lock.create("otra-clave")).contains("ya tiene"));
    }

    #[test]
    fn keeps_only_hashes_next_to_the_database_and_reopens_locked() {
        let (_d, dir) = setup();
        let code = Lock::new(dir.clone()).create("secreto1").unwrap();
        let text = std::fs::read_to_string(dir.join(FILE)).unwrap();
        assert!(!text.contains("secreto1"));
        assert!(!text.contains(&normalize_code(&code)));
        assert!(text.contains("$argon2"));

        let again = Lock::new(dir);
        assert!(again.status().has_password && again.status().locked);
        assert!(message(again.unlock("secreto2")).contains("incorrecta"));
        again.unlock("secreto1").unwrap();
        assert!(again.check().is_ok());
    }

    #[test]
    fn closing_the_session_locks_again() {
        let (_d, dir) = setup();
        let lock = Lock::new(dir);
        lock.create("secreto1").unwrap();
        lock.close();
        assert_eq!(message(lock.check()), LOCKED);
    }

    #[test]
    fn waits_30_seconds_after_5_wrong_tries() {
        let (_d, dir) = setup();
        let lock = Lock::new(dir);
        lock.create("secreto1").unwrap();
        lock.close();
        let t0 = now_secs();
        for _ in 0..4 {
            assert_eq!(message(lock.unlock_at("mal", t0)), "Contraseña incorrecta.");
        }
        assert!(message(lock.unlock_at("mal", t0)).contains("esperá 30 segundos"));
        assert_eq!(lock.status_at(t0).wait_seconds, 30);
        // Even the right password waits.
        assert!(message(lock.unlock_at("secreto1", t0 + 10)).contains("20 segundos"));
        assert_eq!(message(lock.check()), LOCKED);
        lock.unlock_at("secreto1", t0 + WAIT_SECS).unwrap();
        assert!(lock.check().is_ok());
    }

    #[test]
    fn the_wait_survives_closing_the_app() {
        let (_d, dir) = setup();
        let lock = Lock::new(dir.clone());
        lock.create("secreto1").unwrap();
        lock.close();
        let t0 = now_secs();
        for _ in 0..5 {
            lock.unlock_at("mal", t0).unwrap_err();
        }
        let again = Lock::new(dir.clone());
        assert_eq!(again.status_at(t0 + 5).wait_seconds, 25);
        assert!(message(again.unlock_at("secreto1", t0 + 5)).contains("esperá"));
        // Four wrong tries, then the app is closed: the fifth still makes it wait.
        again.unlock_at("secreto1", t0 + WAIT_SECS).unwrap();
        again.close();
        for _ in 0..4 {
            again.unlock_at("mal", t0 + WAIT_SECS).unwrap_err();
        }
        let third = Lock::new(dir);
        assert!(message(third.unlock_at("mal", t0 + WAIT_SECS)).contains("esperá 30"));
    }

    #[test]
    fn a_clock_set_back_never_leaves_the_app_waiting() {
        let (_d, dir) = setup();
        let lock = Lock::new(dir);
        lock.create("secreto1").unwrap();
        lock.close();
        let t0 = now_secs();
        for _ in 0..5 {
            lock.unlock_at("mal", t0).unwrap_err();
        }
        assert_eq!(lock.status_at(t0 + 10).wait_seconds, 20);
        // An hour back: no wait at all, and the right password opens.
        assert_eq!(lock.status_at(t0 - 3600).wait_seconds, 0);
        lock.unlock_at("secreto1", t0 - 3600).unwrap();
    }

    #[test]
    fn a_wrong_current_password_counts_too() {
        let (_d, dir) = setup();
        let lock = Lock::new(dir);
        lock.create("secreto1").unwrap();
        let t0 = now_secs();
        for _ in 0..4 {
            lock.change_at("mal", "secreto2", t0).unwrap_err();
        }
        assert!(message(lock.change_at("mal", "secreto2", t0)).contains("esperá"));
        assert!(message(lock.change_at("secreto1", "secreto2", t0)).contains("esperá"));
    }

    #[test]
    fn a_right_try_starts_the_count_again() {
        let (_d, dir) = setup();
        let lock = Lock::new(dir);
        lock.create("secreto1").unwrap();
        lock.close();
        let t0 = now_secs();
        for _ in 0..4 {
            lock.unlock_at("mal", t0).unwrap_err();
        }
        lock.unlock_at("secreto1", t0).unwrap();
        lock.close();
        assert_eq!(message(lock.unlock_at("mal", t0)), "Contraseña incorrecta.");
    }

    #[test]
    fn wrong_recovery_codes_count_too() {
        let (_d, dir) = setup();
        let lock = Lock::new(dir);
        lock.create("secreto1").unwrap();
        lock.close();
        let t0 = now_secs();
        for _ in 0..4 {
            lock.recover_at("AAAA-AAAA-AAAA-AAAA", "nueva-clave", t0)
                .unwrap_err();
        }
        assert!(
            message(lock.recover_at("AAAA-AAAA-AAAA-AAAA", "nueva-clave", t0)).contains("esperá")
        );
        assert!(message(lock.unlock_at("secreto1", t0)).contains("esperá"));
    }

    #[test]
    fn changing_needs_the_current_password() {
        let (_d, dir) = setup();
        let lock = Lock::new(dir.clone());
        lock.create("secreto1").unwrap();
        assert!(message(lock.change("mal", "secreto2")).contains("actual"));
        assert!(message(lock.change("secreto1", "corta")).contains("al menos 6"));
        lock.change("secreto1", "secreto2").unwrap();
        let again = Lock::new(dir);
        again.unlock("secreto1").unwrap_err();
        again.unlock("secreto2").unwrap();
    }

    #[test]
    fn changing_needs_an_open_session() {
        let (_d, dir) = setup();
        let lock = Lock::new(dir);
        lock.create("secreto1").unwrap();
        lock.close();
        assert_eq!(message(lock.change("secreto1", "secreto2")), LOCKED);
    }

    #[test]
    fn recovery_code_works_once_and_gives_a_new_one() {
        let (_d, dir) = setup();
        let lock = Lock::new(dir.clone());
        let code = lock.create("secreto1").unwrap();
        lock.close();
        // As written on paper: lower case, spaces.
        let typed = code.to_lowercase().replace('-', " ");
        let next = lock.recover(&typed, "secreto2").unwrap();
        assert_ne!(next, code);
        assert!(lock.check().is_ok());
        lock.close();
        assert!(message(lock.recover(&code, "secreto3")).contains("código"));
        let again = Lock::new(dir);
        again.unlock("secreto2").unwrap();
        again.close();
        again.recover(&next, "secreto3").unwrap();
    }

    #[test]
    fn a_damaged_file_never_opens_the_app_until_it_is_deleted() {
        let (_d, dir) = setup();
        std::fs::write(dir.join(FILE), "not json").unwrap();
        let lock = Lock::new(dir.clone());
        assert!(lock.status().has_password && lock.status().locked);
        assert!(message(lock.create("secreto1")).contains("access.json"));
        assert!(message(lock.unlock("secreto1")).contains("access.json"));
        assert!(message(lock.recover("AAAA-AAAA-AAAA-AAAA", "secreto1")).contains("access.json"));
        assert_eq!(message(lock.check()), LOCKED);
        // Rule 9: whoever maintains the app deletes the file, and the app asks for a new password.
        std::fs::remove_file(dir.join(FILE)).unwrap();
        let fresh = Lock::new(dir);
        assert!(!fresh.status().has_password);
        fresh.create("secreto1").unwrap();
    }
}
