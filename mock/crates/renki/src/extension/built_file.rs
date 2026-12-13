//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! The `BuiltFile` backend: an engine built elsewhere, read from an address,
//! checked against the digest its row names, and placed as the executable
//! itself. Split from the backend contract by subject; its paths are
//! re-exported from `extension`.

use std::fs::File;
use std::io::Write as _;
use std::os::unix::fs::{OpenOptionsExt as _, PermissionsExt as _};
use std::path::Path;
use std::time::Duration;

use notko::Outcome;
use renki_config::{Address, Sha256};

use super::{Backend, place};
use crate::look::{Unrunnable, header_of, launcher_header, look};
use crate::target::TARGET;

/// What a [`BuiltFile`] is told to place: the address of the file, the digest
/// its bytes must have, the most bytes it may be and the time it may take, and
/// the name the engine is kept under.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuiltPlan {
    address:  String,
    digest:   Sha256,
    limit:    u64,
    deadline: Duration,
    engine:   String,
}

impl BuiltPlan {
    /// The plan to read the file at `address`, which must be `digest`, at most
    /// `limit` bytes, inside `deadline`, and keep as `engine`.
    pub fn new(
        address: Address<'_>,
        digest: Sha256,
        limit: u64,
        deadline: Duration,
        engine: &str,
    ) -> Self {
        BuiltPlan {
            address: address.as_str().to_owned(),
            digest,
            limit,
            deadline,
            engine: engine.to_owned(),
        }
    }
}

/// Why a file was not placed: it could not be read, or what was read is not the
/// file its row names. Each is a line of the run, made from the address.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Refusal {
    /// The file could not be read or kept, with the reason.
    Unread(String),
    /// The bytes read do not have the digest the row names.
    NotTheFile,
    /// The file is the one the row names and this target cannot run it.
    NotRunnable(Unrunnable),
}

impl From<String> for Refusal {
    fn from(why: String) -> Self {
        Refusal::Unread(why)
    }
}

impl Refusal {
    /// The refusal as the message a [`Backend`] answers.
    fn into_message(self, plan: &BuiltPlan) -> String {
        match self {
            Refusal::Unread(why) => format!("{} could not be read ({why})", plan.address),
            Refusal::NotTheFile => format!("{} is not the file its sha256 names", plan.address),
            Refusal::NotRunnable(why) => {
                format!(
                    "{} is no executable {TARGET} runs ({})",
                    plan.address,
                    why.reason()
                )
            },
        }
    }
}

/// An engine read from an address, put where [`BuiltFile::materialise`] is told.
///
/// Like [`Cargo`](crate::extension::Cargo) it is picked at compile time by the
/// launcher, so it is reached through `place` directly and is not in any
/// [`Registry`](crate::extension::Registry): its [`Plan`](Backend::Plan) is a
/// [`BuiltPlan`] and not a [`Descriptor`](crate::extension::Descriptor).
pub struct BuiltFile;

/// The read of a file into a sink and the digest of what was read, as
/// `fetch::fetch` is; a test hands in a read through a stand-in for `curl`.
pub(crate) trait Read:
    FnOnce(Address<'_>, &mut File, u64, Duration) -> Result<Sha256, String>
{
}

impl<F: FnOnce(Address<'_>, &mut File, u64, Duration) -> Result<Sha256, String>> Read for F {}

/// Place the file `plan` names at `root`: read into a scratch directory beside
/// it, which `place` renames into `root` once it holds the engine, executable.
pub(crate) fn place_built(plan: &BuiltPlan, root: &Path) -> Result<(), Refusal> {
    place_through(plan, root, crate::fetch::fetch)
}

/// [`place_built`] with the read handed in.
pub(crate) fn place_through(plan: &BuiltPlan, root: &Path, read: impl Read) -> Result<(), Refusal> {
    place(root, BuiltFile::places_itself(), |into| {
        keep(plan, into, read)
    })
}

/// Read the file into `<into>/bin/<engine>`, refuse it unless its digest is the
/// plan's, and only then make it executable.
fn keep(plan: &BuiltPlan, into: &Path, read: impl Read) -> Result<(), Refusal> {
    let bin = into.join("bin");
    std::fs::create_dir_all(&bin)
        .map_err(|e| format!("could not create {}: {e}", bin.display()))?;
    let path = bin.join(&plan.engine);
    let mut file = File::options()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&path)
        .map_err(|e| format!("could not create {}: {e}", path.display()))?;
    let address = match Address::parse(&plan.address) {
        Outcome::Ok(address) => address,
        Outcome::Err(bad) => return Err(Refusal::Unread(bad.to_string())),
    };
    let digest = read(address, &mut file, plan.limit, plan.deadline).map_err(Refusal::Unread)?;
    if digest != plan.digest {
        return Err(Refusal::NotTheFile);
    }
    file.flush()
        .and_then(|()| file.sync_all())
        .map_err(|e| format!("{} could not be kept: {e}", path.display()))?;
    looked_at(&path)?;
    file.set_permissions(std::fs::Permissions::from_mode(0o755))
        .map_err(|e| format!("{} could not be kept: {e}", path.display()))?;
    Ok(())
}

/// Refuse the file at `path` unless this target can run it, by the look at its
/// first bytes against the launcher's own executable's.
fn looked_at(path: &Path) -> Result<(), Refusal> {
    let file =
        header_of(path).ok_or_else(|| format!("{} could not be read back", path.display()))?;
    look(file.as_bytes(), launcher_header().as_bytes()).map_err(Refusal::NotRunnable)
}

impl Backend for BuiltFile {
    type Plan = BuiltPlan;

    const NAME: &'static str = "built";

    /// Nothing: the file is the same bytes whatever is installed on the machine
    /// that read it, so there is no environment to key on.
    fn fingerprint() -> String {
        String::new()
    }

    /// Read the file at the plan's address into `into`, as `place_built` does.
    fn materialise(plan: &Self::Plan, into: &Path) -> Result<(), String> {
        keep(plan, into, crate::fetch::fetch).map_err(|refusal| refusal.into_message(plan))
    }
}

#[cfg(test)]
#[path = "built_file_tests.rs"]
mod tests;
