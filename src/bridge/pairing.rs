//! The secret a phone needs to pair with this bridge.

use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;

use rand::RngExt;
use rs_matter::sc::pase::{Spake2pVerifierPassword, Spake2pVerifierPasswordRef};
use rs_matter::{BasicCommData, DevCommData};
use serde::{Deserialize, Serialize};

use super::BridgeError;

/// Every installation makes up its own passcode and keeps it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PairingSecret {
    passcode: u32,
    /// Tells this bridge apart from other devices that wait for pairing.
    discriminator: u16,
}

impl PairingSecret {
    pub fn load_or_create(file: &Path) -> Result<Self, BridgeError> {
        Self::load(file)
            .and_then(|existing| existing.map_or_else(|| Self::create(file), Ok))
            .map_err(|error| format!("cannot use {}: {error}", file.display()).into())
    }

    fn load(file: &Path) -> Result<Option<Self>, BridgeError> {
        match fs::read(file) {
            Ok(content) => Ok(Some(serde_json::from_slice(&content)?)),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error.into()),
        }
    }

    fn create(file: &Path) -> Result<Self, BridgeError> {
        let secret = Self::random();
        OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(file)?
            .write_all(&serde_json::to_vec(&secret)?)?;
        Ok(secret)
    }

    fn random() -> Self {
        let mut rng = rand::rng();
        Self {
            passcode: allowed(rng.random_range(1..=99_999_998)),
            discriminator: rng.random_range(0..=0xfff),
        }
    }

    pub fn for_matter(self) -> DevCommData<'static> {
        let passcode = self.passcode.to_le_bytes();
        DevCommData::Passcode(BasicCommData {
            password: Spake2pVerifierPassword::new_from_ref(Spake2pVerifierPasswordRef::new(
                &passcode,
            )),
            discriminator: self.discriminator,
        })
    }
}

/// Matter forbids passcodes that are easy to guess. The next number is always fine.
fn allowed(passcode: u32) -> u32 {
    let repeats_one_digit = passcode.is_multiple_of(11_111_111);
    if repeats_one_digit || passcode == 12_345_678 || passcode == 87_654_321 {
        passcode + 1
    } else {
        passcode
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;
    use tempfile::TempDir;

    #[test]
    fn the_secret_is_kept_and_only_readable_by_its_owner() {
        let folder = TempDir::new().unwrap();
        let file = folder.path().join("pairing.json");

        let created = PairingSecret::load_or_create(&file).unwrap();
        let loaded = PairingSecret::load_or_create(&file).unwrap();

        assert_eq!(created, loaded);
        let mode = fs::metadata(&file).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }

    #[test]
    fn every_installation_gets_its_own_secret() {
        assert_ne!(PairingSecret::random(), PairingSecret::random());
    }

    #[test]
    fn matter_gets_the_stored_secret() {
        let secret = PairingSecret {
            passcode: 0x0102_0304,
            discriminator: 0xabc,
        };

        let data = secret.for_matter();

        assert_eq!(data.discriminator(), 0xabc);
        let password = &data.passcode().unwrap().password;
        assert_eq!(password.access(), &[4, 3, 2, 1]);
    }

    #[test]
    fn passcodes_that_are_easy_to_guess_are_not_used() {
        let passcodes = [11_111_111, 77_777_777, 12_345_678, 87_654_321, 20_202_021];
        assert_eq!(
            passcodes.map(allowed),
            [11_111_112, 77_777_778, 12_345_679, 87_654_322, 20_202_021]
        );
    }

    #[test]
    fn a_damaged_or_unusable_file_is_an_error() {
        let folder = TempDir::new().unwrap();
        let damaged = folder.path().join("pairing.json");
        fs::write(&damaged, "{}").unwrap();
        let missing = folder.path().join("missing/pairing.json");

        for (file, reason) in [
            (damaged.as_path(), "missing field"),
            (missing.as_path(), "No such file"),
            (folder.path(), "directory"),
        ] {
            let error = PairingSecret::load_or_create(file).unwrap_err().to_string();
            let start = format!("cannot use {}: ", file.display());
            assert!(error.starts_with(&start), "{error}");
            assert!(error.contains(reason), "{error}");
        }
    }
}
