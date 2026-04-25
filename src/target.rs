use std::fs::File;
use std::io::{self, Read, Write};
use std::path::Path;

use anyhow::{Context, Result, bail};
use sha2::{Digest, Sha256};

pub const EXPECTED_SHA256: &str =
    "bcff89311d792f6428468e813ac6929a346a979f907071c302f418d128eaaf41";

pub fn confirm_expected_target(path: &str) -> Result<()> {
    let actual = sha256_file(path).with_context(|| format!("failed to hash target at {path}"))?;

    if actual.eq_ignore_ascii_case(EXPECTED_SHA256) {
        return Ok(());
    }

    eprintln!("Target hash mismatch.");
    eprintln!("path:     {path}");
    eprintln!("expected: {EXPECTED_SHA256}");
    eprintln!("actual:   {actual}");
    eprint!("Continue anyway? Type YES to continue: ");
    io::stderr().flush()?;

    let mut answer = String::new();
    io::stdin().read_line(&mut answer)?;

    if answer.trim() == "YES" {
        Ok(())
    } else {
        bail!("aborted because target hash did not match")
    }
}

fn sha256_file(path: impl AsRef<Path>) -> Result<String> {
    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 8192];

    loop {
        let bytes_read = file.read(&mut buffer)?;
        if bytes_read == 0 {
            break;
        }
        hasher.update(&buffer[..bytes_read]);
    }

    Ok(format!("{:x}", hasher.finalize()))
}
