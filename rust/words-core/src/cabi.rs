//! C ABI for `words-core`: an opaque database handle plus functions to analyze a
//! word to a JSON string or to the plain rendered text. This is the embeddable
//! surface named in the port plan (step 9); the matching header is
//! `rust/words-core/include/words.h` (regenerable with `cbindgen`).
//!
//! # Ownership (C side)
//! - [`words_db_open`] returns a handle freed with [`words_db_close`].
//! - [`words_analyze_json`] and [`words_render`] return heap `char*` strings that
//!   the caller must free with [`words_string_free`]. Do not call `free()`.
//!
//! All functions are null-tolerant and catch panics at the boundary, returning
//! null rather than unwinding into C (which would be undefined behaviour).

use std::ffi::{c_char, CStr, CString};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::PathBuf;
use std::ptr;

use crate::engine::Db;
use crate::format;
use crate::records::{ParseRecord, Quality};
use crate::types::DictionaryKind;

/// Open a database from `datadir` (a directory holding the four data files). If
/// `datadir` is null, the current directory, then its ancestors, are searched for
/// `INFLECTS.LAT`. Returns null on error. Free the result with [`words_db_close`].
///
/// # Safety
/// `datadir`, if non-null, must be a valid NUL-terminated C string.
#[no_mangle]
pub unsafe extern "C" fn words_db_open(datadir: *const c_char) -> *mut Db {
    let result = catch_unwind(AssertUnwindSafe(|| {
        let dir: PathBuf = if datadir.is_null() {
            find_datadir()
        } else {
            match CStr::from_ptr(datadir).to_str() {
                Ok(s) => PathBuf::from(s),
                Err(_) => return ptr::null_mut(),
            }
        };
        match Db::load_from_dir(&dir) {
            Ok(db) => Box::into_raw(Box::new(db)),
            Err(_) => ptr::null_mut(),
        }
    }));
    result.unwrap_or(ptr::null_mut())
}

/// Close a database handle returned by [`words_db_open`]. Null is ignored.
///
/// # Safety
/// `db` must be a pointer from [`words_db_open`] not already closed.
#[no_mangle]
pub unsafe extern "C" fn words_db_close(db: *mut Db) {
    if !db.is_null() {
        drop(Box::from_raw(db));
    }
}

/// Analyze one word, returning a heap JSON string (free with
/// [`words_string_free`]), or null on error. See the module docs for the shape.
///
/// # Safety
/// `db` must be a live handle; `word` a valid NUL-terminated C string.
#[no_mangle]
pub unsafe extern "C" fn words_analyze_json(db: *const Db, word: *const c_char) -> *mut c_char {
    with_word(db, word, analyses_to_json)
}

/// Analyze one word, returning the plain rendered text (as the CLI prints it;
/// free with [`words_string_free`]), or null on error.
///
/// # Safety
/// `db` must be a live handle; `word` a valid NUL-terminated C string.
#[no_mangle]
pub unsafe extern "C" fn words_render(db: *const Db, word: *const c_char) -> *mut c_char {
    with_word(db, word, crate::session::render_word)
}

/// Look up an English word in the English-to-Latin index, returning the text
/// the `~E` mode prints (free with [`words_string_free`]), or null on error.
/// `query` is what a user would type there: a word, optionally followed by a
/// part of speech (`"grain"`, `"grain N"`). The index is built on the first
/// call for a handle.
///
/// # Safety
/// `db` must be a live handle; `query` a valid NUL-terminated C string.
#[no_mangle]
pub unsafe extern "C" fn words_search_english(db: *const Db, query: *const c_char) -> *mut c_char {
    with_word(db, query, crate::session::parse_english_line)
}

/// Free a string returned by [`words_analyze_json`], [`words_render`] or
/// [`words_search_english`]. Null is
/// ignored.
///
/// # Safety
/// `s` must be a pointer this library returned and not already freed.
#[no_mangle]
pub unsafe extern "C" fn words_string_free(s: *mut c_char) {
    if !s.is_null() {
        drop(CString::from_raw(s));
    }
}

/// Shared boilerplate: validate the handle and word, run `f`, and hand back a
/// freshly allocated C string (null on any error or panic).
unsafe fn with_word(
    db: *const Db,
    word: *const c_char,
    f: impl Fn(&Db, &str) -> String,
) -> *mut c_char {
    let result = catch_unwind(AssertUnwindSafe(|| {
        if db.is_null() || word.is_null() {
            return ptr::null_mut();
        }
        let db: &Db = &*db;
        let Ok(w) = CStr::from_ptr(word).to_str() else {
            return ptr::null_mut();
        };
        match CString::new(f(db, w)) {
            Ok(c) => c.into_raw(),
            Err(_) => ptr::null_mut(),
        }
    }));
    result.unwrap_or(ptr::null_mut())
}

/// Locate the data directory by searching upward for `INFLECTS.LAT`.
fn find_datadir() -> PathBuf {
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

/// Append `s` to `out` as a JSON string literal (quotes + escaping).
fn push_json_string(out: &mut String, s: &str) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}

/// Serialize a word's analyses, as the CLI prints them (after the sweep), to JSON:
/// `{"word":"…","analyses":[{"stem","ending","pos","features","age","freq",
/// "dict_kind","mnpc","dictionary_form","meaning"}, …]}`.
fn analyses_to_json(db: &Db, word: &str) -> String {
    let parses: Vec<ParseRecord> = crate::sweep::list_sweep(db, db.analyze(word)).pa;
    let mut out: String = String::new();
    out.push_str("{\"word\":");
    push_json_string(&mut out, word);
    out.push_str(",\"analyses\":[");
    for (i, pr) in parses.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        push_analysis(&mut out, db, pr);
    }
    out.push_str("]}");
    out
}

fn push_analysis(out: &mut String, db: &Db, pr: &ParseRecord) {
    let (dictionary_form, meaning): (String, String) = if pr.dict_kind == DictionaryKind::Addons {
        (
            String::new(),
            db.addons
                .get(pr.mnpc)
                .map(|a| format::clean_meaning(&a.mean))
                .unwrap_or_default(),
        )
    } else {
        match db.entries.get(pr.mnpc) {
            Some(e) => (format::dictionary_form(e), format::clean_meaning(&e.mean)),
            None => (String::new(), String::new()),
        }
    };

    out.push_str("{\"stem\":");
    push_json_string(out, &pr.stem);
    out.push_str(",\"ending\":");
    push_json_string(out, &pr.ir.ending);
    out.push_str(",\"pos\":");
    push_json_string(out, pr.ir.qual.pos().token());
    out.push_str(",\"features\":");
    push_json_string(out, &features_of(&pr.ir.qual));
    out.push_str(",\"age\":");
    push_json_string(out, pr.ir.age.token());
    out.push_str(",\"freq\":");
    push_json_string(out, pr.ir.freq.token());
    out.push_str(",\"dict_kind\":");
    push_json_string(out, pr.dict_kind.token());
    out.push_str(&format!(",\"mnpc\":{}", pr.mnpc));
    out.push_str(",\"dictionary_form\":");
    push_json_string(out, &dictionary_form);
    out.push_str(",\"meaning\":");
    push_json_string(out, &meaning);
    out.push('}');
}

fn features_of(q: &Quality) -> String {
    format::features(q)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn repo_root() -> PathBuf {
        // Runtime resolution (see the test helpers in words-core/tests/) so this
        // passes whether built on the host or run in the container.
        if let Ok(mut dir) = std::env::current_dir() {
            loop {
                if dir.join("INFLECTS.LAT").is_file() {
                    return dir;
                }
                if !dir.pop() {
                    break;
                }
            }
        }
        let mut path: PathBuf = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        path.pop();
        path.pop();
        path
    }

    #[test]
    fn c_abi_round_trip() {
        let dir = CString::new(repo_root().to_str().unwrap()).unwrap();
        let word = CString::new("multa").unwrap();
        unsafe {
            let db = words_db_open(dir.as_ptr());
            assert!(!db.is_null(), "words_db_open returned null");

            let json_ptr = words_analyze_json(db, word.as_ptr());
            assert!(!json_ptr.is_null());
            let json = CStr::from_ptr(json_ptr).to_str().unwrap();
            assert!(json.starts_with("{\"word\":\"multa\""));
            assert!(json.contains("\"dictionary_form\":\"multa, multae  N (1st) F\""));

            let text_ptr = words_render(db, word.as_ptr());
            assert!(!text_ptr.is_null());
            let text = CStr::from_ptr(text_ptr).to_str().unwrap();
            assert!(text.contains("multa, multae  N (1st) F"));

            words_string_free(json_ptr);
            words_string_free(text_ptr);
            words_db_close(db);
        }
    }

    #[test]
    fn c_abi_search_english() {
        let dir = CString::new(repo_root().to_str().unwrap()).unwrap();
        let query = CString::new("grain N").unwrap();
        unsafe {
            let db = words_db_open(dir.as_ptr());
            assert!(!db.is_null(), "words_db_open returned null");
            let text_ptr = words_search_english(db, query.as_ptr());
            assert!(!text_ptr.is_null());
            let text = CStr::from_ptr(text_ptr).to_str().unwrap();
            assert!(
                text.starts_with("\nfrumentum, frumenti  N (2nd) N"),
                "{text}"
            );
            assert!(
                !text.contains("ADJ"),
                "the N filter let an adjective through: {text}"
            );
            words_string_free(text_ptr);
            words_db_close(db);
        }
    }

    #[test]
    fn c_abi_is_null_tolerant() {
        unsafe {
            assert!(words_analyze_json(ptr::null(), ptr::null()).is_null());
            assert!(words_search_english(ptr::null(), ptr::null()).is_null());
            words_string_free(ptr::null_mut());
            words_db_close(ptr::null_mut());
        }
    }
}
