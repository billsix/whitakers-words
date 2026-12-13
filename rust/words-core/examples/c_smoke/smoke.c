/*
 * smoke.c — minimal C program linking the words-core C ABI.
 *
 * Build + run (from this directory, after `cargo build` in the workspace):
 *   ./build.sh
 * or see build.sh for the exact cc invocation.
 *
 * It opens the database from the repo root (passed as argv[1], or auto-searched)
 * and prints the rendered analysis and the JSON for one Latin word, then the
 * English-to-Latin lookup for one English word.
 */
#include <stdio.h>
#include <stdlib.h>

#include "words.h"

int main(int argc, char **argv) {
    const char *datadir = (argc > 1) ? argv[1] : NULL;
    const char *word = (argc > 2) ? argv[2] : "multa";
    const char *english = (argc > 3) ? argv[3] : "grain";

    Db *db = words_db_open(datadir);
    if (db == NULL) {
        fprintf(stderr, "smoke: failed to open database\n");
        return 1;
    }

    char *rendered = words_render(db, word);
    char *json = words_analyze_json(db, word);

    if (rendered == NULL || json == NULL) {
        fprintf(stderr, "smoke: analysis failed\n");
        words_string_free(rendered);
        words_string_free(json);
        words_db_close(db);
        return 1;
    }

    printf("=== rendered (%s) ===\n%s\n", word, rendered);
    printf("=== json ===\n%s\n", json);

    char *latin = words_search_english(db, english);
    if (latin == NULL) {
        fprintf(stderr, "smoke: English lookup failed\n");
        words_string_free(rendered);
        words_string_free(json);
        words_db_close(db);
        return 1;
    }
    printf("=== english (%s) ===\n%s\n", english, latin);

    words_string_free(latin);
    words_string_free(rendered);
    words_string_free(json);
    words_db_close(db);
    return 0;
}
