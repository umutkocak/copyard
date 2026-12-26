use std::{env, fs, path::Path, process::Command};

use windows::Win32::Security::Cryptography::{BCRYPT_SHA256_ALG_HANDLE, BCryptHash};

use crate::{Error, Result};

/// What the installer leaves next to the program. See `packaging/windows/copyard.iss`.
const REMOVER: &str = "unins000.exe";

pub fn is_installed() -> bool {
    env::current_exe().is_ok_and(|program| program.with_file_name(REMOVER).is_file())
}

pub fn run(file: &Path, sha256: [u8; 32]) -> Result<()> {
    let failed = |error: std::io::Error| Error::System(error.to_string());
    if hash(&fs::read(file).map_err(failed)?)? != sha256 {
        return Err(Error::System("the installer is not the one that was published".to_owned()));
    }
    // The last one makes it start Copyard again. It is known only to our script.
    let quiet = ["/SILENT", "/SUPPRESSMSGBOXES", "/NORESTART", "/NOCANCEL", "/STARTAGAIN"];
    Command::new(file).args(quiet).spawn().map_err(failed)?;
    Ok(())
}

fn hash(bytes: &[u8]) -> Result<[u8; 32]> {
    let mut hash = [0; 32];
    unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, bytes, &mut hash) }.ok()?;
    Ok(hash)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hash_is_the_one_everybody_gets() {
        // `printf abc | sha256sum`
        let hex: String = hash(b"abc").unwrap().iter().map(|byte| format!("{byte:02x}")).collect();
        assert_eq!(hex, "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    }

    #[test]
    fn only_the_published_installer_is_started() {
        let file = env::temp_dir().join(format!("copyard-setup-{}.exe", std::process::id()));
        fs::write(&file, "something else").unwrap();
        let started = run(&file, [0; 32]);
        fs::remove_file(&file).unwrap();
        assert!(started.is_err());
        assert!(!is_installed());
    }
}
