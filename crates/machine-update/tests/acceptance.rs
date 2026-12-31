//! Steps for `features/machine_update.feature`. The fixtures are signed with a throwaway test key
//! (`fixtures/test.key.pub`, made with `tauri signer generate`; its private half was discarded).

use cucumber::{given, then, when, World};
use std::path::PathBuf;
use suite_machine_update::{in_use, offer, suite_apps, task_xml, verify, Offer, PUBKEY, RELEASES};

#[derive(Debug, Default, World)]
struct W {
    key: String,
    installed: String,
    manifest: String,
    bytes: Vec<u8>,
    exe: PathBuf,
    xml: String,
    programs: Vec<(String, String)>,
}

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("features/fixtures").join(name)
}

fn read(name: &str) -> String {
    std::fs::read_to_string(fixture(name)).unwrap().trim().to_string()
}

fn manifest(version: &str, url: &str, signature: &str) -> String {
    serde_json::json!({ "version": version, "platforms": { "windows-x86_64": { "url": url, "signature": signature } } }).to_string()
}

fn release_url(file: &str, version: &str) -> String {
    format!("{RELEASES}download/v{version}/{file}")
}

impl W {
    fn offered(&self) -> Result<Option<Offer>, String> {
        offer(&self.installed, &self.manifest)
    }
    fn checked(&self, key: &str) -> Result<(), String> {
        let offer = self.offered().unwrap().expect("an offer");
        verify("Kami", &offer, &self.bytes, key)
    }
}

#[given("the test signing key")]
fn test_key(w: &mut W) {
    w.key = read("test.key.pub");
}

#[given("these programs are installed for all users:")]
fn programs(w: &mut W, step: &cucumber::gherkin::Step) {
    w.programs = step.table.as_ref().unwrap().rows.iter().map(|r| (r[0].clone(), r[1].clone())).collect();
}

#[then(expr = "the updater looks after {string} in that order")]
fn looks_after(w: &mut W, apps: String) {
    assert_eq!(suite_apps(w.programs.clone()).join(", "), apps);
}

#[given(expr = "Kami {word} is installed")]
fn installed(w: &mut W, v: String) {
    w.installed = v;
}

#[given(expr = "the release manifest announces Kami {word}")]
#[when(expr = "the release manifest announces Kami {word}")]
fn announces(w: &mut W, v: String) {
    let file = format!("Kami_{v}_x64-setup.exe");
    let sig = std::fs::read_to_string(fixture(&format!("{file}.sig"))).unwrap_or_else(|_| read("Kami_9.9.9_x64-setup.exe.sig"));
    w.manifest = manifest(&v, &release_url(&file, &v), sig.trim());
}

#[when(expr = "the release manifest announces Kami {word} at {string}")]
fn announces_at(w: &mut W, v: String, url: String) {
    w.manifest = manifest(&v, &url, &read("Kami_9.9.9_x64-setup.exe.sig"));
}

#[when(expr = "the release manifest is {string}")]
fn manifest_is(w: &mut W, body: String) {
    w.manifest = body;
}

#[given("the release manifest announces Kami 9.9.9 with Tomo's installer and signature")]
fn announces_tomo(w: &mut W) {
    let file = "Tomo_9.9.9_x64-setup.exe";
    w.manifest = manifest("9.9.9", &release_url(file, "9.9.9"), &read(&format!("{file}.sig")));
}

#[given("the release manifest announces Kami 9.9.9 with the signature made for 9.9.8")]
fn announces_old_signature(w: &mut W) {
    let file = "Kami_9.9.9_x64-setup.exe";
    w.manifest = manifest("9.9.9", &release_url(file, "9.9.9"), &read(&format!("{file}.v998.sig")));
}

#[when(expr = "the download is the signed {word} 9.9.9 installer")]
fn download(w: &mut W, app: String) {
    w.bytes = std::fs::read(fixture(&format!("{app}_9.9.9_x64-setup.exe"))).unwrap();
}

#[when("the download is the Kami 9.9.9 installer with one byte changed")]
fn download_tampered(w: &mut W) {
    w.bytes = std::fs::read(fixture("Kami_9.9.9_x64-setup.exe")).unwrap();
    w.bytes[0] ^= 1;
}

#[then(expr = "Kami {word} is offered")]
fn is_offered(w: &mut W, v: String) {
    let offer = w.offered().unwrap().expect("an offer");
    assert_eq!(offer.version.to_string(), v);
}

#[then("nothing is offered")]
fn nothing(w: &mut W) {
    assert_eq!(w.offered(), Ok(None));
}

#[then("the offer is refused")]
fn offer_refused(w: &mut W) {
    assert!(w.offered().is_err(), "{:?}", w.offered());
}

#[then("the installer is accepted")]
fn accepted(w: &mut W) {
    assert_eq!(w.checked(&w.key), Ok(()));
}

#[then("the installer is refused")]
fn refused(w: &mut W) {
    assert!(w.checked(&w.key).is_err());
}

#[then("the installer is refused with the suite's real key")]
fn refused_real_key(w: &mut W) {
    assert!(w.checked(PUBKEY).is_err());
}

#[given("an app whose exe is running")]
fn running(w: &mut W) {
    w.exe = std::env::current_exe().unwrap();
}

#[given("an app whose exe is not running")]
fn not_running(w: &mut W) {
    w.exe = fixture("Kami_9.9.9_x64-setup.exe");
}

#[then("it counts as in use")]
fn counts_in_use(w: &mut W) {
    assert!(in_use(&w.exe));
}

#[then("it does not count as in use")]
fn not_in_use(w: &mut W) {
    assert!(!in_use(&w.exe));
}

#[when(expr = "the task is described for {string}")]
fn describe(w: &mut W, exe: String) {
    w.xml = task_xml(std::path::Path::new(&exe));
}

#[then("it runs that exe as SYSTEM, at boot and every 4 hours, one run at a time")]
fn runs(w: &mut W) {
    for part in [
        r#"<Command>"C:\Program Files\Tomo\suite-update.exe"</Command>"#,
        "<UserId>S-1-5-18</UserId>",
        "<BootTrigger>",
        "<Interval>PT4H</Interval>",
        "<MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>",
    ] {
        assert!(w.xml.contains(part), "{part}");
    }
    assert!(!w.xml.contains("<Arguments>"), "the task takes no arguments");
}

#[then("signed-in users may read and start it, and only SYSTEM and administrators may change it")]
fn security(w: &mut W) {
    let sd = w.xml.split("<SecurityDescriptor>").nth(1).and_then(|s| s.split('<').next()).unwrap();
    assert_eq!(sd, "D:(A;;FA;;;SY)(A;;FA;;;BA)(A;;GRGX;;;AU)");
}

fn main() {
    futures::executor::block_on(W::cucumber().fail_on_skipped().run_and_exit("features"));
}
