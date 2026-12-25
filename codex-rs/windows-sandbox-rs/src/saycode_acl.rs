//! SayCode patch (PATCHES.md #11): opens a folder to the fence quickly.
//!
//! Windows copies a folder's inheritable permission to everything under it, one file after another. For a project with
//! its packages installed that took 18 seconds for 22,000 files, over 110 seconds for a large one, and the first
//! command waited for all of it. Here the folder itself is set first, without copying; then several threads give every
//! file under it what its folder hands down. Windows works out each list (CreatePrivateObjectSecurityEx), so the result
//! is the same as with its own copying. Its own copying (SetSecurityInfo) is not used: it
//! does not give the same result on every machine.

use std::ffi::c_void;
use std::fs::File;
use std::fs::OpenOptions;
use std::os::windows::fs::MetadataExt;
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;
use std::path::Path;
use std::path::PathBuf;
use std::sync::Condvar;
use std::sync::Mutex;
use std::sync::PoisonError;

use anyhow::Context;
use anyhow::Result;
use windows_sys::Win32::Foundation::HLOCAL;
use windows_sys::Win32::Foundation::LocalFree;
use windows_sys::Win32::Security::ACL;
use windows_sys::Win32::Security::CreatePrivateObjectSecurityEx;
use windows_sys::Win32::Security::DACL_SECURITY_INFORMATION;
use windows_sys::Win32::Security::DestroyPrivateObjectSecurity;
use windows_sys::Win32::Security::GENERIC_MAPPING;
use windows_sys::Win32::Security::GROUP_SECURITY_INFORMATION;
use windows_sys::Win32::Security::GetKernelObjectSecurity;
use windows_sys::Win32::Security::GetSecurityDescriptorControl;
use windows_sys::Win32::Security::GetSecurityDescriptorDacl;
use windows_sys::Win32::Security::InitializeSecurityDescriptor;
use windows_sys::Win32::Security::OWNER_SECURITY_INFORMATION;
use windows_sys::Win32::Security::SE_DACL_AUTO_INHERIT_REQ;
use windows_sys::Win32::Security::SE_DACL_AUTO_INHERITED;
use windows_sys::Win32::Security::SE_DACL_PROTECTED;
use windows_sys::Win32::Security::SECURITY_DESCRIPTOR;
use windows_sys::Win32::Security::SetKernelObjectSecurity;
use windows_sys::Win32::Security::SetSecurityDescriptorControl;
use windows_sys::Win32::Security::SetSecurityDescriptorDacl;
use windows_sys::Win32::Storage::FileSystem::FILE_ALL_ACCESS;
use windows_sys::Win32::Storage::FileSystem::FILE_ATTRIBUTE_DIRECTORY;
use windows_sys::Win32::Storage::FileSystem::FILE_FLAG_BACKUP_SEMANTICS;
use windows_sys::Win32::Storage::FileSystem::FILE_FLAG_OPEN_REPARSE_POINT;
use windows_sys::Win32::Storage::FileSystem::FILE_GENERIC_EXECUTE;
use windows_sys::Win32::Storage::FileSystem::FILE_GENERIC_READ;
use windows_sys::Win32::Storage::FileSystem::FILE_GENERIC_WRITE;
use windows_sys::Win32::Storage::FileSystem::READ_CONTROL;
use windows_sys::Win32::Storage::FileSystem::WRITE_DAC;

use crate::acl::add_deny_write_ace;
use crate::acl::dacl_has_write_deny_for_sid;
use crate::acl::ensure_allow_write_aces;
use crate::acl::fetch_dacl_handle;
use crate::acl::path_write_aces_need_refresh;
use crate::logging::log_note;
use crate::path_normalization::canonical_path_key;
use crate::token::LocalSid;

const THREADS: usize = 8;
/// SEF_DACL_AUTO_INHERIT | SEF_AVOID_PRIVILEGE_CHECK | SEF_AVOID_OWNER_CHECK: only the access list is worked out.
const ONLY_THE_LIST: u32 = 0x01 | 0x08 | 0x10;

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

/// The command starts anyway, as upstream does it. The sandbox log says why a folder is not as it should be.
pub(crate) fn log_failure(codex_home: &Path, what: &str, folder: &Path, result: Result<()>) {
    if let Err(error) = result {
        log_note(
            &format!(
                "could not {what} {} for the fence: {error:#}",
                folder.display()
            ),
            Some(&codex_home.join(".sandbox")),
        );
    }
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
    // Only these two rights are asked for. With more, such as MAXIMUM_ALLOWED, Windows refuses a folder that a
    // terminal or another program is in.
    let handle = open(folder, READ_CONTROL | WRITE_DAC, FILE_FLAG_BACKUP_SEMANTICS)?;
    let old = Permissions::of(&handle, folder)?;
    let (mut control, mut revision) = (0, 0);
    let mut new: SECURITY_DESCRIPTOR = std::mem::zeroed();
    let new = (&raw mut new).cast::<c_void>();
    let mut set = GetSecurityDescriptorControl(old.descriptor(), &mut control, &mut revision) != 0;
    // A folder closed to inheritance stays closed, and what came from above keeps its mark.
    let mut marks = control & (SE_DACL_PROTECTED | SE_DACL_AUTO_INHERITED);
    if marks & SE_DACL_AUTO_INHERITED != 0 {
        marks |= SE_DACL_AUTO_INHERIT_REQ;
    }
    set = set
        && InitializeSecurityDescriptor(new, /*dwrevision*/ 1) != 0
        && SetSecurityDescriptorDacl(
            new, /*bdaclpresent*/ 1, dacl, /*bdacldefaulted*/ 0,
        ) != 0
        && SetSecurityDescriptorControl(new, marks, marks) != 0
        && SetKernelObjectSecurity(handle.as_raw_handle() as _, DACL_SECURITY_INFORMATION, new)
            != 0;
    if !set {
        return Err(std::io::Error::last_os_error())
            .with_context(|| format!("set permissions of {}", folder.display()));
    }
    spread(folder);
    Ok(())
}

/// One file that cannot be changed does not stop the others, as in Windows' own copying. It is named in the log.
fn spread(folder: &Path) {
    // Folders that have their own permissions and hand them down next, and how many threads are at one now.
    let waiting = Mutex::new((vec![folder.to_path_buf()], 0_usize));
    let changed = Condvar::new();
    let work = || {
        loop {
            let mut turn = waiting.lock().unwrap_or_else(PoisonError::into_inner);
            let folder = loop {
                if let Some(folder) = turn.0.pop() {
                    turn.1 += 1;
                    break folder;
                }
                if turn.1 == 0 {
                    return;
                }
                turn = changed.wait(turn).unwrap_or_else(PoisonError::into_inner);
            };
            drop(turn);
            let below = hand_down(&folder);
            let mut turn = waiting.lock().unwrap_or_else(PoisonError::into_inner);
            turn.0.extend(below);
            turn.1 -= 1;
            drop(turn);
            changed.notify_all();
        }
    };
    std::thread::scope(|scope| {
        for _ in 0..THREADS {
            scope.spawn(work);
        }
    });
}

/// Gives everything directly in a folder what the folder hands down. Returns the folders that go on from there.
fn hand_down(folder: &Path) -> Vec<PathBuf> {
    let parent = match open(folder, READ_CONTROL, FILE_FLAG_BACKUP_SEMANTICS)
        .and_then(|handle| Permissions::of(&handle, folder))
    {
        Ok(parent) => parent,
        Err(error) => {
            note(error);
            return Vec::new();
        }
    };
    let mut below = Vec::new();
    for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        let path = entry.path();
        let Ok(about) = entry.metadata() else {
            continue;
        };
        let container = about.file_attributes() & FILE_ATTRIBUTE_DIRECTORY != 0;
        match inherit(&path, &parent, container) {
            // A link gets the permission itself. What it points at is not part of this folder.
            Ok(true) if about.is_dir() && !about.is_symlink() => below.push(path),
            Ok(_) => {}
            Err(error) => note(error),
        }
    }
    below
}

fn note(error: anyhow::Error) {
    MISSED
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .push(format!("{error:#}"));
}

/// The owner and the access list of a file or folder, as they are stored. GetSecurityInfo is not used for this: it
/// compares an older list with what the folder above hands down at that moment. After the folder above was opened, it
/// calls every file in it closed to inheritance.
struct Permissions(Vec<u64>);

impl Permissions {
    fn of(handle: &File, path: &Path) -> Result<Self> {
        let wanted =
            OWNER_SECURITY_INFORMATION | GROUP_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION;
        let mut stored: Vec<u64> = Vec::new();
        let mut size = 0;
        // The first call only tells the size. Another program may change the list in between, so it is asked again.
        for _ in 0..4 {
            let room = u32::try_from(size_of_val(stored.as_slice()))?;
            let read = unsafe {
                GetKernelObjectSecurity(
                    handle.as_raw_handle() as _,
                    wanted,
                    stored.as_mut_ptr().cast(),
                    room,
                    &mut size,
                )
            };
            if read != 0 {
                return Ok(Self(stored));
            }
            if size <= room {
                break;
            }
            // Whole numbers of eight bytes: Windows wants the start of it aligned.
            stored = vec![0; (size as usize).div_ceil(size_of::<u64>())];
        }
        Err(std::io::Error::last_os_error())
            .with_context(|| format!("read permissions of {}", path.display()))
    }

    fn descriptor(&self) -> *mut c_void {
        self.0.as_ptr().cast_mut().cast()
    }

    /// Closed to what the folder above hands down, or without any list (open to everyone).
    fn stands_alone(&self) -> bool {
        let (mut control, mut revision) = (0, 0);
        let (mut present, mut defaulted) = (0, 0);
        let mut dacl: *mut ACL = std::ptr::null_mut();
        let read = unsafe {
            GetSecurityDescriptorControl(self.descriptor(), &mut control, &mut revision) != 0
                && GetSecurityDescriptorDacl(
                    self.descriptor(),
                    &mut present,
                    &mut dacl,
                    &mut defaulted,
                ) != 0
        };
        !read || present == 0 || dacl.is_null() || control & SE_DACL_PROTECTED != 0
    }
}

/// Gives a file or folder its own permissions plus what the folder above hands down now. Something that was closed to
/// inheritance stays closed: then this returns false.
fn inherit(path: &Path, parent: &Permissions, container: bool) -> Result<bool> {
    let handle = open(
        path,
        READ_CONTROL | WRITE_DAC,
        FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT,
    )?;
    let own = Permissions::of(&handle, path)?;
    if own.stands_alone() {
        return Ok(false);
    }
    let rights = GENERIC_MAPPING {
        GenericRead: FILE_GENERIC_READ,
        GenericWrite: FILE_GENERIC_WRITE,
        GenericExecute: FILE_GENERIC_EXECUTE,
        GenericAll: FILE_ALL_ACCESS,
    };
    // Without the request the kernel drops the mark that says the list came from above.
    let marks = SE_DACL_AUTO_INHERIT_REQ | SE_DACL_AUTO_INHERITED;
    let mut merged: *mut c_void = std::ptr::null_mut();
    unsafe {
        if CreatePrivateObjectSecurityEx(
            parent.descriptor(),
            own.descriptor(),
            &mut merged,
            std::ptr::null(),
            i32::from(container),
            ONLY_THE_LIST,
            std::ptr::null_mut::<c_void>() as _,
            &rights,
        ) == 0
        {
            return Err(std::io::Error::last_os_error())
                .with_context(|| format!("work out permissions of {}", path.display()));
        }
        let set = SetSecurityDescriptorControl(merged, marks, marks) != 0
            && SetKernelObjectSecurity(
                handle.as_raw_handle() as _,
                DACL_SECURITY_INFORMATION,
                merged,
            ) != 0;
        let error = std::io::Error::last_os_error();
        DestroyPrivateObjectSecurity(&mut merged);
        if !set {
            return Err(error).with_context(|| format!("set permissions of {}", path.display()));
        }
    }
    Ok(true)
}

fn open(path: &Path, access: u32, flags: u32) -> Result<File> {
    OpenOptions::new()
        .access_mode(access)
        .custom_flags(flags)
        .open(path)
        .with_context(|| format!("open {} for its permissions", path.display()))
}

#[cfg(test)]
#[path = "saycode_acl_tests.rs"]
mod tests;
