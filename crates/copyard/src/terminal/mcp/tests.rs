use std::{
    env, fs,
    path::Path,
    process,
    sync::atomic::{AtomicU32, Ordering},
};

use copyard_core::{Capture, ClipId, GroupColor, SourceApp, Store};

use super::*;

const TOKEN: &str = concat!("ghp_", "16C7e42F292c6912E7710c838347Ae178B4a");
const PAGE: &str = "https://en.wikipedia.org/wiki/Harbor";

/// A folder with settings and three clips: a text, a password and one from a page, in the folder Work.
struct Folder(PathBuf);

impl Folder {
    fn new(change: impl FnOnce(&mut Settings)) -> Folder {
        static LAST: AtomicU32 = AtomicU32::new(0);
        let number = LAST.fetch_add(1, Ordering::Relaxed);
        let folder = Folder(env::temp_dir().join(format!("copyard-mcp-{}-{number}", process::id())));
        let mut store = Store::open(&folder.0.join("clips")).unwrap();
        for (text, page) in
            [("The harbour is quiet", None), (TOKEN, Some(PAGE)), ("Plan for the harbour", Some(PAGE))]
        {
            let source_url = page.map(str::to_owned);
            let capture = Capture { source_url, ..Capture::text(text, time::now()) };
            store.ingest(&capture, &Default::default()).unwrap();
        }
        let work = store.add_group("Work", GroupColor::Blue, None).unwrap();
        store.set_group(&[ClipId(3)], Some(work)).unwrap();
        folder.set(|settings| {
            settings.assistants.allowed = true;
            change(settings);
        });
        folder
    }

    fn set(&self, change: impl FnOnce(&mut Settings)) {
        let path = self.path().join("settings.json");
        let mut settings = Settings::peek(&path).unwrap();
        change(&mut settings);
        settings.save(&path).unwrap();
    }

    fn path(&self) -> &Path {
        &self.0
    }

    fn server(&self) -> Server {
        Server::new(self.0.clone())
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn ask(server: &mut Server, method: &str, params: Value) -> Value {
    let message = json!({ "jsonrpc": "2.0", "id": 7, "method": method, "params": params });
    let answer = server.answer(message.to_string().as_bytes()).unwrap();
    assert_eq!((&answer["jsonrpc"], &answer["id"]), (&"2.0".into(), &7.into()));
    answer
}

fn hello(server: &mut Server, version: &str) -> Value {
    let client = json!({ "name": "claude-code", "title": "Claude Code", "version": "3" });
    let params = json!({ "protocolVersion": version, "capabilities": {}, "clientInfo": client });
    ask(server, "initialize", params)["result"].clone()
}

/// The first text of an answer, and whether it is an error.
fn call(server: &mut Server, tool: &str, arguments: Value) -> (String, bool) {
    let answer = ask(server, "tools/call", json!({ "name": tool, "arguments": arguments }));
    let result = &answer["result"];
    (result["content"][0]["text"].as_str().unwrap().to_owned(), result["isError"] == true)
}

#[test]
fn old_versions_are_agreed_on() {
    let folder = Folder::new(|_| {});
    let mut server = folder.server();
    for (asked, answered) in [
        ("2025-11-25", "2025-11-25"),
        ("2024-11-05", "2024-11-05"),
        ("2026-07-28", "2025-11-25"),
        ("2099-01-01", "2025-11-25"),
    ] {
        let result = hello(&mut server, asked);
        assert_eq!(result["protocolVersion"], answered);
        assert_eq!(result["serverInfo"]["name"], "copyard");
        assert!(result["capabilities"]["tools"].is_object() && result.get("resultType").is_none());
    }
    assert_eq!(server.answer(br#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#), None);
    assert_eq!(ask(&mut server, "ping", Value::Null)["result"], json!({}));
    let tools = &ask(&mut server, "tools/list", json!({}))["result"]["tools"];
    let names: Vec<_> = tools.as_array().unwrap().iter().map(|tool| tool["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["search_clips", "read_clip", "list_folders", "save_clip"]);
    for tool in tools.as_array().unwrap() {
        assert_eq!(tool["inputSchema"]["type"], "object");
        assert!(tools::Tool::named(tool["name"].as_str().unwrap()).is_some());
    }
}

#[test]
fn the_newest_version_needs_no_handshake() {
    let folder = Folder::new(|_| {});
    let mut server = folder.server();
    let meta = |version: &str| {
        json!({
            META_VERSION: version,
            META_CLIENT: { "name": "Codex", "version": "1" },
            META_CAPABILITIES: {},
        })
    };
    let found = ask(&mut server, "server/discover", json!({ "_meta": meta(MODERN) }));
    let result = &found["result"];
    assert_eq!(
        (&result["resultType"], &result["supportedVersions"][0]),
        (&"complete".into(), &MODERN.into())
    );
    assert_eq!(result["_meta"][META_SERVER]["name"], "copyard");
    assert!(result["ttlMs"].is_number() && result["cacheScope"].is_string());

    let params = json!({ "name": "search_clips", "arguments": {}, "_meta": meta(MODERN) });
    let result = &ask(&mut server, "tools/call", params)["result"];
    assert_eq!((&result["resultType"], &result["isError"]), (&"complete".into(), &false.into()));
    assert_eq!(Sessions::new(folder.path()).list()[0].assistant, "Codex");

    let error = &ask(&mut server, "tools/list", json!({ "_meta": meta("1900-01-01") }))["error"];
    assert_eq!(
        (&error["code"], &error["data"]["requested"]),
        (&UNSUPPORTED_VERSION.into(), &"1900-01-01".into())
    );
    let error = &ask(&mut server, "tools/list", json!({ "_meta": { META_VERSION: MODERN } }))["error"];
    assert_eq!(error["code"], INVALID_PARAMS);
    assert_eq!(ask(&mut server, "server/discover", json!({}))["error"]["code"], INVALID_PARAMS);
    let ping = ask(&mut server, "ping", json!({ "_meta": meta(MODERN) }));
    assert_eq!(ping["error"]["code"], METHOD_NOT_FOUND);
}

#[test]
fn broken_messages_get_an_error() {
    let folder = Folder::new(|_| {});
    let mut server = folder.server();
    let mut code = |line: &str| server.answer(line.as_bytes()).map(|answer| answer["error"]["code"].clone());
    assert_eq!(code("{\"jsonrpc\": "), Some(PARSE_ERROR.into()));
    assert_eq!(code("\u{0}\u{1}"), Some(PARSE_ERROR.into()));
    for line in
        ["7", "{}", "[]", "{\"id\":1}", r#"{"id":null,"method":"ping"}"#, r#"{"id":[1],"method":"ping"}"#]
    {
        assert_eq!(code(line), Some(INVALID_REQUEST.into()), "{line}");
    }
    assert_eq!(code(r#"{"id":1,"method":"resources/list"}"#), Some(METHOD_NOT_FOUND.into()));
    assert_eq!(code(r#"{"id":1,"method":"tools/call","params":{"name":"rm"}}"#), Some(INVALID_PARAMS.into()));
    assert_eq!(code(r#"{"id":1,"method":"tools/call","params":7}"#), Some(INVALID_PARAMS.into()));
    for silent in ["", " \r\n", r#"{"id":1,"result":{}}"#, r#"{"method":"unknown"}"#] {
        assert_eq!(code(silent), None, "{silent}");
    }
    let batch = r#"[{"id":1,"method":"ping"},{"method":"x"},{"id":"b","method":"ping"}]"#;
    assert_eq!(server.answer(batch.as_bytes()).unwrap().as_array().unwrap().len(), 2);
}

#[test]
fn a_line_that_is_too_long_does_not_end_the_conversation() {
    let folder = Folder::new(|_| {});
    let long = "x".repeat(MAX_LINE as usize + 10);
    let input = format!("{long}\n{{\"id\":1,\"method\":\"ping\"}}\n{{\"id\":2,\"method\":\"ping\"}}");
    let mut output = Vec::new();
    folder.server().serve(input.as_bytes(), &mut output).unwrap();
    let output = String::from_utf8(output).unwrap();
    let answers: Vec<Value> = output.lines().map(|line| serde_json::from_str(line).unwrap()).collect();
    assert_eq!(answers[0]["error"]["code"], INVALID_REQUEST);
    assert_eq!((&answers[1]["id"], &answers[2]["id"], answers.len()), (&1.into(), &2.into(), 3));
}

#[test]
fn nothing_is_shared_until_it_is_allowed() {
    let folder = Folder::new(|settings| settings.assistants.allowed = false);
    let mut server = folder.server();
    hello(&mut server, "2025-11-25");
    for tool in ["search_clips", "read_clip", "list_folders", "save_clip"] {
        let (text, is_error) = call(&mut server, tool, json!({ "id": 1, "text": "a" }));
        assert!(is_error && text.contains("settings under Assistants"), "{text}");
    }
    let session = &Sessions::new(folder.path()).list()[0];
    assert_eq!((session.assistant.as_str(), session.refused, session.searches), ("Claude Code", 4, 0));

    // A change of the settings counts at once, also one to a broken file.
    folder.set(|settings| settings.assistants.allowed = true);
    assert!(!call(&mut server, "search_clips", json!({})).1);
    let (text, is_error) = call(&mut server, "save_clip", json!({ "text": "a" }));
    assert!(is_error && text.contains("does not let assistants add"), "{text}");
    fs::write(folder.path().join("settings.json"), "{").unwrap();
    assert!(call(&mut server, "search_clips", json!({})).1);
}

#[test]
fn clips_are_found_and_read() {
    let folder = Folder::new(|_| {});
    let mut server = folder.server();
    hello(&mut server, "2025-11-25");
    let (text, _) = call(&mut server, "search_clips", json!({ "query": "harbour" }));
    assert!(text.starts_with("2 clips") && text.contains("\"id\":1") && text.contains("\"folder\":\"Work\""));
    let (text, _) = call(&mut server, "search_clips", json!({ "folder": "work", "limit": "5" }));
    assert!(text.starts_with("1 clip,") && text.contains("Plan for the harbour"), "{text}");
    let (text, _) = call(&mut server, "search_clips", json!({ "limit": 1 }));
    assert!(text.contains("skip 1") && text.contains("\"id\":3"), "{text}");
    let (text, _) = call(&mut server, "search_clips", json!({ "query": "wikipedia" }));
    assert!(text.starts_with("1 clip,") && text.contains(r#""site":"en.wikipedia.org""#), "{text}");
    for wrong in [json!({ "folder": "Nope" }), json!({ "since": "later" }), json!({ "limit": "many" })] {
        assert!(call(&mut server, "search_clips", wrong).1);
    }
    let (text, _) = call(&mut server, "read_clip", json!({ "id": 1 }));
    let mark = text.split("with ").nth(1).unwrap().split(' ').next().unwrap();
    assert!(text.contains(&format!("begin {mark} ---\nThe harbour is quiet\n--- clip end {mark}")), "{text}");
    assert!(!text.contains("page"), "{text}");
    let (text, _) = call(&mut server, "read_clip", json!({ "id": 3 }));
    assert!(text.contains(&format!(" ---\n{PAGE}\n--- page end ")), "{text}");
    let (text, _) = call(&mut server, "list_folders", json!({}));
    assert!(text.contains(r#""name":"Work""#) && text.contains(r#""clips":1"#), "{text}");

    let session = &Sessions::new(folder.path()).list()[0];
    assert_eq!((session.searches, session.shown, session.read), (4, 5, 2));
    assert_eq!(session.clips, [ClipId(1), ClipId(3)]);
}

#[test]
fn a_password_is_never_mentioned() {
    let folder = Folder::new(|_| {});
    let mut server = folder.server();
    let hidden = call(&mut server, "read_clip", json!({ "id": 2 }));
    let missing = call(&mut server, "read_clip", json!({ "id": 99 }));
    assert_eq!(hidden.0.replace("clip 2", "clip 99"), missing.0);
    for query in ["", "ghp", "password", TOKEN] {
        let (text, _) = call(&mut server, "search_clips", json!({ "query": query }));
        assert!(!text.contains("ghp_") && !text.contains("\"id\":2"), "{text}");
    }
    assert_eq!(Sessions::new(folder.path()).list()[0].read, 0);

    // Not even by a number or by the name of its app.
    let mut store = Store::open(&folder.path().join("clips")).unwrap();
    let work = store.groups().unwrap()[0].id;
    store.set_group(&[ClipId(2)], Some(work)).unwrap();
    let (text, _) = call(&mut server, "list_folders", json!({}));
    assert!(text.contains(r#""clips":1"#), "{text}");
    let source = Some(SourceApp { key: "vault".to_owned(), name: "Vault".to_owned() });
    let secret = Capture { source, ..Capture::text(&TOKEN.replace('7', "8"), time::now()) };
    store.ingest(&secret, &Default::default()).unwrap();
    let hidden = call(&mut server, "search_clips", json!({ "app": "Vault" }));
    assert_eq!(hidden, call(&mut server, "search_clips", json!({ "app": "Never" })));
}

#[test]
fn long_texts_come_in_parts() {
    let folder = Folder::new(|_| {});
    let long: String = (0..9_000).map(|number| format!("{number:04} ")).collect();
    let mut store = Store::open(&folder.path().join("clips")).unwrap();
    store.ingest(&Capture::text(&long, time::now()), &Default::default()).unwrap();
    let mut server = folder.server();
    let mut whole = String::new();
    for part in 1..=3 {
        let (text, is_error) = call(&mut server, "read_clip", json!({ "id": 4, "part": part }));
        assert!(!is_error && text.contains(&format!("Part {part} of 3")));
        let content = text.split_once(" ---\n").unwrap().1;
        whole += content.rsplit_once("\n--- ").unwrap().0;
    }
    assert!(whole == long);
    assert!(call(&mut server, "read_clip", json!({ "id": 4, "part": 4 })).1);
}
