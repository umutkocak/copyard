//! A folder with invented clips, and the program that reads them.

use std::{
    env, fs,
    io::{Cursor, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio, id},
    sync::atomic::{AtomicU32, Ordering},
};

use copyard_core::{Capture, ClipId, Format, GroupColor, Payload, SourceApp, Store, time};

/// The example key of GitHub's documentation. It is written in two pieces here and in the other tests, so that
/// programs that look for leaked keys do not report it.
pub const TOKEN: &str = concat!("ghp_", "16C7e42F292c6912E7710c838347Ae178B4a");
/// Text with every kind of line break and no line break at the end.
pub const NOTE: &str = "Gemi limana yanaştı 🙂\n\n\tthe harbour is quiet  ";

pub const PAGE: &str = "https://docs.example.org/ports?lang=en";

pub struct Folder(pub PathBuf);

impl Folder {
    pub fn empty() -> Folder {
        static LAST: AtomicU32 = AtomicU32::new(0);
        let number = LAST.fetch_add(1, Ordering::Relaxed);
        let path = env::temp_dir().join(format!("copyard terminal {}-{number}", id()));
        fs::create_dir_all(&path).unwrap();
        Folder(path)
    }

    /// 1 a note, 2 a password, 3 a link with formatting in the folder Work notes, 4 an image. All were
    /// copied on [`PAGE`].
    pub fn filled() -> Folder {
        let folder = Folder::empty();
        let mut store = folder.store();
        let mut picture = Vec::new();
        image::RgbImage::new(40, 30)
            .write_to(&mut Cursor::new(&mut picture), image::ImageFormat::Png)
            .unwrap();
        let link = "https://example.com/harbour";
        let clips = [
            vec![Payload::text(NOTE)],
            vec![Payload::text(TOKEN)],
            vec![Payload::text(link), Payload::new(Format::Html, format!("<a>{link}</a>").into_bytes())],
            vec![Payload::new(Format::Png, picture)],
        ];
        let now = time::now();
        for (number, payloads) in clips.into_iter().enumerate() {
            let source = Some(SourceApp { key: "notes".to_owned(), name: "Notes".to_owned() });
            let at = now - 60_000 + number as i64;
            let source_url = Some(PAGE.to_owned());
            store.ingest(&Capture { payloads, source, source_url, at }, &Default::default()).unwrap();
        }
        // Copyard looked for words in the picture and found none.
        store.set_image_text(ClipId(4), "").unwrap();
        let group = store.add_group("Work notes", GroupColor::Blue, None).unwrap();
        store.set_group(&[ClipId(3)], Some(group)).unwrap();
        folder
    }

    pub fn store(&self) -> Store {
        Store::open(&self.0.join("clips")).unwrap()
    }

    pub fn path(&self) -> &Path {
        &self.0
    }

    pub fn command(&self, arguments: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_copyard"));
        command.args(arguments).env("COPYARD_DATA_DIR", &self.0).env_remove("NO_COLOR");
        command
    }

    /// Exit code, standard output and errors.
    pub fn run(&self, arguments: &[&str], input: &[u8]) -> (i32, Vec<u8>, String) {
        let mut child = self
            .command(arguments)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        // The program may end without reading.
        let _ = child.stdin.take().unwrap().write_all(input);
        let output = child.wait_with_output().unwrap();
        (output.status.code().unwrap(), output.stdout, String::from_utf8(output.stderr).unwrap())
    }

    /// The same for a command that has to work and prints text.
    #[allow(dead_code, reason = "each test has a copy of this file")]
    pub fn text(&self, arguments: &[&str]) -> String {
        let (code, output, errors) = self.run(arguments, b"");
        assert_eq!((code, errors.as_str()), (0, ""), "{arguments:?}");
        String::from_utf8(output).unwrap()
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
