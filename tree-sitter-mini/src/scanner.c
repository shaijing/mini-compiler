#include "tree_sitter/parser.h"

enum TokenType { BLOCK_COMMENT, UNCLOSED_COMMENT };

// Comments are scanned as a whole, so there is no state between tokens.
void *tree_sitter_mini_external_scanner_create(void) { return NULL; }
void tree_sitter_mini_external_scanner_destroy(void *payload) { (void)payload; }
unsigned tree_sitter_mini_external_scanner_serialize(void *payload, char *buffer) {
    (void)payload;
    (void)buffer;
    return 0;
}
void tree_sitter_mini_external_scanner_deserialize(void *payload, const char *buffer,
                                                  unsigned length) {
    (void)payload;
    (void)buffer;
    (void)length;
}

bool tree_sitter_mini_external_scanner_scan(void *payload, TSLexer *lexer,
                                           const bool *valid_symbols) {
    (void)payload;
    if (!valid_symbols[BLOCK_COMMENT] || lexer->lookahead != '/') return false;
    lexer->advance(lexer, false);
    if (lexer->lookahead != '*') return false;
    lexer->advance(lexer, false);
    unsigned depth = 1;
    while (depth) {
        if (lexer->eof(lexer)) {
            lexer->result_symbol = UNCLOSED_COMMENT;
            return valid_symbols[UNCLOSED_COMMENT];
        }
        int32_t c = lexer->lookahead;
        lexer->advance(lexer, false);
        if (c == '/' && lexer->lookahead == '*') {
            lexer->advance(lexer, false);
            ++depth;
        } else if (c == '*' && lexer->lookahead == '/') {
            lexer->advance(lexer, false);
            --depth;
        }
    }
    lexer->result_symbol = BLOCK_COMMENT;
    return true;
}
