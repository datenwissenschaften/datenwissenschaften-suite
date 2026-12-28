//! Step definitions for the Gherkin features in `tests/features`. Every scenario works in
//! its own temporary folder; paths in the features are relative to it, with `/` separators.

use cucumber::gherkin::Step;
use cucumber::{given, then, when, World};
use std::fs;
use std::path::{PathBuf, MAIN_SEPARATOR_STR};
use std::sync::mpsc;
use std::time::Duration;
use sumi_core::access::Access;
use sumi_core::pipeline::{self, Invocation, Plan, ProjectInfo};
use sumi_core::project::{self, Session};
use sumi_core::sign;
use sumi_core::target::{self, Target};
use sumi_core::tree::{self, Node};
use sumi_core::watch;
use tempfile::TempDir;

#[derive(Debug, World)]
#[world(init = Self::new)]
struct W {
    tmp: TempDir,
    created: Option<PathBuf>,
    changed: Option<bool>,
    read_error: Option<String>,
    target: Option<Target>,
    args: Vec<PathBuf>,
    access: Access,
    custom: Option<String>,
    info: Option<ProjectInfo>,
    plan: Option<Option<Plan>>,
    tree: Vec<Node>,
    signed: Option<Result<PathBuf, String>>,
    form: Vec<u8>,
    shown: String,
    watcher: Option<Box<dyn std::any::Any>>,
    changes: Option<mpsc::Receiver<Vec<PathBuf>>>,
}

impl W {
    fn new() -> Self {
        Self {
            tmp: TempDir::new().expect("temp dir"),
            created: None,
            changed: None,
            read_error: None,
            target: None,
            args: Vec::new(),
            access: Access::default(),
            custom: None,
            info: None,
            plan: None,
            tree: Vec::new(),
            signed: None,
            form: Vec::new(),
            shown: String::new(),
            watcher: None,
            changes: None,
        }
    }

    fn path(&self, rel: &str) -> PathBuf {
        self.tmp.path().join(rel.replace('/', MAIN_SEPARATOR_STR))
    }

    fn touch(&self, rel: &str) {
        let p = self.path(rel);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, "").unwrap();
    }

    fn with_root(&self, text: &str) -> String {
        text.replace("{root}", &self.path("Book").display().to_string())
    }

    fn info(&self) -> &ProjectInfo {
        self.info.as_ref().expect("build detected first")
    }

    fn save_session(&mut self, file: &str, open: &str, active: &str) {
        let path = self.path(file);
        let root = path.parent().unwrap().to_path_buf();
        let mut pf = project::read(&path).unwrap();
        let open: Vec<PathBuf> = list(open).iter().map(|r| root.join(r)).collect();
        let active = root.join(active);
        pf.set_session(&root, &open, Some(&active));
        self.changed = Some(project::write(&path, &pf).unwrap());
    }
}

fn list(text: &str) -> Vec<String> {
    text.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect()
}

// ------------------------------------------------------------------ project files

#[given(expr = "an empty folder {string}")]
fn empty_folder(w: &mut W, dir: String) {
    fs::create_dir_all(w.path(&dir)).unwrap();
}

#[given(expr = "a project folder {string} with project file {string} containing:")]
fn project_with_content(w: &mut W, dir: String, name: String, step: &Step) {
    fs::create_dir_all(w.path(&dir)).unwrap();
    fs::write(w.path(&format!("{dir}/{name}")), step.docstring.as_deref().unwrap_or("")).unwrap();
}

#[given(expr = "a project folder {string} with project file {string}")]
fn project_folder(w: &mut W, dir: String, name: String) {
    fs::create_dir_all(w.path(&dir)).unwrap();
    fs::write(w.path(&format!("{dir}/{name}")), r#"{ "writer": 1 }"#).unwrap();
}

#[when(expr = "I create a project in {string}")]
fn create_project(w: &mut W, dir: String) {
    w.created = Some(project::create(&w.path(&dir)).unwrap());
}

#[then(expr = "{string} exists")]
fn exists(w: &mut W, rel: String) {
    assert!(w.path(&rel).exists(), "{rel} is missing");
}

#[then(expr = "the project file {string} has format version {int}")]
fn format_version(w: &mut W, file: String, version: u32) {
    assert_eq!(project::read(&w.path(&file)).unwrap().writer, version);
}

#[then(expr = "the created project file is {string}")]
fn created_file(w: &mut W, file: String) {
    assert_eq!(w.created.as_ref(), Some(&w.path(&file)));
}

#[then(expr = "the project file {string} has build command {string}")]
fn has_build_command(w: &mut W, file: String, command: String) {
    assert_eq!(project::read(&w.path(&file)).unwrap().build_command.as_deref(), Some(command.as_str()));
}

#[given(expr = "I save the session of {string} with open files {string} and active {string}")]
fn given_session(w: &mut W, file: String, open: String, active: String) {
    w.save_session(&file, &open, &active);
}

#[when(expr = "I save the session of {string} with open files {string} and active {string}")]
fn when_session(w: &mut W, file: String, open: String, active: String) {
    w.save_session(&file, &open, &active);
}

#[then(expr = "the project file {string} lists open files {string} and active {string}")]
fn lists_session(w: &mut W, file: String, open: String, active: String) {
    let pf = project::read(&w.path(&file)).unwrap();
    assert_eq!(pf.open, list(&open));
    assert_eq!(pf.active, Some(active));
}

#[then(expr = "the project file {string} lists open files {string} and no active file")]
fn lists_without_active(w: &mut W, file: String, open: String) {
    let pf = project::read(&w.path(&file)).unwrap();
    assert_eq!(pf.open, list(&open));
    assert_eq!(pf.active, None);
}

#[then(expr = "the session of {string} has open files {string} and active {string}")]
fn session_round_trip(w: &mut W, file: String, open: String, active: String) {
    let path = w.path(&file);
    let dir = file.rsplit_once('/').map(|(d, _)| d.to_string()).unwrap_or_default();
    let session = project::read(&path).unwrap().session(path.parent().unwrap());
    let expected = Session {
        open: list(&open).iter().map(|r| w.path(&format!("{dir}/{r}"))).collect(),
        active: Some(w.path(&format!("{dir}/{active}"))),
    };
    assert_eq!(session, expected);
}

#[then("the last save reported no change")]
fn no_change(w: &mut W) {
    assert_eq!(w.changed, Some(false));
}

#[then(expr = "the project file {string} still has key {string} with value {string}")]
fn keeps_key(w: &mut W, file: String, key: String, value: String) {
    let json: serde_json::Value = serde_json::from_str(&fs::read_to_string(w.path(&file)).unwrap()).unwrap();
    assert_eq!(json[&key], serde_json::Value::String(value));
}

#[when(expr = "I read the project file {string}")]
fn read_project(w: &mut W, file: String) {
    w.read_error = project::read(&w.path(&file)).err().map(|e| e.to_string());
}

#[then(expr = "reading fails with a message that mentions {string}")]
fn read_fails(w: &mut W, needle: String) {
    let message = w.read_error.as_deref().expect("reading should fail");
    assert!(message.contains(&needle), "{message}");
}

// ------------------------------------------------------------------ opening

#[given(expr = "a file {string}")]
fn a_file(w: &mut W, rel: String) {
    w.touch(&rel);
}

#[when(expr = "I classify {string}")]
fn classify(w: &mut W, rel: String) {
    w.target = Some(target::classify(&w.path(&rel)));
}

#[then(expr = "it opens as the project rooted at {string} with project file {string}")]
fn opens_project(w: &mut W, root: String, file: String) {
    assert_eq!(
        w.target,
        Some(Target::Project {
            root: w.path(&root),
            file: w.path(&file)
        })
    );
}

#[then(expr = "it opens as the folder {string}")]
fn opens_folder(w: &mut W, root: String) {
    assert_eq!(w.target, Some(Target::Folder { root: w.path(&root) }));
}

#[then(expr = "it opens as the Markdown file {string}")]
fn opens_markdown(w: &mut W, file: String) {
    assert_eq!(w.target, Some(Target::Markdown { path: w.path(&file) }));
}

#[then("it is not opened")]
fn not_opened(w: &mut W) {
    assert!(matches!(w.target, Some(Target::Unsupported { .. })), "{:?}", w.target);
}

#[when(expr = "the command line is {string}")]
fn command_line(w: &mut W, line: String) {
    let args: Vec<String> = line.split_whitespace().map(String::from).collect();
    w.args = target::from_args(&args, w.tmp.path());
}

#[when(expr = "the command line is {string} followed by an empty argument")]
fn command_line_with_empty(w: &mut W, program: String) {
    w.args = target::from_args(&[program, String::new()], w.tmp.path());
}

#[then("there are no paths to open")]
fn no_paths(w: &mut W) {
    assert_eq!(w.args, Vec::<PathBuf>::new());
}

#[then(expr = "the paths to open are {string}")]
fn paths_to_open(w: &mut W, expected: String) {
    let expected: Vec<PathBuf> = list(&expected).iter().map(|r| w.path(r)).collect();
    assert_eq!(w.args, expected);
}

// ------------------------------------------------------------------ access

#[given(expr = "the open project root is {string}")]
fn root_is(w: &mut W, root: String) {
    let p = w.path(&root);
    w.access.set_root(Some(p));
}

#[when(expr = "the open project root becomes {string}")]
fn root_becomes(w: &mut W, root: String) {
    let p = w.path(&root);
    w.access.set_root(Some(p));
}

#[given("no project is open")]
fn no_project(w: &mut W) {
    w.access.set_root(None);
}

#[given(expr = "the user opened {string}")]
fn user_opened(w: &mut W, rel: String) {
    let p = w.path(&rel);
    w.access.allow_file(&p);
}

#[then(expr = "{string} may be edited")]
fn may_edit(w: &mut W, rel: String) {
    assert!(w.access.check_edit(&w.path(&rel)).is_ok());
}

#[then(expr = "{string} may not be edited")]
fn may_not_edit(w: &mut W, rel: String) {
    assert!(w.access.check_edit(&w.path(&rel)).is_err());
}

#[then(expr = "{string} may be managed")]
fn may_manage(w: &mut W, rel: String) {
    assert!(w.access.check_manage(&w.path(&rel)).is_ok());
}

#[then(expr = "{string} may not be managed")]
fn may_not_manage(w: &mut W, rel: String) {
    assert!(w.access.check_manage(&w.path(&rel)).is_err());
}

// ------------------------------------------------------------------ build

#[given(expr = "a project folder {string} containing {string}")]
fn folder_containing(w: &mut W, dir: String, files: String) {
    fs::create_dir_all(w.path(&dir)).unwrap();
    for f in list(&files) {
        w.touch(&format!("{dir}/{f}"));
    }
}

#[given(expr = "the custom build command is {string}")]
fn custom_command(w: &mut W, command: String) {
    w.custom = Some(command).filter(|c| !c.is_empty());
}

#[when(expr = "the build of {string} is detected")]
fn detect(w: &mut W, dir: String) {
    w.info = Some(pipeline::detect(&w.path(&dir), w.custom.as_deref(), true));
}

#[when(expr = "the build of {string} is detected without make")]
fn detect_without_make(w: &mut W, dir: String) {
    w.info = Some(pipeline::detect(&w.path(&dir), w.custom.as_deref(), false));
}

#[then(expr = "the build label is {string}")]
fn build_label(w: &mut W, label: String) {
    assert_eq!(w.info().build.as_ref().map(|b| b.label()), Some(label.as_str()));
}

#[then("there is no detected build")]
fn no_build(w: &mut W) {
    assert_eq!(w.info().build, None);
}

fn names(paths: &[String]) -> Vec<String> {
    paths.iter().map(|p| p.rsplit(['\\', '/']).next().unwrap().to_string()).collect()
}

#[then(expr = "the filters are {string}")]
fn filters(w: &mut W, expected: String) {
    assert_eq!(names(&w.info().filters), list(&expected));
}

#[then(expr = "the templates are {string}")]
fn templates(w: &mut W, expected: String) {
    assert_eq!(names(&w.info().templates), list(&expected));
}

#[when(expr = "I ask how to build {string}")]
fn plan_for(w: &mut W, file: String) {
    let file = w.path(&file);
    w.plan = Some(pipeline::plan(w.info(), Some(&file)));
}

#[when("I ask how to build nothing in particular")]
fn plan_for_nothing(w: &mut W) {
    w.plan = Some(pipeline::plan(w.info(), None));
}

fn planned(w: &W) -> &Plan {
    w.plan.as_ref().expect("plan asked for").as_ref().expect("a build plan")
}

#[then(regex = r"^the shell command is: (.+)$")]
fn shell_command(w: &mut W, command: String) {
    assert_eq!(
        planned(w).invocation,
        Invocation::Shell {
            command: w.with_root(&command)
        }
    );
}

#[then(expr = "the program is {string} with arguments {string}")]
fn program_is(w: &mut W, program: String, args: String) {
    let args: Vec<String> = args.split(", ").map(|a| w.with_root(a)).collect();
    assert_eq!(planned(w).invocation, Invocation::Direct { program, args });
}

#[then(expr = "the output folder to create is {string}")]
fn output_folder(w: &mut W, dir: String) {
    assert_eq!(planned(w).create_dir, Some(PathBuf::from(w.with_root(&dir))));
}

#[then("there is nothing to build")]
fn nothing_to_build(w: &mut W) {
    assert_eq!(w.plan, Some(None));
}

// ------------------------------------------------------------------ tree

#[when(expr = "I read the tree of {string}")]
fn read_tree(w: &mut W, dir: String) {
    w.tree = tree::read_tree(&w.path(&dir));
}

#[then(expr = "the top level of the tree is {string}")]
fn top_level(w: &mut W, expected: String) {
    let got: Vec<&str> = w.tree.iter().map(Node::name).collect();
    assert_eq!(got, list(&expected));
}

#[then(expr = "{string} contains {string}")]
fn dir_contains(w: &mut W, dir: String, expected: String) {
    let Some(Node::Dir { children, .. }) = w.tree.iter().find(|n| n.name() == dir) else {
        panic!("no folder {dir} in the tree");
    };
    let got: Vec<&str> = children.iter().map(Node::name).collect();
    assert_eq!(got, list(&expected));
}

// ------------------------------------------------------------------ signing

const PDF: &[u8] = b"%PDF-1.7 a policy";

#[when(expr = "{string} is to be signed")]
fn to_be_signed(w: &mut W, pdf: String) {
    let root = w.access.root().expect("a project is open").to_path_buf();
    w.signed = Some(sign::signed_path(&root, &w.path(&pdf)).map_err(|e| e.to_string()));
}

#[then(expr = "the signed copy is {string}")]
fn signed_copy(w: &mut W, expected: String) {
    let want = w.path(&expected);
    assert_eq!(w.signed.clone().expect("signing was tried"), Ok(want));
}

#[then(expr = "signing is refused with {string}")]
fn signing_refused(w: &mut W, text: String) {
    let got = w.signed.clone().expect("signing was tried").expect_err("signing should be refused");
    assert!(got.contains(&text), "{got:?} lacks {text:?}");
}

#[when(expr = "the request for {string} is built with the boundary {string}")]
fn request_built(w: &mut W, name: String, boundary: String) {
    w.form = sign::form(&boundary, &name, PDF);
}

#[then(expr = "the request body is the form field {string} named {string} holding the PDF, closed by {string}")]
fn request_body(w: &mut W, field: String, name: String, boundary: String) {
    let head = format!("--{boundary}\r\nContent-Disposition: form-data; name=\"{field}\"; filename=\"{name}\"\r\nContent-Type: application/pdf\r\n\r\n");
    let want = [head.as_bytes(), PDF, format!("\r\n--{boundary}--\r\n").as_bytes()].concat();
    assert_eq!(String::from_utf8_lossy(&w.form), String::from_utf8_lossy(&want));
}

#[when(expr = "the service answers {int} with {string}")]
fn service_answers(w: &mut W, status: u16, body: String) {
    w.shown = sign::refusal(status, &body);
}

#[then(expr = "Sumi shows {string}")]
fn sumi_shows(w: &mut W, message: String) {
    assert_eq!(w.shown, message);
}

// ------------------------------------------------------------------ changes made outside

#[when(expr = "I watch {string}")]
fn watch_path(w: &mut W, rel: String) {
    let (tx, rx) = mpsc::channel();
    let watcher = watch::watch(&w.path(&rel), move |paths| {
        let _ = tx.send(paths);
    });
    w.watcher = watcher.map(|x| Box::new(x) as Box<dyn std::any::Any>);
    w.changes = Some(rx);
}

#[when(expr = "another program writes {string}")]
fn write_outside(w: &mut W, rel: String) {
    fs::write(w.path(&rel), "changed outside").expect("write");
}

#[when(expr = "another program replaces {string}")]
fn replace_outside(w: &mut W, rel: String) {
    let tmp = w.path("save.tmp");
    fs::write(&tmp, "changed outside").expect("write");
    fs::rename(tmp, w.path(&rel)).expect("rename");
}

/// Every path reported until a second passes without a report.
fn reported(w: &W) -> Vec<PathBuf> {
    let rx = w.changes.as_ref().expect("watched");
    std::iter::from_fn(|| rx.recv_timeout(Duration::from_secs(1)).ok()).flatten().collect()
}

#[then(expr = "the change of {string} is reported")]
fn change_reported(w: &mut W, rel: String) {
    let found = reported(w);
    assert!(found.contains(&w.path(&rel)), "{found:?}");
}

#[then(expr = "only the change of {string} is reported")]
fn only_change_reported(w: &mut W, rel: String) {
    let found = reported(w);
    assert!(!found.is_empty() && found.iter().all(|p| *p == w.path(&rel)), "{found:?}");
}

fn main() {
    futures::executor::block_on(W::cucumber().fail_on_skipped().run_and_exit("tests/features"));
}
