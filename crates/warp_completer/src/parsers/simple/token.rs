#[derive(Debug, PartialEq, Eq)]
pub enum Token<'a> {
    Literal(&'a str),
    /// Whitespace excluding newline
    Whitespace(&'a str),
    /// | Operator
    Pipe,
    /// || operator
    LogicalOr,
    /// & operator
    Ampersand,
    /// && operator
    LogicalAnd,
    Semicolon,
    Newline,
    Backtick,
    OpenParen,
    CloseParen,
    OpenCurly,
    CloseCurly,
    Dollar,
    SingleQuote,
    DoubleQuote,
    /// \ or `
    EscapeChar(&'a str),
    /// Redirection operator that starts with <, e.g. `<&`
    RedirectInput(&'a str),
    /// Redirection operator that starts with > or &>, e.g. `>&`
    RedirectOutput(&'a str),
}

impl Token<'_> {
    pub fn as_str(&self) -> &str {
        use Token::*;
        match self {
            Literal(value)
            | Whitespace(value)
            | EscapeChar(value)
            | RedirectInput(value)
            | RedirectOutput(value) => value,
            Pipe => "|",
            LogicalOr => "||",
            Ampersand => "&",
            LogicalAnd => "&&",
            Semicolon => ";",
            Newline => "\n",
            Backtick => "`",
            OpenParen => "(",
            CloseParen => ")",
            OpenCurly => "{",
            CloseCurly => "}",
            Dollar => "$",
            SingleQuote => "'",
            DoubleQuote => "\"",
        }
    }
}
