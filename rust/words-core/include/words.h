/*
 * words.h — C ABI for words-core, a Rust port of the engine of Whitaker's WORDS.
 *
 * This header is hand-maintained to stay dependency-free; it can also be
 * regenerated with cbindgen from rust/words-core/cbindgen.toml:
 *     cbindgen --config cbindgen.toml --crate words-core --output include/words.h
 *
 * Link against the staticlib (libwords_core.a) or the cdylib (libwords_core.so).
 * The staticlib also needs the platform C runtime libs (e.g. -lpthread -ldl -lm
 * on Linux).
 */
#ifndef WORDS_CORE_H
#define WORDS_CORE_H

#ifdef __cplusplus
extern "C" {
#endif

/* Opaque analysis database handle. */
typedef struct Db Db;

/*
 * Open a database from `datadir` (a directory holding INFLECTS.LAT, DICTLINE.GEN,
 * ADDONS.LAT, UNIQUES.LAT). If `datadir` is NULL, the environment variable
 * WHITAKERS_WORDS_DATADIR is used if set; otherwise the current directory and its
 * ancestors are searched for INFLECTS.LAT. Returns NULL on error.
 * Free the result with words_db_close().
 */
Db *words_db_open(const char *datadir);

/* Close a handle from words_db_open(). NULL is ignored. */
void words_db_close(Db *db);

/*
 * Analyze one word, returning a heap-allocated JSON string of the analyses
 * the CLI prints (ordered and trimmed as the Ada does):
 *   {"word":"...","analyses":[
 *      {"stem","ending","pos","features","age","freq",
 *       "dict_kind","mnpc","dictionary_form","meaning"}, ... ]}
 * Returns NULL on error. Free the result with words_string_free().
 */
char *words_analyze_json(const Db *db, const char *word);

/*
 * Analyze one word, returning the plain rendered text (as the CLI prints it).
 * Returns NULL on error. Free the result with words_string_free().
 */
char *words_render(const Db *db, const char *word);

/*
 * Look up an English word (English-to-Latin, the ~E mode), returning the text
 * that mode prints. `query` is a word, optionally followed by a part of speech
 * ("grain", "grain N"). Returns NULL on error. Free the result with
 * words_string_free().
 */
char *words_search_english(const Db *db, const char *query);

/* Free a string returned by words_analyze_json()/words_render()/
 * words_search_english(). NULL is ignored. */
void words_string_free(char *s);

#ifdef __cplusplus
} /* extern "C" */
#endif

#endif /* WORDS_CORE_H */
