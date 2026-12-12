use crate::{Error, Result, fs_util};
use serde_json::{Map, Value};
use std::{
    ffi::OsString,
    fs, io,
    path::{Path, PathBuf},
    thread,
    time::{Duration, Instant},
};

const ACCOUNT_KEY: &str = "oauthAccount";
const EMAIL_KEY: &str = "emailAddress";
/// Claude Code bundles proper-lockfile, which marks a file as busy by creating a `<file>.lock`
/// folder and treats a lock older than 10 seconds as abandoned. Yee-haw follows the same rules.
const LOCK_STALE_AFTER: Duration = Duration::from_secs(10);
const LOCK_WAIT: Duration = Duration::from_secs(2);
const LOCK_POLL: Duration = Duration::from_millis(20);

/// Claude Code's settings file (`~/.claude.json`). Yee-haw only ever changes `oauthAccount`,
/// the profile of the logged-in Claude account.
pub(crate) struct ConfigFile {
    path: PathBuf,
    lock_wait: Duration,
}

impl ConfigFile {
    pub fn new(path: &Path) -> Self {
        Self {
            path: path.to_path_buf(),
            lock_wait: LOCK_WAIT,
        }
    }

    pub fn read_account(&self) -> Result<Option<Value>> {
        Ok(self
            .read_document()?
            .and_then(|mut document| document.shift_remove(ACCOUNT_KEY)))
    }

    /// Holds the file's lock while it re-reads, changes and writes it, so a concurrent writer
    /// that honours the lock can neither lose Yee-haw's change nor have its own lost.
    pub fn write_account(&self, account: Option<&Value>) -> Result<()> {
        let lock = self.lock()?;
        self.replace_account(account)?;
        lock.release()
    }

    fn replace_account(&self, account: Option<&Value>) -> Result<()> {
        let mut document = match (self.read_document()?, account) {
            (None, None) => return Ok(()),
            (None, Some(_)) => Map::new(),
            (Some(document), _) => document,
        };
        match account {
            Some(account) => {
                document.insert(ACCOUNT_KEY.to_owned(), account.clone());
            }
            None => {
                document.shift_remove(ACCOUNT_KEY);
            }
        }
        let text = serde_json::to_string_pretty(&Value::Object(document))
            .map_err(|error| Error::format(self.path.display().to_string(), &error))?;
        fs_util::write_atomically(&self.real_path()?, text.as_bytes())
    }

    fn read_document(&self) -> Result<Option<Map<String, Value>>> {
        let Some(text) = fs_util::read_optional(&self.path)? else {
            return Ok(None);
        };
        match serde_json::from_str(&text) {
            Ok(Value::Object(document)) => Ok(Some(document)),
            Ok(_) => Err(Error::format(
                self.path.display().to_string(),
                &"it is not a JSON object",
            )),
            Err(error) => Err(Error::format(self.path.display().to_string(), &error)),
        }
    }

    /// Writing through a symlinked settings file must update its target, not replace the link;
    /// a link whose target is gone is an error rather than something to overwrite.
    fn real_path(&self) -> Result<PathBuf> {
        match fs::symlink_metadata(&self.path) {
            Ok(metadata) if metadata.is_symlink() => {
                fs::canonicalize(&self.path).map_err(Error::io_at("following the link", &self.path))
            }
            _ => Ok(self.path.clone()),
        }
    }

    fn lock(&self) -> Result<ConfigLock> {
        let mut path = OsString::from(self.path.as_os_str());
        path.push(".lock");
        let path = PathBuf::from(path);
        let deadline = Instant::now() + self.lock_wait;
        loop {
            match fs::create_dir(&path) {
                Ok(()) => return Ok(ConfigLock { path, held: true }),
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
                Err(error) => return Err(Error::io_at("locking", &self.path)(error)),
            }
            if !is_fresh_lock(&path) {
                remove_abandoned_lock(&path)?;
                continue;
            }
            if Instant::now() >= deadline {
                return Err(Error::Inconsistent(format!(
                    "Claude Code is busy writing {}; try again in a moment",
                    self.path.display()
                )));
            }
            thread::sleep(LOCK_POLL);
        }
    }
}

/// The `<file>.lock` folder Yee-haw created; removing it lets others write again.
struct ConfigLock {
    path: PathBuf,
    held: bool,
}

impl ConfigLock {
    fn release(mut self) -> Result<()> {
        self.held = false;
        fs::remove_dir(&self.path).map_err(Error::io_at("unlocking", &self.path))
    }
}

impl Drop for ConfigLock {
    /// Still held only when the write failed: that error is the one reported, and a lock left
    /// behind is treated as abandoned after 10 seconds.
    fn drop(&mut self) {
        if self.held {
            let _ = fs::remove_dir(&self.path);
        }
    }
}

fn is_fresh_lock(lock: &Path) -> bool {
    fs::metadata(lock)
        .and_then(|metadata| metadata.modified())
        .is_ok_and(|modified| modified.elapsed().is_ok_and(|age| age < LOCK_STALE_AFTER))
}

/// Someone else may remove it at the same moment, which is fine.
fn remove_abandoned_lock(lock: &Path) -> Result<()> {
    let removed = match fs::symlink_metadata(lock) {
        Ok(metadata) if metadata.is_dir() => fs::remove_dir(lock),
        Ok(_) => fs::remove_file(lock),
        Err(error) => Err(error),
    };
    match removed {
        Err(error) if error.kind() != io::ErrorKind::NotFound => {
            Err(Error::io_at("removing the abandoned lock", lock)(error))
        }
        _ => Ok(()),
    }
}

pub(crate) fn email(account: &Value) -> Option<&str> {
    account.get(EMAIL_KEY)?.as_str()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::time::SystemTime;

    const SETTINGS: &str = "{\n  \"numStartups\": 3,\n  \"oauthAccount\": {\n    \"emailAddress\": \"a@example.com\"\n  },\n  \"projects\": {}\n}";

    fn settings_file() -> (tempfile::TempDir, ConfigFile) {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join(".claude.json");
        fs::write(&path, SETTINGS).unwrap();
        let file = ConfigFile::new(&path);
        (folder, file)
    }

    #[test]
    fn reads_account_and_its_email() {
        let (_folder, file) = settings_file();
        let account = file.read_account().unwrap().unwrap();
        assert_eq!(email(&account), Some("a@example.com"));
    }

    #[test]
    fn replacing_account_keeps_other_settings_in_place() {
        let (_folder, file) = settings_file();
        file.write_account(Some(&json!({"emailAddress": "b@example.com"})))
            .unwrap();
        let written = fs::read_to_string(&file.path).unwrap();
        assert_eq!(written, SETTINGS.replace("a@example.com", "b@example.com"));
    }

    #[test]
    fn removing_account_keeps_other_settings_in_place() {
        let (_folder, file) = settings_file();
        file.write_account(None).unwrap();
        assert_eq!(
            fs::read_to_string(&file.path).unwrap(),
            "{\n  \"numStartups\": 3,\n  \"projects\": {}\n}"
        );
        assert!(file.read_account().unwrap().is_none());
    }

    #[test]
    fn missing_file_stays_missing_when_there_is_no_account() {
        let folder = tempfile::tempdir().unwrap();
        let file = ConfigFile::new(&folder.path().join(".claude.json"));
        file.write_account(None).unwrap();
        assert!(!file.path.exists());
    }

    #[test]
    fn missing_file_is_created_for_an_account() {
        let folder = tempfile::tempdir().unwrap();
        let file = ConfigFile::new(&folder.path().join(".claude.json"));
        file.write_account(Some(&json!({"emailAddress": "a@example.com"})))
            .unwrap();
        assert!(file.read_account().unwrap().is_some());
    }

    #[test]
    fn malformed_file_is_refused() {
        let (_folder, file) = settings_file();
        fs::write(&file.path, "[]").unwrap();
        assert!(file.read_account().is_err());
        assert!(file.write_account(None).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn symlinked_settings_file_stays_a_symlink() {
        let (folder, file) = settings_file();
        let link = folder.path().join("linked.json");
        std::os::unix::fs::symlink(&file.path, &link).unwrap();

        ConfigFile::new(&link).write_account(None).unwrap();

        assert!(fs::symlink_metadata(&link).unwrap().is_symlink());
        assert!(file.read_account().unwrap().is_none());
    }

    #[test]
    fn fresh_lock_blocks_writing() {
        let (folder, mut file) = settings_file();
        file.lock_wait = Duration::from_millis(30);
        fs::create_dir(folder.path().join(".claude.json.lock")).unwrap();
        assert!(matches!(
            file.write_account(None),
            Err(Error::Inconsistent(_))
        ));
    }

    #[test]
    fn abandoned_lock_is_replaced() {
        let (folder, file) = settings_file();
        let lock_path = folder.path().join(".claude.json.lock");
        let lock = fs::File::create(&lock_path).unwrap();
        lock.set_modified(SystemTime::now() - Duration::from_secs(60))
            .unwrap();

        file.write_account(None).unwrap();

        assert!(file.read_account().unwrap().is_none());
        assert!(!lock_path.exists());
    }

    #[test]
    fn lock_is_released_after_writing() {
        let (folder, file) = settings_file();
        file.write_account(None).unwrap();
        assert!(!folder.path().join(".claude.json.lock").exists());
    }

    #[test]
    fn lock_is_released_after_a_failed_write() {
        let (folder, file) = settings_file();
        fs::write(&file.path, "[]").unwrap();
        assert!(file.write_account(None).is_err());
        assert!(!folder.path().join(".claude.json.lock").exists());
    }

    #[cfg(unix)]
    #[test]
    fn broken_symlink_is_not_overwritten() {
        let folder = tempfile::tempdir().unwrap();
        let link = folder.path().join(".claude.json");
        std::os::unix::fs::symlink(folder.path().join("gone.json"), &link).unwrap();

        let outcome = ConfigFile::new(&link).write_account(Some(&json!({"emailAddress": "a"})));

        assert!(outcome.is_err());
        assert!(fs::symlink_metadata(&link).unwrap().is_symlink());
    }
}
