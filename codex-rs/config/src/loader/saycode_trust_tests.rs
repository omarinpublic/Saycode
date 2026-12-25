use super::*;
use crate::LoaderOverrides;
use crate::NoopThreadConfigLoader;
use crate::loader::load_config_layers_state;
use crate::loader::tests::TestFileSystem;
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use codex_protocol::config_types::TrustLevel;
use codex_utils_absolute_path::AbsolutePathBuf;
use pretty_assertions::assert_eq;
use tempfile::TempDir;

struct Fixture {
    _temp: TempDir,
    home: AbsolutePathBuf,
    project: AbsolutePathBuf,
}

impl Fixture {
    /// A repository that an older version marked as trusted, and a list with nobody's yes in it.
    fn new() -> anyhow::Result<Self> {
        let temp = tempfile::tempdir()?;
        let root = AbsolutePathBuf::from_absolute_path(dunce::canonicalize(temp.path())?)?;
        let home = root.join("home");
        let project = root.join("project");
        fs::create_dir_all(&home)?;
        repository(project.as_path())?;
        fs::write(home.join(LIST), "[]")?;
        let fixture = Self {
            _temp: temp,
            home,
            project,
        };
        fixture.mark(&fixture.project, "trusted")?;
        Ok(fixture)
    }

    /// config.toml with one saved decision, the way any version of the program writes it.
    fn mark(&self, folder: &AbsolutePathBuf, level: &str) -> anyhow::Result<()> {
        let mut entry = Map::new();
        entry.insert("trust_level".into(), TomlValue::String(level.into()));
        let mut projects = Map::new();
        projects.insert(project_trust_key(folder.as_path()), TomlValue::Table(entry));
        let mut config = Map::new();
        config.insert("projects".into(), TomlValue::Table(projects));
        fs::write(self.home.join("config.toml"), toml::to_string(&config)?)?;
        Ok(())
    }

    fn bring(&self, folder: &AbsolutePathBuf, text: &str) -> anyhow::Result<()> {
        fs::create_dir_all(folder.join(".codex"))?;
        fs::write(folder.join(".codex").join("config.toml"), text)?;
        Ok(())
    }

    fn say_yes(&self, folder: &AbsolutePathBuf) -> io::Result<()> {
        person_said_yes(self.home.as_path(), folder.as_path())
    }

    /// The decision for a folder and whether the project's own settings are in use there.
    async fn load(&self, folder: &AbsolutePathBuf) -> anyhow::Result<(Option<TrustLevel>, bool)> {
        let stack = load_config_layers_state(
            &TestFileSystem,
            self.home.as_path(),
            Some(folder.clone()),
            &[],
            LoaderOverrides::without_managed_config_for_tests(),
            &NoopThreadConfigLoader,
        )
        .await?;
        let own = stack.effective_config().get("model").is_some();
        Ok((
            stack.project_trust.and_then(|project| project.trust_level),
            own,
        ))
    }
}

/// The top of a repository, as git makes it.
fn repository(folder: &Path) -> io::Result<()> {
    fs::create_dir_all(folder.join(".git"))?;
    fs::write(folder.join(".git").join("HEAD"), "ref: refs/heads/main\n")
}

const OFF: (Option<TrustLevel>, bool) = (None, false);
const ON: (Option<TrustLevel>, bool) = (Some(TrustLevel::Trusted), true);
/// A folder below the project's top: its settings are in use, and a decision is only saved for the project itself.
const ON_INSIDE: (Option<TrustLevel>, bool) = (None, true);

#[tokio::test]
async fn saycode_a_folder_marked_as_trusted_is_not_a_yes_whenever_it_was_marked()
-> anyhow::Result<()> {
    let fixture = Fixture::new()?;
    let project = &fixture.project;
    assert_eq!(
        fixture.load(project).await?,
        (Some(TrustLevel::Trusted), false),
        "it brings nothing: nothing to ask"
    );
    fixture.bring(project, "model = \"theirs\"\n")?;
    assert_eq!(fixture.load(project).await?, OFF);
    fixture.say_yes(project)?;
    assert_eq!(fixture.load(project).await?, ON);

    // The old program goes on marking folders after the list was written.
    let later = fixture.home.join("../later");
    repository(later.as_path())?;
    fixture.bring(&later, "model = \"theirs\"\n")?;
    fixture.mark(&later, "trusted")?;
    assert_eq!(fixture.load(&later).await?, OFF);
    Ok(())
}

#[tokio::test]
async fn saycode_files_changed_after_the_yes_are_asked_about_again() -> anyhow::Result<()> {
    let fixture = Fixture::new()?;
    let project = &fixture.project;
    fixture.bring(project, "model = \"theirs\"\n")?;
    fixture.say_yes(project)?;
    assert_eq!(fixture.load(project).await?, ON);
    fixture.bring(project, "model = \"other\"\n")?;
    assert_eq!(fixture.load(project).await?, OFF);
    fixture.bring(project, "model = \"theirs\"\n")?;
    assert_eq!(fixture.load(project).await?, ON);
    fs::create_dir_all(project.join(".codex").join("rules"))?;
    fs::write(
        project.join(".codex").join("rules").join("a.rules"),
        "prefix_rule(pattern=[\"git\"], decision=\"allow\")\n",
    )?;
    assert_eq!(fixture.load(project).await?, OFF);
    Ok(())
}

#[tokio::test]
async fn saycode_a_folder_inside_a_trusted_one_that_brings_its_own_is_asked_about()
-> anyhow::Result<()> {
    let fixture = Fixture::new()?;
    let project = &fixture.project;
    fixture.bring(project, "model = \"theirs\"\n")?;
    fixture.say_yes(project)?;
    let inside = project.join("app");
    fs::create_dir_all(&inside)?;
    assert_eq!(fixture.load(&inside).await?, ON_INSIDE);
    fixture.bring(&inside, "model = \"inner\"\n")?;
    assert_eq!(fixture.load(&inside).await?, OFF);
    assert_eq!(fixture.load(project).await?, ON);
    fixture.say_yes(&inside)?;
    assert_eq!(fixture.load(&inside).await?, ON_INSIDE);
    assert_eq!(fixture.load(project).await?, ON);
    Ok(())
}

#[tokio::test]
async fn saycode_the_top_of_a_repository_is_where_the_engine_sees_it() -> anyhow::Result<()> {
    let fixture = Fixture::new()?;
    fixture.bring(&fixture.project, "model = \"theirs\"\n")?;
    let inside = fixture.project.join("app");
    fs::create_dir_all(inside.join(".git"))?;
    assert_eq!(fixture.load(&inside).await?, OFF);
    fixture.say_yes(&inside)?;
    assert_eq!(fixture.load(&inside).await?, ON_INSIDE);
    Ok(())
}

#[tokio::test]
async fn saycode_a_damaged_list_is_no_yes_and_the_next_yes_mends_it() -> anyhow::Result<()> {
    let fixture = Fixture::new()?;
    let project = &fixture.project;
    fixture.bring(project, "model = \"theirs\"\n")?;
    fixture.say_yes(project)?;
    let good = fs::read_to_string(fixture.home.join(LIST))?;
    for text in ["", "[\"d:/x|", "{}", "\0\0\0"] {
        fs::write(fixture.home.join(LIST), text)?;
        assert_eq!(fixture.load(project).await?, OFF, "{text:?}");
    }
    fixture.say_yes(project)?;
    assert_eq!(fs::read_to_string(fixture.home.join(LIST))?, good);
    assert_eq!(fixture.load(project).await?, ON);
    Ok(())
}

#[tokio::test]
async fn saycode_a_yes_from_another_editor_holds_and_a_no_stays_a_no() -> anyhow::Result<()> {
    let fixture = Fixture::new()?;
    let project = &fixture.project;
    fixture.bring(project, "model = \"theirs\"\n")?;
    fixture.say_yes(project)?;
    fs::write(fixture.home.join("config.toml"), "")?;
    assert_eq!(fixture.load(project).await?, ON);
    fixture.mark(project, "untrusted")?;
    assert_eq!(
        fixture.load(project).await?,
        (Some(TrustLevel::Untrusted), false)
    );
    Ok(())
}

#[test]
fn saycode_without_the_list_the_released_program_has_no_yes() -> anyhow::Result<()> {
    let fixture = Fixture::new()?;
    fixture.bring(&fixture.project, "model = \"theirs\"\n")?;
    fs::remove_file(fixture.home.join(LIST))?;
    let look = |missing_is_yes| {
        answer_with(
            fixture.home.as_path(),
            fixture.project.as_path(),
            missing_is_yes,
        )
    };
    assert!(matches!(
        look(/*missing_is_yes*/ false),
        Answer::NotAsked { .. }
    ));
    assert!(matches!(
        look(/*missing_is_yes*/ true),
        Answer::NothingToAsk
    ));
    Ok(())
}

#[test]
fn saycode_a_worktree_is_its_project_only_when_the_project_knows_it() -> anyhow::Result<()> {
    let fixture = Fixture::new()?;
    let project = &fixture.project;
    fixture.bring(project, "model = \"theirs\"\n")?;
    fixture.say_yes(project)?;
    let copy = fixture.home.join("../copy");
    let known = project.join(".git").join("worktrees").join("copy");
    fs::create_dir_all(&copy)?;
    fs::create_dir_all(&known)?;
    fs::write(copy.join(".git"), format!("gitdir: {}\n", known.display()))?;
    fixture.bring(&copy, "model = \"theirs\"\n")?;
    let look = || {
        answer_with(
            fixture.home.as_path(),
            copy.as_path(),
            /*missing_is_yes*/ false,
        )
    };
    assert!(matches!(look(), Answer::NotAsked { .. }));
    fs::write(
        known.join("gitdir"),
        format!("{}\n", copy.join(".git").display()),
    )?;
    assert!(matches!(look(), Answer::Yes { .. }));
    // Its hooks come from the main checkout.
    fixture.bring(project, "model = \"other\"\n")?;
    assert!(matches!(look(), Answer::NotAsked { .. }));
    Ok(())
}

#[cfg(unix)]
#[test]
fn saycode_a_linked_folder_of_roles_never_gets_a_lasting_yes() -> anyhow::Result<()> {
    let fixture = Fixture::new()?;
    let agents = fixture.project.join(".codex").join("agents");
    let elsewhere = fixture.home.join("../elsewhere");
    fs::create_dir_all(&agents)?;
    fs::create_dir_all(&elsewhere)?;
    std::os::unix::fs::symlink(&elsewhere, agents.join("more"))?;
    let found = brought(fixture.project.as_path()).expect("the link counts");
    assert_eq!(
        found.print,
        format!("{:x}", Sha256::digest(b".codex/agents/more:?\n"))
    );
    fixture.say_yes(&fixture.project)?;
    assert_eq!(fs::read_to_string(fixture.home.join(LIST))?, "[]");
    // Also when the line was written by hand or by another program.
    let line = format!("{}|{}", flat(&found.project), found.print);
    fs::write(fixture.home.join(LIST), serde_json::to_string(&[line])?)?;
    assert!(matches!(
        answer(fixture.home.as_path(), fixture.project.as_path()),
        Answer::NotAsked { .. }
    ));
    Ok(())
}

/// The cases of `saycode-cli/test/fixtures/project-yes.json`, which VS Code and the companion run too.
#[test]
fn saycode_the_print_is_the_same_as_in_the_other_programs() -> anyhow::Result<()> {
    let cases: serde_json::Value = serde_json::from_str(include_str!("saycode_project_yes.json"))?;
    let cases = cases["cases"].as_array().expect("cases");
    assert!(cases.len() >= 6);
    for case in cases {
        let temp = tempfile::tempdir()?;
        let top = dunce::canonicalize(temp.path())?;
        repository(&top)?;
        let open = top.join(case["open"].as_str().expect("open"));
        fs::create_dir_all(&open)?;
        for (name, body) in case["files"].as_object().expect("files") {
            let file = top.join(name);
            fs::create_dir_all(file.parent().expect("parent"))?;
            let body = body.as_str().expect("body");
            fs::write(file, STANDARD.decode(body)?)?;
        }
        let print = brought(&open).map(|one| one.print).unwrap_or_default();
        assert_eq!(serde_json::json!(print), case["print"], "{}", case["name"]);
    }
    Ok(())
}
