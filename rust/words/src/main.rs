//! Thin text CLI driver over `words-core`, reproducing the Ada `words` program.
//!
//! With arguments, it analyses them as one line of Latin and prints only the
//! analyses (the Ada command-line mode). Without, it runs the interactive
//! program on stdin: the banner, a `=>` prompt per line, `~E`/`~L` to switch
//! between Latin-to-English and English-to-Latin, and two blank lines to exit
//! (see `words_core::session`). Its transcript matches the Ada `bin/words`, so
//! the `test/` fixture harness can compare the two.
//!
//! The data directory is taken from `WHITAKERS_WORDS_DATADIR`, else the current
//! directory, else the first ancestor that contains `INFLECTS.LAT`.

use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};

use words_core::engine::Db;
use words_core::session::{parse_latin_line, Session};

fn find_datadir() -> PathBuf {
    if let Ok(dir) = std::env::var("WHITAKERS_WORDS_DATADIR") {
        return PathBuf::from(dir);
    }
    let mut dir: PathBuf = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    loop {
        if dir.join("INFLECTS.LAT").is_file() {
            return dir;
        }
        if !dir.pop() {
            return PathBuf::from(".");
        }
    }
}

fn main() {
    let datadir: PathBuf = find_datadir();
    let db: Db = match Db::load_from_dir(Path::new(&datadir)) {
        Ok(db) => db,
        Err(e) => {
            eprintln!("words: cannot load data from {}: {e}", datadir.display());
            std::process::exit(1);
        }
    };

    let stdout: io::Stdout = io::stdout();
    let mut out: io::StdoutLock = stdout.lock();
    let args: Vec<String> = std::env::args().skip(1).collect();
    if !args.is_empty() {
        let _ = out.write_all(parse_latin_line(&db, &args.join(" ")).as_bytes());
        return;
    }

    let mut session: Session = Session::new(&db);
    let _ = out.write_all(session.start().as_bytes());
    let _ = out.flush();
    for line in io::stdin().lock().lines() {
        let Ok(line) = line else {
            break;
        };
        let _ = out.write_all(session.feed_line(&line).as_bytes());
        let _ = out.flush();
        if session.is_finished() {
            return;
        }
    }
    let _ = out.write_all(session.finish().as_bytes());
}
