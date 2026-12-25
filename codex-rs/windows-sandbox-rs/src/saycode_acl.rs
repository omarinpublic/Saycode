//! SayCode patch (PATCHES.md #11): opens a folder to the fence quickly.
//!
//! Windows copies a folder's inheritable permission to everything under it, one file after another. For a project with
//! its packages installed that took 18 seconds for 22,000 files, over 110 seconds for a large one, and the first
//! command waited for all of it. Here the folder itself is set first, without copying; then its subfolders are handed
//! to several threads and Windows does the copying for each of them. The result is the same on every file.

use std::fs::File;
use std::fs::OpenOptions;
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;
use std::path::Path;
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::PoisonError;
use std::sync::atomic::AtomicUsize;
use std::sync::atomic::Ordering;

use anyhow::Context;
use anyhow::Result;
use anyhow::ensure;
use windows_sys::Win32::Foundation::ERROR_SUCCESS;
use windows_sys::Win32::Foundation::HLOCAL;
use windows_sys::Win32::Foundation::LocalFree;
use windows_sys::Win32::Security::ACL;
use windows_sys::Win32::Security::Authorization::SetSecurityInfo;
use windows_sys::Win32::Security::DACL_SECURITY_INFORMATION;
use windows_sys::Win32::Security::GetSecurityDescriptorControl;
use windows_sys::Win32::Security::SE_DACL_PROTECTED;
use windows_sys::Win32::Security::UNPROTECTED_DACL_SECURITY_INFORMATION;
use windows_sys::Win32::Storage::FileSystem::FILE_FLAG_BACKUP_SEMANTICS;
use windows_sys::Win32::Storage::FileSystem::FILE_FLAG_OPEN_REPARSE_POINT;
use windows_sys::Win32::Storage::FileSystem::READ_CONTROL;
use windows_sys::Win32::Storage::FileSystem::WRITE_DAC;
use windows_sys::Win32::System::SystemServices::MAXIMUM_ALLOWED;

use crate::acl::add_deny_write_ace;
use crate::acl::dacl_has_write_deny_for_sid;
use crate::acl::ensure_allow_write_aces;
use crate::acl::fetch_dacl_from_handle;
use crate::acl::fetch_dacl_handle;
use crate::acl::path_write_aces_need_refresh;
use crate::logging::log_note;
use crate::path_normalization::canonical_path_key;
use crate::token::LocalSid;

const THREADS: usize = 8;
/// Enough pieces that one large subfolder does not leave the other threads without work.
const PIECES: usize = 96;
const DEEPEST: usize = 4;

/// Copying down with a handle that allows no more than this is Windows' own job. A handle opened with MAXIMUM_ALLOWED
/// changes the one thing it was opened for and nothing under it (see acl.rs).
const COPY_DOWN: u32 = READ_CONTROL | WRITE_DAC;
const THIS_ONLY: u32 = MAXIMUM_ALLOWED;

/// What could not be changed since it was last written to the log.
static MISSED: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// Opens a writable root to one of the fence's identities, once.
///
/// # Safety
/// `sid` must hold a valid identity.
pub(crate) unsafe fn open_root(codex_home: &Path, root: &Path, sid: &LocalSid) -> Result<()> {
    let needed = path_write_aces_need_refresh(root, &[sid.as_ptr()])?;
    finish_once(codex_home, root, needed, || {
        ensure_allow_write_aces(root, &[sid.as_ptr()])
    })
}

/// Closes a folder inside a writable root to one of the fence's identities, once.
///
/// # Safety
/// `sid` must hold a valid identity.
pub(crate) unsafe fn close_folder(codex_home: &Path, folder: &Path, sid: &LocalSid) -> Result<()> {
    let (dacl, descriptor) = fetch_dacl_handle(folder)?;
    let needed = !dacl_has_write_deny_for_sid(dacl, sid.as_ptr());
    if !descriptor.is_null() {
        LocalFree(descriptor as HLOCAL);
    }
    finish_once(codex_home, folder, needed, || {
        add_deny_write_ace(folder, sid.as_ptr())
    })
}

/// Work that was cut off (a crash, a closed window) is done again: the folder itself already carries the permission
/// then, but files under it may not. A small file in the engine's home stands for work under way.
unsafe fn finish_once(
    codex_home: &Path,
    folder: &Path,
    needed: bool,
    change: impl FnOnce() -> Result<bool>,
) -> Result<()> {
    static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());
    let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner);

    let key = canonical_path_key(folder);
    let marker = codex_home.join(".sandbox").join(format!(
        "permissions-{:016x}",
        crate::saycode_fence::fingerprint(key.as_bytes())
    ));
    let cut_off = marker.exists();
    if !needed && !cut_off {
        return Ok(());
    }
    let _ = std::fs::write(&marker, key);
    let changed = change()?;
    if cut_off && !changed {
        spread(folder);
    }
    let _ = std::fs::remove_file(&marker);
    let missed = std::mem::take(&mut *MISSED.lock().unwrap_or_else(PoisonError::into_inner));
    if let Some(first) = missed.first() {
        log_note(
            &format!(
                "{} entries under {} keep their old permissions, the first: {first}",
                missed.len(),
                folder.display()
            ),
            Some(&codex_home.join(".sandbox")),
        );
    }
    Ok(())
}

/// Sets a folder's permissions and gives everything under it the inheritable ones.
///
/// # Safety
/// `dacl` must be a valid access list.
pub(crate) unsafe fn set_and_spread(folder: &Path, dacl: *const ACL) -> Result<()> {
    // The folder may be named through a link. Below it, links are not followed.
    let handle = open(folder, THIS_ONLY, FILE_FLAG_BACKUP_SEMANTICS)?;
    set(&handle, dacl, DACL_SECURITY_INFORMATION)
        .with_context(|| format!("set permissions of {}", folder.display()))?;
    spread(folder);
    Ok(())
}

/// One file that cannot be changed does not stop the others, as in Windows' own copying. It is named in the log.
unsafe fn spread(folder: &Path) {
    let mut pieces = Vec::new();
    let mut level = vec![folder.to_path_buf()];
    for depth in 1..=DEEPEST {
        let mut folders: Vec<PathBuf> = Vec::new();
        for parent in &level {
            for entry in std::fs::read_dir(parent).into_iter().flatten().flatten() {
                // A link gets the permission itself. What it points at is not part of this folder.
                match entry.file_type() {
                    Ok(kind) if kind.is_dir() => folders.push(entry.path()),
                    Ok(kind) if kind.is_symlink() => pieces.push((entry.path(), THIS_ONLY)),
                    _ => pieces.push((entry.path(), COPY_DOWN)),
                }
            }
        }
        if depth == DEEPEST || pieces.len() + folders.len() >= PIECES || folders.is_empty() {
            pieces.extend(folders.into_iter().map(|folder| (folder, COPY_DOWN)));
            break;
        }
        for folder in &folders {
            note(inherit(folder, THIS_ONLY));
        }
        level = folders;
    }

    let next = AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for _ in 0..THREADS.min(pieces.len()) {
            scope.spawn(|| {
                while let Some((path, access)) = pieces.get(next.fetch_add(1, Ordering::Relaxed)) {
                    note(unsafe { inherit(path, *access) });
                }
            });
        }
    });
}

fn note(result: Result<()>) {
    if let Err(error) = result {
        MISSED
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(format!("{error:#}"));
    }
}

/// Writes a file's or folder's own permissions back: Windows then adds what the parent hands down now. Something that
/// was closed to inheritance stays closed.
unsafe fn inherit(path: &Path, access: u32) -> Result<()> {
    let handle = open(
        path,
        access,
        FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT,
    )?;
    let (dacl, descriptor) = fetch_dacl_from_handle(&handle, path)?;
    let (mut control, mut revision) = (0, 0);
    let open_to_parent = GetSecurityDescriptorControl(descriptor, &mut control, &mut revision) != 0
        && control & SE_DACL_PROTECTED == 0
        && !dacl.is_null();
    let result = if open_to_parent {
        // The second flag asks for the parent's permissions by name. Writing the same list back is enough on
        // the drives tried here, but on the test machine no file got them (cause not known).
        set(
            &handle,
            dacl,
            DACL_SECURITY_INFORMATION | UNPROTECTED_DACL_SECURITY_INFORMATION,
        )
        .with_context(|| format!("set permissions of {}", path.display()))
    } else {
        Ok(())
    };
    if !descriptor.is_null() {
        LocalFree(descriptor as HLOCAL);
    }
    result
}

fn open(path: &Path, access: u32, flags: u32) -> Result<File> {
    OpenOptions::new()
        .access_mode(access)
        .custom_flags(flags)
        .open(path)
        .with_context(|| format!("open {} for its permissions", path.display()))
}

unsafe fn set(handle: &File, dacl: *const ACL, what: u32) -> Result<()> {
    let code = SetSecurityInfo(
        handle.as_raw_handle() as _,
        1, // SE_FILE_OBJECT
        what,
        std::ptr::null_mut(),
        std::ptr::null_mut(),
        dacl,
        std::ptr::null_mut(),
    );
    ensure!(code == ERROR_SUCCESS, "SetSecurityInfo failed: {code}");
    Ok(())
}

#[cfg(test)]
#[path = "saycode_acl_tests.rs"]
mod tests;
