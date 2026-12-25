use std::collections::HashMap;
use std::path::Path;
use std::process::Command;

use codex_protocol::models::PermissionProfile;
use codex_utils_absolute_path::AbsolutePathBuf;
use pretty_assertions::assert_eq;
use tempfile::TempDir;

use super::prepare_env;
use crate::resolved_permissions::ResolvedWindowsSandboxPermissions;

fn permissions(profile: &PermissionProfile) -> ResolvedWindowsSandboxPermissions {
    ResolvedWindowsSandboxPermissions::try_from_permission_profile(profile).expect("permissions")
}

fn text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

#[test]
fn commands_get_a_temp_folder_of_their_own_once() {
    let folder = TempDir::new().expect("tempdir");
    let own = text(&folder.path().join("saycode-fence"));
    let mut env = HashMap::from([
        ("Temp".to_string(), text(folder.path())),
        ("TMP".to_string(), text(folder.path())),
        ("OTHER".to_string(), text(folder.path())),
    ]);
    let permissions = permissions(&PermissionProfile::workspace_write());

    for _ in 0..2 {
        prepare_env(&permissions, folder.path(), &mut env);
        assert_eq!(
            ["Temp", "TMP", "OTHER"].map(|name| env[name].clone()),
            [own.clone(), own.clone(), text(folder.path())]
        );
    }
    assert!(Path::new(&own).is_dir());
}

#[test]
fn a_read_only_command_keeps_its_temp() {
    let folder = TempDir::new().expect("tempdir");
    let mut env = HashMap::from([("TEMP".to_string(), text(folder.path()))]);

    prepare_env(
        &permissions(&PermissionProfile::read_only()),
        folder.path(),
        &mut env,
    );

    assert_eq!(env["TEMP"], text(folder.path()));
}

#[test]
fn node_options_of_the_person_stay() {
    let home = TempDir::new().expect("tempdir");
    let mut env = HashMap::from([(
        "Node_Options".to_string(),
        "--max-old-space-size=4096".to_string(),
    )]);
    let permissions = permissions(&PermissionProfile::workspace_write());

    prepare_env(&permissions, home.path(), &mut env);
    let once = env.clone();
    prepare_env(&permissions, home.path(), &mut env);

    assert_eq!(env, once);
    let options = &env["Node_Options"];
    assert!(options.starts_with("--max-old-space-size=4096 --require \""));
    assert!(!options.contains('\\'), "{options}");
    let loader = options.split('"').nth(1).expect("path of the loader");
    assert!(Path::new(loader).is_file());
    assert!(Path::new(loader).with_extension("node").is_file());
}

/// What esbuild, `node --test` and npm scripts do: start a program and read what it prints.
#[test]
fn node_starts_a_program_inside_the_fence_and_temp_itself_stays_closed() {
    if !Command::new("node.exe")
        .arg("--version")
        .output()
        .is_ok_and(|output| output.status.success())
    {
        eprintln!("skipped: node is not installed");
        return;
    }
    // Not under AppData, which the fence leaves out of the folders it opens.
    let folder = TempDir::new_in(codex_utils_cargo_bin::repo_root().expect("repository"))
        .expect("tempdir");
    let [home, project, temp] = ["home", "project", "temp"].map(|name| folder.path().join(name));
    for path in [&home, &project, &temp] {
        std::fs::create_dir_all(path).expect("create folder");
    }
    let outside = folder.path().join("outside.txt");
    let script = format!(
        "const {{ execFileSync, spawnSync }} = require('child_process');\
         const said = execFileSync(process.execPath, ['-e', 'process.stdin.pipe(process.stdout)'], {{ input: 'hello' }});\
         let wrote = 'yes'; try {{ require('fs').writeFileSync({outside:?}, 'x') }} catch {{ wrote = 'no' }}\
         console.log(String(said), wrote);"
    );
    let mut env: HashMap<String, String> = std::env::vars().collect();
    env.retain(|name, _| {
        !["TEMP", "TMP", "NODE_OPTIONS"]
            .iter()
            .any(|own| name.eq_ignore_ascii_case(own))
    });
    env.insert("TEMP".to_string(), text(&temp));
    env.insert("TMP".to_string(), text(&temp));

    let result = crate::run_windows_sandbox_capture(
        &PermissionProfile::workspace_write(),
        &[AbsolutePathBuf::from_absolute_path(&project).expect("absolute")],
        &home,
        vec!["node.exe".to_string(), "-e".to_string(), script],
        &project,
        env,
        /*timeout_ms*/ Some(60_000),
        /*cancellation*/ None,
    )
    .expect("run node in the fence");

    let said = String::from_utf8_lossy(&result.stdout);
    let failed = String::from_utf8_lossy(&result.stderr);
    assert_eq!(said.trim(), "hello no", "{failed}");
    assert!(!outside.exists());
    let everything = Command::new("icacls.exe")
        .arg(&temp)
        .output()
        .expect("read permissions");
    let everything = String::from_utf8_lossy(&everything.stdout).into_owned();
    let caps = crate::cap::load_or_create_cap_sids(&home).expect("identities");
    for sid in caps
        .workspace_by_cwd
        .values()
        .chain(caps.writable_root_by_path.values())
    {
        assert!(!everything.contains(sid.as_str()), "{everything}");
    }
}
