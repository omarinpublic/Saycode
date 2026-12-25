use std::path::Path;
use std::process::Command;

use pretty_assertions::assert_eq;
use tempfile::TempDir;

use super::close_folder;
use super::open_root;
use crate::acl::dacl_has_write_deny_for_sid;
use crate::acl::fetch_dacl_handle;
use crate::acl::path_write_aces_need_refresh;
use crate::token::LocalSid;

/// No account has this identity.
const SID: &str = "S-1-5-21-111111111-222222222-333333333-4444";

fn is_open(path: &Path, sid: &LocalSid) -> bool {
    !path_write_aces_need_refresh(path, &[sid.as_ptr()]).expect("read permissions")
}

fn is_closed(path: &Path, sid: &LocalSid) -> bool {
    unsafe {
        let (dacl, descriptor) = fetch_dacl_handle(path).expect("read permissions");
        let closed = dacl_has_write_deny_for_sid(dacl, sid.as_ptr());
        super::LocalFree(descriptor as super::HLOCAL);
        closed
    }
}

/// The access lists on the way to a file and the kind of drive, for when a permission did not arrive.
fn explain(home: &Path, root: &Path, file: &Path) -> String {
    let print = |program: &str, args: &[&str]| match Command::new(program).args(args).output() {
        Ok(output) => String::from_utf8_lossy(&output.stdout).into_owned(),
        Err(error) => format!("{program}: {error}\n"),
    };
    let drive: String = root.to_string_lossy().chars().take(2).collect();
    let mut text = print("fsutil.exe", &["fsinfo", "volumeinfo", &drive]);
    for path in file.ancestors().take_while(|path| path.starts_with(root)) {
        text += &print("icacls.exe", &[&path.to_string_lossy()]);
    }
    for entry in std::fs::read_dir(home.join(".sandbox"))
        .into_iter()
        .flatten()
        .flatten()
    {
        text += &std::fs::read_to_string(entry.path()).unwrap_or_default();
    }
    text
}

fn windows(program: &str, args: &[&str]) {
    let output = Command::new(program)
        .args(args)
        .output()
        .expect("start program");
    assert!(output.status.success(), "{program} {args:?}: {output:?}");
}

#[test]
fn every_file_gets_the_permission_except_closed_folders_and_what_links_point_at() {
    let temp = TempDir::new().expect("tempdir");
    let home = temp.path().join("home");
    let root = temp.path().join("project");
    let outside = temp.path().join("outside");
    let own_rules = root.join("own-rules");
    let link = root.join("link");
    std::fs::create_dir_all(home.join(".sandbox")).expect("create home");
    let mut files = Vec::new();
    for number in 0..40 {
        let folder = root
            .join(format!("a{number}"))
            .join("b")
            .join("c")
            .join("d");
        std::fs::create_dir_all(&folder).expect("create folder");
        files.push(folder.join("deep.txt"));
        files.push(root.join(format!("a{number}")).join("top.txt"));
    }
    for folder in [&outside, &own_rules] {
        std::fs::create_dir_all(folder).expect("create folder");
    }
    let not_ours = [outside.join("file.txt"), own_rules.join("file.txt")];
    for file in files.iter().chain(&not_ours) {
        std::fs::write(file, "text").expect("write file");
    }
    windows(
        "icacls.exe",
        &[&own_rules.to_string_lossy(), "/inheritance:d"],
    );
    windows(
        "cmd.exe",
        &[
            "/d",
            "/c",
            "mklink",
            "/J",
            &link.to_string_lossy(),
            &outside.to_string_lossy(),
        ],
    );
    let sid = LocalSid::from_string(SID).expect("sid");

    unsafe { open_root(&home, &root, &sid) }.expect("open root");

    let missed: Vec<_> = files.iter().filter(|file| !is_open(file, &sid)).collect();
    let reason = missed
        .first()
        .map(|file| explain(&home, &root, file))
        .unwrap_or_default();
    assert_eq!(missed, Vec::<&std::path::PathBuf>::new(), "{reason}");
    assert_eq!(
        not_ours.each_ref().map(|file| is_open(file, &sid)),
        [false; 2]
    );
    let left = std::fs::read_dir(home.join(".sandbox"))
        .expect("read home")
        .flatten()
        .filter(|entry| {
            entry
                .file_name()
                .to_string_lossy()
                .starts_with("permissions-")
        })
        .count();
    assert_eq!(left, 0, "the mark for unfinished work is gone");
}

#[test]
fn a_folder_that_a_terminal_is_in_is_opened_too() {
    use std::os::windows::fs::OpenOptionsExt;
    let temp = TempDir::new().expect("tempdir");
    let home = temp.path().join("home");
    let root = temp.path().join("project");
    std::fs::create_dir_all(home.join(".sandbox")).expect("create home");
    std::fs::create_dir_all(&root).expect("create project");
    let file = root.join("file.txt");
    std::fs::write(&file, "text").expect("write file");
    // Windows holds the current folder of a program like this: others may read and write, not delete.
    let _terminal = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(0x1 | 0x2)
        .custom_flags(super::FILE_FLAG_BACKUP_SEMANTICS)
        .open(&root)
        .expect("stand in the folder");
    let sid = LocalSid::from_string(SID).expect("sid");

    unsafe { open_root(&home, &root, &sid) }.expect("open root");

    assert!(is_open(&root, &sid));
    assert!(is_open(&file, &sid), "{}", explain(&home, &root, &file));
}

#[test]
fn a_closed_folder_stays_closed_inside_an_open_one() {
    let temp = TempDir::new().expect("tempdir");
    let home = temp.path().join("home");
    let root = temp.path().join("project");
    let git = root.join(".git");
    let index = git.join("objects").join("index");
    std::fs::create_dir_all(home.join(".sandbox")).expect("create home");
    std::fs::create_dir_all(git.join("objects")).expect("create folders");
    std::fs::write(&index, "text").expect("write file");
    let sid = LocalSid::from_string(SID).expect("sid");

    unsafe {
        open_root(&home, &root, &sid).expect("open root");
        close_folder(&home, &git, &sid).expect("close folder");
    }

    assert!(is_closed(&git, &sid));
    assert!(is_closed(&index, &sid));
    assert!(!is_closed(&root, &sid));
}

#[test]
fn work_that_was_cut_off_is_done_again() {
    let temp = TempDir::new().expect("tempdir");
    let home = temp.path().join("home");
    let root = temp.path().join("project");
    std::fs::create_dir_all(home.join(".sandbox")).expect("create home");
    std::fs::create_dir_all(&root).expect("create project");
    let file = root.join("file.txt");
    let sid = LocalSid::from_string(SID).expect("sid");
    unsafe { open_root(&home, &root, &sid) }.expect("open root");
    // As if the engine had stopped before it came to this file: one moved in from elsewhere keeps the permissions it
    // had there.
    let elsewhere = temp.path().join("moved.txt");
    std::fs::write(&elsewhere, "text").expect("write file");
    std::fs::rename(&elsewhere, &file).expect("move file");
    assert!(!is_open(&file, &sid));
    let key = crate::path_normalization::canonical_path_key(&root);
    let mark = home.join(".sandbox").join(format!(
        "permissions-{:016x}",
        crate::saycode_fence::fingerprint(key.as_bytes())
    ));
    std::fs::write(&mark, key).expect("write mark");

    unsafe { open_root(&home, &root, &sid) }.expect("open root again");

    assert!(is_open(&file, &sid), "{}", explain(&home, &root, &file));
    assert!(!mark.exists());
}
