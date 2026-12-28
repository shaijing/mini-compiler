"let" @keyword
["input" "print"] @function.builtin
(identifier) @variable
(integer) @number
[(line_comment) (block_comment) (unterminated_block_comment)] @comment
["+" "-" "*" "/" "="] @operator
["(" ")"] @punctuation.bracket
";" @punctuation.delimiter
