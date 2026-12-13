//! Thin text CLI driver over `words-core`, reproducing the Ada `words` program.
//!
//! With arguments, it analyses them as one line of Latin and prints only the
//! analyses (the Ada command-line mode). Without, it runs the interactive
//! program on stdin: the banner, a `=>` prompt per line, `~E`/`~L` to switch
//! between Latin-to-English and English-to-Latin, and two blank lines to exit
//! (see `words_core::session`). Its transcript matches the Ada `bin/words`, so
//! the `test/` fixture harness can compare the two.
//!
//! The data directory is `words_core::engine::find_datadir`: `WHITAKERS_WORDS_DATADIR`,
//! else the current directory or its nearest ancestor holding `INFLECTS.LAT`.

use std::io::{self, BufRead, Write};
use std::path::PathBuf;
use std::process::ExitCode;

use words_core::engine::{self, Db};
use words_core::session::{self, Session};

fn main() -> ExitCode {
    /// Run the program on `out`: one line of analyses for `args` if there are any,
    /// else the interactive session on stdin.
    fn run(db: &Db, args: &[String], out: &mut impl Write) -> io::Result<()> {
        if !args.is_empty() {
            return out.write_all(session::parse_latin_line(db, &args.join(" ")).as_bytes());
        }
        let mut session: Session<'_> = Session::new(db);
        out.write_all(session.start().as_bytes())?;
        out.flush()?;
        for line in io::stdin().lock().lines() {
            let Ok(line) = line else {
                break;
            };
            out.write_all(session.feed_line(&line).as_bytes())?;
            out.flush()?;
            if session.is_finished() {
                return Ok(());
            }
        }
        out.write_all(session.finish().as_bytes())
    }

    let datadir: PathBuf = engine::find_datadir();
    let db: Db = match Db::load_from_dir(&datadir) {
        Ok(db) => db,
        Err(e) => {
            eprintln!("words: cannot load data from {}: {e}", datadir.display());
            return ExitCode::FAILURE;
        }
    };
    match run(
        &db,
        &std::env::args().skip(1).collect::<Vec<String>>(),
        &mut io::stdout().lock(),
    ) {
        Ok(()) => ExitCode::SUCCESS,
        // The reader went away (`words ... | head`): stop quietly, as a filter does.
        Err(e) if e.kind() == io::ErrorKind::BrokenPipe => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("words: cannot write output: {e}");
            ExitCode::FAILURE
        }
    }
}
