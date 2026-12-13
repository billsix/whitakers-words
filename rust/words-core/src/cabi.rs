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
use std::panic::{self, AssertUnwindSafe};
use std::path::PathBuf;
use std::ptr;

use crate::data::addons::AddonEntry;
use crate::engine::{self, Db};
use crate::format;
use crate::records::{DictionaryEntry, ParseRecord};
use crate::types::DictionaryKind;

/// Open a database from `datadir` (a directory holding the four data files). If
/// `datadir` is null, [`engine::find_datadir`] chooses it: `WHITAKERS_WORDS_DATADIR`, else
/// the current directory or its nearest ancestor holding `INFLECTS.LAT`. Returns
/// null on error. Free the result with [`words_db_close`].
///
/// # Safety
/// `datadir`, if non-null, must be a valid NUL-terminated C string.
#[no_mangle]
pub unsafe extern "C" fn words_db_open(datadir: *const c_char) -> *mut Db {
    panic::catch_unwind(AssertUnwindSafe(|| {
        let dir: PathBuf = if datadir.is_null() {
            engine::find_datadir()
        } else {
            // SAFETY: the caller guarantees a non-null `datadir` is a valid
            // NUL-terminated string that outlives this call.
            match unsafe { CStr::from_ptr(datadir) }.to_str() {
                Ok(s) => PathBuf::from(s),
                Err(_) => return ptr::null_mut(),
            }
        };
        match Db::load_from_dir(&dir) {
            Ok(db) => Box::into_raw(Box::new(db)),
            Err(_) => ptr::null_mut(),
        }
    }))
    .unwrap_or(ptr::null_mut())
}

/// Close a database handle returned by [`words_db_open`]. Null is ignored.
///
/// # Safety
/// `db` must be a pointer from [`words_db_open`] not already closed.
#[no_mangle]
pub unsafe extern "C" fn words_db_close(db: *mut Db) {
    if !db.is_null() {
        // SAFETY: the caller guarantees `db` came from `words_db_open`
        // (`Box::into_raw`) and is closed only once.
        drop(unsafe { Box::from_raw(db) });
    }
}

/// Analyze one word, returning a heap JSON string (free with
/// [`words_string_free`]), or null on error. See the module docs for the shape.
///
/// # Safety
/// `db` must be a live handle; `word` a valid NUL-terminated C string.
#[no_mangle]
pub unsafe extern "C" fn words_analyze_json(db: *const Db, word: *const c_char) -> *mut c_char {
    // SAFETY: this function's contract is `with_word`'s.
    unsafe { with_word(db, word, analyses_to_json) }
}

/// Analyze one word, returning the plain rendered text (as the CLI prints it;
/// free with [`words_string_free`]), or null on error.
///
/// # Safety
/// `db` must be a live handle; `word` a valid NUL-terminated C string.
#[no_mangle]
pub unsafe extern "C" fn words_render(db: *const Db, word: *const c_char) -> *mut c_char {
    // SAFETY: this function's contract is `with_word`'s.
    unsafe { with_word(db, word, crate::session::render_word) }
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
    // SAFETY: this function's contract is `with_word`'s.
    unsafe { with_word(db, query, crate::session::parse_english_line) }
}

/// Free a string returned by [`words_analyze_json`], [`words_render`] or
/// [`words_search_english`]. Null is ignored.
///
/// # Safety
/// `s` must be a pointer this library returned and not already freed.
#[no_mangle]
pub unsafe extern "C" fn words_string_free(s: *mut c_char) {
    if !s.is_null() {
        // SAFETY: the caller guarantees `s` came from `CString::into_raw` in
        // this library and is freed only once.
        drop(unsafe { CString::from_raw(s) });
    }
}

/// Validate the handle and word, run `f`, and hand back a freshly allocated C
/// string (null on any error or panic).
///
/// # Safety
/// `db`, if non-null, must point to a live `Db`; `word`, if non-null, must be
/// a valid NUL-terminated C string.
unsafe fn with_word(
    db: *const Db,
    word: *const c_char,
    f: impl Fn(&Db, &str) -> String,
) -> *mut c_char {
    panic::catch_unwind(AssertUnwindSafe(|| {
        if db.is_null() || word.is_null() {
            return ptr::null_mut();
        }
        // SAFETY: both pointers are non-null, and the caller guarantees what
        // they point to is valid for the duration of this call.
        let (db, word): (&Db, &CStr) = unsafe { (&*db, CStr::from_ptr(word)) };
        let Ok(w) = word.to_str() else {
            return ptr::null_mut();
        };
        CString::new(f(db, w)).map_or(ptr::null_mut(), CString::into_raw)
    }))
    .unwrap_or(ptr::null_mut())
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
    /// One analysis as a JSON object.
    fn push_analysis(out: &mut String, db: &Db, pr: &ParseRecord) {
        let (dictionary_form, meaning): (String, String) = if pr.dict_kind == DictionaryKind::Addons
        {
            (
                String::new(),
                db.addons
                    .get(pr.mnpc)
                    .map(|a: &AddonEntry| format::clean_meaning(&a.mean))
                    .unwrap_or_default(),
            )
        } else {
            db.entries
                .get(pr.mnpc)
                .map_or((String::new(), String::new()), |e: &DictionaryEntry| {
                    (format::dictionary_form(e), format::clean_meaning(&e.mean))
                })
        };

        out.push_str("{\"stem\":");
        push_json_string(out, &pr.stem);
        out.push_str(",\"ending\":");
        push_json_string(out, &pr.ir.ending);
        out.push_str(",\"pos\":");
        push_json_string(out, pr.ir.qual.pos().token());
        out.push_str(",\"features\":");
        push_json_string(out, &format::features(&pr.ir.qual));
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

    let mut out: String = String::new();
    out.push_str("{\"word\":");
    push_json_string(&mut out, word);
    out.push_str(",\"analyses\":[");
    for (i, pr) in crate::sweep::list_sweep(db, db.analyze(word))
        .pa
        .iter()
        .enumerate()
    {
        if i > 0 {
            out.push(',');
        }
        push_analysis(&mut out, db, pr);
    }
    out.push_str("]}");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The repository root, as a C string.
    fn datadir() -> CString {
        CString::new(engine::find_datadir().to_str().expect("a UTF-8 data path"))
            .expect("no NUL in path")
    }

    #[test]
    fn c_abi_round_trip() {
        let dir: CString = datadir();
        let word: CString = CString::new("multa").expect("no NUL");
        // SAFETY: the pointers come from live `CString`s and from this
        // library, and each returned pointer is freed once.
        unsafe {
            let db: *mut Db = words_db_open(dir.as_ptr());
            assert!(!db.is_null(), "words_db_open returned null");

            let json_ptr: *mut c_char = words_analyze_json(db, word.as_ptr());
            assert!(!json_ptr.is_null());
            let json: &str = CStr::from_ptr(json_ptr).to_str().expect("UTF-8 JSON");
            assert!(json.starts_with("{\"word\":\"multa\""));
            assert!(json.contains("\"dictionary_form\":\"multa, multae  N (1st) F\""));

            let text_ptr: *mut c_char = words_render(db, word.as_ptr());
            assert!(!text_ptr.is_null());
            let text: &str = CStr::from_ptr(text_ptr).to_str().expect("UTF-8 text");
            assert!(text.contains("multa, multae  N (1st) F"));

            words_string_free(json_ptr);
            words_string_free(text_ptr);
            words_db_close(db);
        }
    }

    #[test]
    fn c_abi_search_english() {
        let dir: CString = datadir();
        let query: CString = CString::new("grain N").expect("no NUL");
        // SAFETY: as in `c_abi_round_trip`.
        unsafe {
            let db: *mut Db = words_db_open(dir.as_ptr());
            assert!(!db.is_null(), "words_db_open returned null");
            let text_ptr: *mut c_char = words_search_english(db, query.as_ptr());
            assert!(!text_ptr.is_null());
            let text: &str = CStr::from_ptr(text_ptr).to_str().expect("UTF-8 text");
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
        // SAFETY: every function is documented to accept null.
        unsafe {
            assert!(words_analyze_json(ptr::null(), ptr::null()).is_null());
            assert!(words_search_english(ptr::null(), ptr::null()).is_null());
            words_string_free(ptr::null_mut());
            words_db_close(ptr::null_mut());
        }
    }
}
