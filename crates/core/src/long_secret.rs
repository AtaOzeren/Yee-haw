//! Secrets longer than one item of a system's secret store may be. The Windows Credential
//! Manager takes 2,560 bytes, and on macOS a longer value would have to be passed as an argument,
//! where other programs can read it. A ChatGPT login is about 4,000 bytes.

use crate::{
    Error, Result, hex,
    platform::{SecretItem, SecretStore},
};
use sha2::{Digest, Sha256};

/// With its header and encoded in hex, a part of this size still fits everywhere.
const MAX_PART_BYTES: usize = 1700;
const CHECKSUM_LENGTH: usize = 16;

/// One secret in numbered items. Every part names the whole it belongs to, so parts of an old and
/// a new value are never put together.
pub(crate) struct LongSecret<'a> {
    store: &'a dyn SecretStore,
    item: SecretItem,
}

/// A part looks like `2/3 0123456789abcdef <text>`.
struct Part<'t> {
    count: usize,
    checksum: &'t str,
    text: &'t str,
}

impl<'a> LongSecret<'a> {
    pub fn new(store: &'a dyn SecretStore, item: SecretItem) -> Self {
        Self { store, item }
    }

    pub fn read(&self) -> Result<Option<String>> {
        let Some(first) = self.read_part(1)? else {
            return Ok(None);
        };
        let first = parse(&first, 1).ok_or_else(|| self.damaged())?;
        let mut whole = first.text.to_owned();
        for number in 2..=first.count {
            let next = self.read_part(number)?.ok_or_else(|| self.damaged())?;
            let part = parse(&next, number)
                .filter(|part| part.checksum == first.checksum)
                .ok_or_else(|| self.damaged())?;
            whole.push_str(part.text);
        }
        if checksum(&whole) == first.checksum {
            Ok(Some(whole))
        } else {
            Err(self.damaged())
        }
    }

    pub fn write(&self, value: &str) -> Result<()> {
        let texts = split(value);
        let checksum = checksum(value);
        let count = texts.len();
        for (number, text) in (1..).zip(&texts) {
            self.store.write(
                &self.part_item(number),
                &format!("{number}/{count} {checksum} {text}"),
            )?;
        }
        self.delete_from(count + 1)
    }

    pub fn delete(&self) -> Result<()> {
        self.delete_from(1)
    }

    /// Last part first, so that what an interrupted deletion leaves can be found again.
    fn delete_from(&self, first: usize) -> Result<()> {
        let mut end = first;
        while self.read_part(end)?.is_some() {
            end += 1;
        }
        (first..end)
            .rev()
            .try_for_each(|number| self.store.delete(&self.part_item(number)))
    }

    fn read_part(&self, number: usize) -> Result<Option<String>> {
        self.store.read(&self.part_item(number))
    }

    fn part_item(&self, number: usize) -> SecretItem {
        let mut item = self.item.clone();
        if number > 1 {
            item.service = format!("{} ({number})", item.service);
        }
        item
    }

    fn damaged(&self) -> Error {
        Error::format(
            format!("the saved item '{}'", self.item.service),
            &"it is damaged; remove the account in Yee-haw and add it again",
        )
    }
}

fn parse(part: &str, number: usize) -> Option<Part<'_>> {
    let mut fields = part.splitn(3, ' ');
    let (found, count) = fields.next()?.split_once('/')?;
    if found.parse() != Ok(number) {
        return None;
    }
    Some(Part {
        count: count.parse().ok()?,
        checksum: fields.next()?,
        text: fields.next()?,
    })
}

/// At least one part, even for an empty value.
fn split(value: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut rest = value;
    loop {
        let (part, after) = rest.split_at(rest.floor_char_boundary(MAX_PART_BYTES));
        parts.push(part);
        if after.is_empty() {
            return parts;
        }
        rest = after;
    }
}

fn checksum(value: &str) -> String {
    let mut digest = hex::encode(&Sha256::digest(value.as_bytes()));
    digest.truncate(CHECKSUM_LENGTH);
    digest
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::FakeSecrets;

    fn item(service: &str) -> SecretItem {
        SecretItem {
            service: service.to_owned(),
            account: "tester".to_owned(),
        }
    }

    fn secret(store: &FakeSecrets) -> LongSecret<'_> {
        LongSecret::new(store, item("login"))
    }

    #[test]
    fn values_of_every_length_come_back() {
        let store = FakeSecrets::default();
        let secret = secret(&store);
        assert_eq!(secret.read().unwrap(), None);
        for length in [
            0,
            1,
            MAX_PART_BYTES - 1,
            MAX_PART_BYTES,
            MAX_PART_BYTES + 1,
            9_999,
        ] {
            let value = "x".repeat(length);
            secret.write(&value).unwrap();
            assert_eq!(secret.read().unwrap(), Some(value), "{length}");
        }
    }

    #[test]
    fn letters_are_never_cut_in_half() {
        let store = FakeSecrets::default();
        let value = format!("x{}", "ğ".repeat(3 * MAX_PART_BYTES));
        secret(&store).write(&value).unwrap();
        assert_eq!(secret(&store).read().unwrap(), Some(value));
    }

    #[test]
    fn every_part_fits_the_smallest_store() {
        const WINDOWS_LIMIT: usize = 2560;
        const MACOS_LINE: usize = 4032;
        const MACOS_LINE_WITHOUT_VALUE: usize = 250;

        let store = FakeSecrets::default();
        secret(&store).write(&"x".repeat(200_000)).unwrap();
        for value in store.values() {
            assert!(value.len() <= WINDOWS_LIMIT, "{}", value.len());
            assert!(2 * value.len() + MACOS_LINE_WITHOUT_VALUE <= MACOS_LINE);
        }
    }

    #[test]
    fn a_shorter_value_leaves_nothing_of_the_longer_one() {
        let store = FakeSecrets::default();
        secret(&store)
            .write(&"x".repeat(4 * MAX_PART_BYTES))
            .unwrap();
        assert_eq!(store.values().len(), 4);

        secret(&store).write("short").unwrap();

        assert_eq!(store.values().len(), 1);
        assert_eq!(secret(&store).read().unwrap().as_deref(), Some("short"));
    }

    #[test]
    fn deleting_removes_every_part() {
        let store = FakeSecrets::default();
        secret(&store)
            .write(&"x".repeat(3 * MAX_PART_BYTES))
            .unwrap();
        secret(&store).delete().unwrap();
        assert_eq!(store.values(), Vec::<String>::new());
        secret(&store).delete().unwrap();
    }

    #[test]
    fn parts_of_two_values_are_never_put_together() {
        let store = FakeSecrets::default();
        let long = |letter: &str| letter.repeat(2 * MAX_PART_BYTES);
        secret(&store).write(&long("a")).unwrap();
        store.fail_writes_to("login (2)");

        assert!(secret(&store).write(&long("b")).is_err());

        assert!(matches!(secret(&store).read(), Err(Error::Format { .. })));
    }

    #[test]
    fn a_missing_or_foreign_part_is_damage() {
        let store = FakeSecrets::default();
        secret(&store)
            .write(&"x".repeat(2 * MAX_PART_BYTES))
            .unwrap();
        store.delete(&item("login (2)")).unwrap();
        assert!(secret(&store).read().is_err());
        for foreign in ["{}", "", "1/x y z", "2/2 abc text", "1/1 wrong text"] {
            store.set(&item("login"), foreign);
            assert!(secret(&store).read().is_err(), "{foreign}");
        }
    }
}
