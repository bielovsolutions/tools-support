// ────────────────────────────────────────────────────────────
//   Tools Support
//   Design and development, from first sketch to release:
//   Bielov Solutions · https://www.bielovsolutions.com
// ────────────────────────────────────────────────────────────

use super::*;
use ts_core::i18n::Language;
use ts_core::input::InputEvent;
use ts_core::team::Role;
use ts_core::trigger::Decision;

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ts-store-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    dir
}

fn type_word(store: &Store, word: &str) -> Decision {
    let mut live = store.live.lock().unwrap();
    word.chars()
        .map(|c| live.engine.handle(InputEvent::Char(c)))
        .last()
        .unwrap()
}

fn now() -> DateTime<Utc> {
    "2026-12-29T12:00:00Z".parse().unwrap()
}

fn trigger(word: &str, response: &str) -> Trigger {
    Trigger {
        word: word.into(),
        response: response.into(),
        category: None,
    }
}

#[test]
fn saved_trigger_works_and_a_disabled_set_does_not() {
    let dir = temp("triggers");
    let mut store = Store::open(dir.clone(), None).unwrap();
    store
        .edit_trigger(true, None, Some(trigger(".hi", "Hello")))
        .unwrap();
    assert!(matches!(type_word(&store, ".hi "), Decision::Expand(_)));

    let settings = Settings {
        custom_triggers: false,
        ..store.settings.clone()
    };
    store.set_settings(settings).unwrap();
    assert_eq!(type_word(&store, ".hi "), Decision::Pass);

    assert!(store.edit_trigger(true, None, Some(trigger("a b", "x"))).is_err());
    assert!(store.edit_trigger(true, None, Some(trigger(".HI", "x"))).is_err());
    assert_eq!(store.triggers().1.len(), 1);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn edits_either_set_and_keeps_the_hand_written_file() {
    let dir = temp("edit");
    let mut store = Store::open(dir.clone(), None).unwrap();
    let written = "; my notes\n:?:a::one\n:?:b::two\n";
    fs::write(store.base_path(), written).unwrap();

    store
        .edit_trigger(false, Some("A"), Some(trigger("c", "three")))
        .unwrap();
    store.edit_trigger(false, Some("b"), None).unwrap();
    store
        .edit_trigger(true, None, Some(trigger(".bulk", "x")))
        .unwrap();
    assert_eq!(store.triggers().0, [trigger("c", "three")]);
    assert_eq!(
        fs::read_to_string(dir.join("triggers/base.bak")).unwrap(),
        written
    );

    // Several at once, from both sets, ignoring case.
    store
        .edit_trigger(false, None, Some(trigger("d", "four")))
        .unwrap();
    store
        .delete_triggers(&[(true, ".BULK".into()), (false, "C".into())])
        .unwrap();
    assert!(store.triggers().1.iter().all(|t| t.word != ".bulk"));
    assert_eq!(store.triggers().0, [trigger("d", "four")]);
    assert!(store.edit_trigger(false, Some("b"), None).is_err());
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn backup_moves_data_and_a_damaged_file_is_kept() {
    let (from, to) = (temp("from"), temp("to"));
    let mut source = Store::open(from.clone(), None).unwrap();
    source.add_tickets(now(), 3).unwrap();
    let file = from.join("backup.json");
    source.export(&file, Parts::ALL).unwrap();

    let mut target = Store::open(to.clone(), None).unwrap();
    target.import(&file, Parts::ALL, now()).unwrap();
    assert_eq!(target.ledger, source.ledger);
    assert!(
        target
            .import(&from.join("settings.json"), Parts::ALL, now())
            .is_err()
    );
    assert_eq!(Store::inspect_backup(&file).unwrap().parts, Parts::ALL);

    fs::write(to.join("tickets.json"), "{").unwrap();
    let reopened = Store::open(to.clone(), None).unwrap();
    assert_eq!(reopened.state("0", false).warnings.len(), 1);
    assert_eq!(fs::read_to_string(to.join("tickets.damaged")).unwrap(), "{");
    fs::remove_dir_all(from).unwrap();
    fs::remove_dir_all(to).unwrap();
}

#[test]
fn a_disguised_picture_and_a_huge_trigger_file_are_refused() {
    let dir = temp("hostile");
    let store = Store::open(dir.clone(), None).unwrap();
    fs::write(store.overlay_dir().join("a.png"), "<script>").unwrap();
    assert!(store.overlay_picture("a.png").is_err());
    assert!(store.overlay_picture("..\\a.png").is_err());
    fs::File::create(store.custom_path())
        .unwrap()
        .set_len(MAX_TRIGGER_FILE + 1)
        .unwrap();
    let store = Store::open(dir.clone(), None).unwrap();
    assert_eq!(store.state("1", false).warnings.len(), 1);
    fs::remove_dir_all(dir).unwrap();
}

fn hello() -> Request {
    Request::Hello { tickets: 0 }
}

#[test]
fn without_a_server_the_first_token_opens_a_team_here() {
    let dir = temp("team");
    // The app may be open while the token is made.
    let mut store = Store::open(dir.clone(), None).unwrap();
    assert!(store.state("1", false).needs_lead);
    assert!(first_lead(&dir, " ", now()).is_err());
    let lost = first_lead(&dir, "Анна Белова", Utc::now()).unwrap();
    let lead = first_lead(&dir, "Анна Белова", Utc::now()).unwrap();
    assert!(store.local_answer(&lost, &hello(), Utc::now()).is_err());
    assert!(store.local_answer("wrong", &hello(), now()).is_err());
    let answer = store.local_answer(&lead, &hello(), Utc::now()).unwrap();
    store.sign_in(&lead, answer, Utc::now()).unwrap();
    assert!(!store.state("1", false).needs_lead);
    assert!(first_lead(&dir, "Другой", Utc::now()).is_err());

    // The next start remembers the person, and the files do not hold the token.
    let mut store = Store::open(dir.clone(), None).unwrap();
    let state = store.state("1", false);
    let account = state.account.unwrap();
    assert_eq!((account.role, account.name.as_str()), (Role::Lead, "Анна Белова"));
    assert_eq!(store.token(), Some(lead.clone()));
    for file in ["members.json", "session.json"] {
        assert!(!fs::read_to_string(dir.join(file)).unwrap().contains(&lead));
    }
    store.sign_out().unwrap();
    assert!(store.state("1", false).account.is_none());
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn with_a_server_the_last_answer_lasts_three_days() {
    let dir = temp("offline");
    let address = Some("https://example.com".to_owned());
    let mut store = Store::open(dir.clone(), address.clone()).unwrap();
    // No way in without the server.
    assert!(!store.state("1", false).needs_lead);
    let answer = || Answer {
        triggers: Some("one".into()),
        release: Some("1.10.0".into()),
        ..Answer::default()
    };
    let start = Utc::now();
    store.sign_in("token", answer(), start).unwrap();
    let mut store = Store::open(dir.clone(), address).unwrap();
    assert!(store.account(start + Duration::days(2)).is_some());
    assert!(store.account(start + Duration::days(4)).is_none());

    // An answer to the token of someone who has signed out changes nothing.
    store.refresh("other", answer(), start).unwrap();
    assert!(!store.state("1.9.0", false).server.online);
    store.refresh("token", answer(), start).unwrap();
    let server = store.state("1.9.0", false).server;
    assert!(server.online && server.triggers);
    assert_eq!(server.release.as_deref(), Some("1.10.0"));
    assert_eq!(store.state("1.10.0", false).server.release, None);

    store
        .set_base(b":?:a::b".to_vec(), Some("one".into()), start)
        .unwrap();
    assert!(!store.state("1", false).server.triggers);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn resolving_duplicates_keeps_lines_added_in_notepad() {
    let dir = temp("duplicates");
    let mut store = Store::open(dir.clone(), None).unwrap();
    fs::write(store.base_path(), ":?:a::base\n").unwrap();
    fs::write(store.custom_path(), ":?:a::own\n").unwrap();
    store.reload_triggers().unwrap();
    // Added by hand after the app has read the file.
    fs::write(store.custom_path(), ":?:a::own\n:?:new::text\n").unwrap();
    store.resolve_duplicates(&["a".into()], &[]).unwrap();
    assert_eq!(store.triggers().0, [trigger("a", "base")]);
    assert_eq!(store.triggers().1, [trigger("new", "text")]);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_reset_keeps_the_language() {
    let dir = temp("language");
    let mut store = Store::open(dir.clone(), None).unwrap();
    store.settings.language = Language::English;
    store.settings.instant_triggers = true;
    store.reset_settings().unwrap();
    i18n::set(Language::Russian);
    assert_eq!(store.settings.language, Language::English);
    assert!(!store.settings.instant_triggers);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn only_cache_folders_are_measured() {
    let dir = temp("cache");
    for (folder, size) in [
        ("Default/Cache/Cache_Data", 700),
        ("Default/Code Cache/js", 300),
        ("Default/Sessions", 5000),
    ] {
        fs::create_dir_all(dir.join(folder)).unwrap();
        fs::write(dir.join(folder).join("data"), vec![0; size]).unwrap();
    }
    assert_eq!(files::cache_size(&dir), 1000);
    assert_eq!(files::cache_size(&dir.join("missing")), 0);
    fs::remove_dir_all(dir).unwrap();
}
