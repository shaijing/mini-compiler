module.exports = grammar({
  name: 'mini',

  word: $ => $.identifier,
  reserved: { global: _ => ['let'] },
  externals: $ => [$.block_comment, $.unclosed_comment],
  extras: $ => [
    $._whitespace,
    $.line_comment,
    $.block_comment,
    $.unterminated_block_comment,
  ],

  rules: {
    source_file: $ => repeat(choice($.let_statement, $.print_statement)),

    let_statement: $ => seq(
      'let', field('name', $.identifier), '=', field('value', $._expression), ';',
    ),

    print_statement: $ => seq('print', '(', field('value', $._expression), ')', ';'),

    _expression: $ => choice(
      $.identifier,
      alias('input', $.identifier),
      $.input_expression,
      $.integer,
      $.negative_integer,
      $.binary_expression,
      $.parenthesized_expression,
    ),

    input_expression: _ => seq('input', '(', ')'),
    parenthesized_expression: $ => seq('(', field('value', $._expression), ')'),
    negative_integer: $ => seq('-', field('value', $.integer)),

    binary_expression: $ => choice(
      ...[['+', 1], ['*', 2], ['/', 2]].map(([operator, precedence]) =>
        prec.left(precedence, seq(
          field('left', $._expression),
          field('operator', operator),
          field('right', $._expression),
        )),
      ),
    ),

    identifier: _ => /(r#)?(\p{Alphabetic}|_[\p{Alphabetic}\p{Number}_])[\p{Alphabetic}\p{Number}_]*/,
    // Keep invalid suffixes in the literal for a single diagnostic during lowering.
    integer: _ => /[0-9][\p{Alphabetic}\p{Number}_]*/,
    // A distinct token lets the external scanner run again after whitespace.
    _whitespace: _ => /\p{White_Space}+/,
    line_comment: _ => token(seq('//', /[^\n]*/)),
    unterminated_block_comment: $ => seq($.unclosed_comment, '*/'),
  },
});
