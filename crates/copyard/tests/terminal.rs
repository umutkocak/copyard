//! Starts the program the way a terminal and an assistant do. None of these commands opens a
//! window or touches the clipboard.

mod shared;

use std::{
    fs,
    io::{BufRead, BufReader, Write},
    process::Stdio,
};

use copyard_core::{assistants::Sessions, settings::Settings};
use serde_json::{Value, json};
use shared::{Folder, NOTE, TOKEN};

#[test]
fn list_and_search() {
    let folder = Folder::filled();
    let text = folder.text(&["list"]);
    let ids: Vec<&str> = text.lines().map(|line| line.split_whitespace().next().unwrap()).collect();
    assert_eq!(ids, ["4", "3", "2", "1"]);
    assert!(text.contains("40 × 30") && text.contains("Password or key") && !text.contains("ghp_"));
    assert!(!text.contains('\u{1b}'), "no colours for a program");

    assert_eq!(folder.text(&["list", "--limit", "2"]).lines().count(), 2);
    assert_eq!(folder.text(&["list", "--limit", "0"]).lines().count(), 4);
    for (arguments, id) in [
        (&["search", "harbour", "--type", "link"][..], "3"),
        (&["search", "in:Work notes"], "3"),
        (&["search", "--folder=work", "--app", "Notes", "--since", "today", "harbour"], "3"),
        (&["search", "YANASTI"], "1"),
        (&["list", "type:image"], "4"),
    ] {
        let text = folder.text(arguments);
        assert_eq!((text.lines().count(), text.split_whitespace().next()), (1, Some(id)), "{arguments:?}");
    }
    assert!(folder.text(&["folders"]).starts_with("Work notes  1 clip"));
}

#[test]
fn json_has_one_object_per_line() {
    let folder = Folder::filled();
    let text = folder.text(&["search", "harbour", "--json"]);
    let clips: Vec<Value> = text.lines().map(|line| serde_json::from_str(line).unwrap()).collect();
    assert_eq!((clips.len(), &clips[0]["id"], &clips[0]["folder"]), (2, &3.into(), &"Work notes".into()));
    assert_eq!(
        (&clips[1]["text"], &clips[1]["complete"]),
        (&"…the harbour is quiet  ".into(), &false.into())
    );
    let newest = folder.text(&["list", "Gemi", "--json"]);
    let newest: Value = serde_json::from_str(&newest).unwrap();
    assert_eq!((&newest["text"], &newest["complete"]), (&NOTE.into(), &true.into()));
    assert!(clips[0]["copied_at"].as_str().unwrap().ends_with('Z'));
    let all = folder.text(&["search", "docs.example.org", "--json"]);
    let sites: Vec<Value> =
        all.lines().map(|line| serde_json::from_str::<Value>(line).unwrap()["site"].clone()).collect();
    // Not the one of the password.
    assert_eq!(sites.iter().filter(|site| **site == json!("docs.example.org")).count(), 3, "{all}");
    assert_eq!(sites.iter().filter(|site| site.is_null()).count(), sites.len() - 3);
    let folders: Value = serde_json::from_str(&folder.text(&["folders", "--json"])).unwrap();
    assert_eq!(folders, json!({ "id": 1, "name": "Work notes", "inside": [], "clips": 1 }));
}

#[test]
fn exit_codes() {
    let folder = Folder::filled();
    let empty = Folder::empty();
    for (folder, code, arguments, words) in [
        (&folder, 1, &["search", "xylophone"][..], "Nothing found."),
        (&folder, 1, &["show", "99"], "There is no such clip."),
        (&folder, 1, &["show", "1", "--format", "html"], "has no HTML"),
        (&empty, 1, &["list"], "There are no clips yet."),
        (&folder, 2, &["search"], "needs words"),
        (&folder, 2, &["list", "--limt", "3"], "not an option"),
        (&folder, 2, &["list", "--folder", "Nope"], "There are: Work notes."),
        (&folder, 2, &["list", "--app", "Nope"], "No clips come from"),
        (&folder, 2, &["list", "--since", "ever"], "--since takes"),
        (&folder, 2, &["show", "one"], "not the number"),
        (&folder, 2, &["show"], "takes the number"),
        (&folder, 2, &["show", "2"], "--reveal"),
        (&folder, 2, &["serch"], "“copyard search”"),
        (&folder, 2, &["add"], "no text"),
        (&folder, 2, &["mcp", "--setup", "nobody"], "claude-code"),
        (&folder, 3, &["copy", "1"], "not running"),
        (&folder, 3, &["show", "1", "--out", "no such folder/a"], "could not be written"),
    ] {
        let (found, output, errors) = folder.run(arguments, b"");
        assert_eq!((found, output.as_slice()), (code, &b""[..]), "{arguments:?}: {errors}");
        assert!(errors.contains(words) && errors.lines().count() == 1, "{arguments:?}: {errors}");
        assert!(!errors.contains(TOKEN));
    }
    assert_eq!(fs::read_dir(empty.path()).unwrap().count(), 0, "reading leaves nothing behind");
}

#[test]
fn a_history_of_an_older_copyard_is_brought_up_to_date() {
    let folder = Folder::filled();
    let database = folder.path().join("clips/clips.db");
    let conn = rusqlite::Connection::open(database).unwrap();
    // Everything the steps after version 2 added.
    for trigger in conn
        .prepare("SELECT name FROM sqlite_schema WHERE type = 'trigger' AND name LIKE 'sync_%'")
        .unwrap()
        .query_map([], |row| row.get::<_, String>(0))
        .unwrap()
        .collect::<Result<Vec<_>, _>>()
        .unwrap()
    {
        conn.execute_batch(&format!("DROP TRIGGER {trigger}")).unwrap();
    }
    conn.execute_batch(
        "DROP VIEW sync_now; DROP TABLE sync_state; DROP TABLE sync_devices;
         DROP TABLE sync_clips; DROP TABLE sync_groups;
         DROP INDEX clips_by_topic; DROP INDEX clips_without_topic; ALTER TABLE clips DROP COLUMN topic;
         DROP TRIGGER clips_loosened; DROP INDEX clips_loose; ALTER TABLE clips DROP COLUMN loose_since;
         DROP TABLE import_additions; DROP INDEX clips_imported;
         ALTER TABLE clips DROP COLUMN import; ALTER TABLE groups DROP COLUMN import;
         DROP TABLE imports; PRAGMA user_version = 2;",
    )
    .unwrap();
    drop(conn);
    assert_eq!(folder.text(&["show", "1"]), NOTE);
}

#[test]
fn show_gives_every_byte() {
    let folder = Folder::filled();
    assert_eq!(folder.text(&["show", "1"]), NOTE);
    assert_eq!(folder.text(&["show", "#2", "--reveal"]), TOKEN);
    assert_eq!(folder.text(&["show", "3", "--format", "html"]), "<a>https://example.com/harbour</a>");
    let (_, png, _) = folder.run(&["show", "4"], b"");
    assert!(png.starts_with(b"\x89PNG\r\n\x1a\n"));
    let file = folder.path().join("picture.png");
    assert_eq!(folder.text(&["show", "4", "--out", file.to_str().unwrap()]), "");
    assert_eq!(fs::read(file).unwrap(), png);
}

#[test]
fn add_without_a_running_copyard() {
    let folder = Folder::empty();
    assert_eq!(folder.text(&["add", "two", "words", "--title", "A title"]), "1\n");
    let (code, output, _) = folder.run(&["add", "-"], "çay\r\nsimit\r\n".as_bytes());
    assert_eq!((code, output.as_slice()), (0, &b"2\n"[..]));
    assert_eq!(
        (folder.text(&["show", "1"]), folder.text(&["show", "2"])),
        ("two words".into(), "çay\nsimit".into())
    );
    assert!(folder.text(&["list"]).contains("A title"));
    let (code, _, errors) = folder.run(&["add"], b"\xff\xfe");
    assert_eq!((code, errors.trim()), (3, "Standard input is not UTF-8 text."));

    let mut settings = Settings::default();
    settings.capture.skip_secrets = true;
    settings.save(&folder.path().join("settings.json")).unwrap();
    let (code, _, errors) = folder.run(&["add", TOKEN], b"");
    assert!(code == 3 && errors.contains("not to keep those"), "{errors}");
    assert_eq!(folder.text(&["list"]).lines().count(), 2);
}

#[test]
fn everything_goes_out_and_comes_in_again() {
    let (folder, other) = (Folder::filled(), Folder::empty());
    let file = folder.path().join("all.zip");
    let file = file.to_str().unwrap();
    let said = folder.text(&["export", file]);
    assert!(said.starts_with("Saved 3 clips in "), "{said}");
    assert!(said.ends_with("1 clip that looks like a password was left out.\n"), "{said}");
    let (code, _, errors) = folder.run(&["export", file, "--secrets"], b"");
    assert!(code == 2 && errors.contains("add --replace"), "{errors}");
    assert!(folder.text(&["export", file, "--secrets", "--replace"]).starts_with("Saved 4 clips in "));

    assert_eq!(other.text(&["import", file]), "4 clips came in from all.zip.\n");
    assert_eq!(other.text(&["import", file]), "Nothing new in all.zip. 4 were here already.\n");
    assert!(other.text(&["list", "--folder", "Work notes"]).contains("example.com/harbour"));

    // One folder, into a folder.
    let said = folder.text(&["export", folder.path().to_str().unwrap(), "--folder", "work notes"]);
    assert!(said.starts_with("Saved 1 clip in ") && said.contains("Copyard 2") && said.contains(".zip"));
}

#[test]
fn what_cannot_go_out_or_come_in_is_explained() {
    let folder = Folder::filled();
    let nothing = folder.path().join("nothing.txt");
    fs::write(&nothing, "no database and no ZIP file").unwrap();
    let nothing = nothing.to_str().unwrap();
    for (code, arguments, words) in [
        (2, &["import"][..], "takes the name of a program"),
        (3, &["import", "no such file.zip"], "Nothing came in from no such file.zip."),
        (3, &["import", nothing], "There are no clips in it that Copyard can read."),
        (2, &["export"], "takes the file to write"),
        (2, &["export", nothing], "is there already"),
        (2, &["export", "new.zip", "--folder", "Nope"], "There are: Work notes."),
        (3, &["export", "no such folder/new.zip"], "could not write there"),
    ] {
        let (found, output, errors) = folder.run(arguments, b"");
        assert_eq!((found, output.as_slice()), (code, &b""[..]), "{arguments:?}: {errors}");
        assert!(errors.contains(words) && errors.lines().count() == 1, "{arguments:?}: {errors}");
    }
}

#[test]
fn help_and_version() {
    let folder = Folder::empty();
    assert_eq!(folder.text(&["version"]), concat!("Copyard ", env!("CARGO_PKG_VERSION"), "\n"));
    assert_eq!(folder.text(&["--version"]), folder.text(&["version"]));
    assert!(folder.text(&["help"]).contains("copyard search <words> [filters]"));
    let search = folder.text(&["help", "search"]);
    assert!(search.contains("--since <time>"));
    assert_eq!(folder.text(&["search", "--help"]), search);
    assert!(folder.text(&["toggle", "--help"]).starts_with("copyard toggle"));
}

#[test]
fn a_reader_that_has_enough_is_fine() {
    let folder = Folder::filled();
    let mut store = folder.store();
    for number in 0..3_000 {
        let text = format!("clip {number} {}", "word ".repeat(80));
        store.ingest(&copyard_core::Capture::text(&text, number), &Default::default()).unwrap();
    }
    let mut child = folder
        .command(&["list", "--limit", "0", "--json"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut first = String::new();
    BufReader::new(child.stdout.take().unwrap()).read_line(&mut first).unwrap();
    let output = child.wait_with_output().unwrap();
    assert_eq!((output.status.code(), output.stderr.as_slice()), (Some(0), &b""[..]));
}

#[test]
fn an_assistant_talks_to_it() {
    let folder = Folder::filled();
    let mut settings = Settings::default();
    settings.assistants.allowed = true;
    settings.assistants.can_save = true;
    settings.save(&folder.path().join("settings.json")).unwrap();

    let mut child = folder
        .command(&["mcp"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    let mut output = BufReader::new(child.stdout.take().unwrap());
    let mut number = 0;
    let mut ask = |method: &str, params: Value| {
        number += 1;
        writeln!(input, "{}", json!({ "jsonrpc": "2.0", "id": number, "method": method, "params": params }))
            .unwrap();
        let mut line = String::new();
        output.read_line(&mut line).unwrap();
        let answer: Value = serde_json::from_str(&line).unwrap();
        assert_eq!(answer["id"], number);
        answer["result"].clone()
    };
    let client = json!({ "name": "test-client", "version": "1" });
    let hello = ask(
        "initialize",
        json!({ "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": client }),
    );
    assert_eq!(hello["protocolVersion"], "2025-06-18");
    assert_eq!(ask("tools/list", json!({}))["tools"].as_array().unwrap().len(), 4);

    let mut call =
        |name: &str, arguments: Value| ask("tools/call", json!({ "name": name, "arguments": arguments }));
    let found = call("search_clips", json!({ "query": "gemi" }));
    assert!(found["content"][0]["text"].as_str().unwrap().contains("yanaştı 🙂"));
    let image = call("read_clip", json!({ "id": 4 }));
    assert_eq!(
        (&image["content"][1]["type"], &image["content"][1]["mimeType"]),
        (&"image".into(), &"image/png".into())
    );
    let saved =
        call("save_clip", json!({ "text": "from the assistant", "folder": "Work notes", "title": "Hello" }));
    assert_eq!(saved["content"][0]["text"], "Saved as clip 5.");
    assert_eq!(call("read_clip", json!({ "id": 2 }))["isError"], true);

    // It ends when the assistant closes its side.
    drop(input);
    let output = child.wait_with_output().unwrap();
    assert_eq!((output.status.code(), output.stderr.as_slice()), (Some(0), &b""[..]));
    let row = folder.store().row(copyard_core::ClipId(5)).unwrap();
    assert_eq!((row.title.as_deref(), row.group.is_some(), row.app.is_some()), (Some("Hello"), true, true));
    let session = &Sessions::new(folder.path()).list()[0];
    assert_eq!(
        (session.assistant.as_str(), session.searches, session.read, session.saved),
        ("test-client", 1, 1, 1)
    );
}

#[test]
fn it_prints_what_connects_an_assistant() {
    let folder = Folder::empty();
    let (code, output, errors) = folder.run(&["mcp", "--setup", "claude-desktop"], b"");
    let servers: Value = serde_json::from_slice(&output).unwrap();
    let server = &servers["mcpServers"]["copyard"];
    assert_eq!((code, &server["args"]), (0, &json!(["mcp"])));
    assert_eq!(server["env"]["COPYARD_DATA_DIR"], folder.path().to_str().unwrap());
    assert!(
        server["command"].as_str().unwrap().contains("copyard") && errors.contains("claude_desktop_config")
    );
}

/// The second program for terminals on Windows answers in the same way.
#[test]
fn the_program_for_terminals_does_the_same() {
    let folder = Folder::filled();
    for arguments in [&["list"][..], &["search", "harbour", "--json"], &["search", "xylophone"], &["serch"]] {
        let output = std::process::Command::new(env!("CARGO_BIN_EXE_copyard-cli"))
            .args(arguments)
            .env("COPYARD_DATA_DIR", folder.path())
            .output()
            .unwrap();
        let (code, expected, errors) = folder.run(arguments, b"");
        assert_eq!((output.status.code(), output.stdout), (Some(code), expected));
        assert_eq!(String::from_utf8(output.stderr).unwrap(), errors);
    }
}
