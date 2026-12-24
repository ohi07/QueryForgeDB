use super::Error;
use std::ops::Range;

#[derive(Debug, PartialEq)]
pub struct Token<'a> {
    pub text: &'a str,
    pub span: Range<usize>,
}

/// Preserve source spelling and half-open byte spans.
pub fn tokenize(input: &str) -> Result<Vec<Token<'_>>, Error> {
    let mut tokens = Vec::new();
    let mut chars = input.char_indices().peekable();
    while let Some((start, ch)) = chars.next() {
        let error = |message| Error {
            offset: start,
            message,
        };
        match ch {
            c if c.is_whitespace() => continue,
            'a'..='z' | 'A'..='Z' | '_' => {
                while chars.next_if(|(_, c)| word(*c)).is_some() {}
            }
            '0'..='9' => {
                while chars.next_if(|(_, c)| c.is_ascii_digit()).is_some() {}
                if chars.peek().is_some_and(|(_, c)| word(*c)) {
                    return Err(error("invalid integer"));
                }
            }
            '\'' => loop {
                match chars.next() {
                    None => return Err(error("unterminated string")),
                    Some((_, '\'')) => {
                        if chars.next_if(|(_, c)| *c == '\'').is_none() {
                            break;
                        }
                    }
                    _ => {}
                }
            },
            '<' | '>' | '!' => {
                let suffix = chars.next_if(|(_, c)| *c == '=' || (ch == '<' && *c == '>'));
                if ch == '!' && suffix.is_none() {
                    return Err(error("expected !="));
                }
            }
            '(' | ')' | ',' | ';' | '=' | '*' | '+' | '-' | '/' => {}
            _ => return Err(error("invalid character")),
        }
        let end = chars.peek().map_or(input.len(), |&(i, _)| i);
        tokens.push(Token {
            text: &input[start..end],
            span: start..end,
        });
    }
    Ok(tokens)
}

fn word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}
