use std::{
    error::Error,
    io::{Error as IoError, ErrorKind},
};

enum LikeToken {
    Many,
    One,
    Literal(String),
    Class {
        negated: bool,
        members: Vec<LikeClassMember>,
    },
}

enum LikeClassMember {
    Literal(String),
    Range(String, String),
}

pub(crate) struct ContainsPattern(Vec<LikeToken>);

impl ContainsPattern {
    pub(crate) fn matches(&self, value: &str) -> bool {
        sql_like_matches(value, &self.0)
    }
}

pub(crate) fn decode_sql_text(value: &str) -> Option<String> {
    if value == r"\N" {
        None
    } else if value.starts_with(r"\\") {
        Some(value[1..].to_owned())
    } else {
        Some(value.to_owned())
    }
}

pub(crate) fn encode_sql_text(value: Option<&str>) -> String {
    match value {
        None => r"\N".to_owned(),
        Some(value) if value.starts_with('\\') => format!("\\{value}"),
        Some(value) => value.to_owned(),
    }
}

pub(crate) fn sql_date_parts(value: &str) -> Result<(u16, u8), Box<dyn Error>> {
    crate::contabilidad::fechas::date_parts(value)
}

pub(crate) fn sql_like_contains(value: &str, fragment: &str) -> Result<bool, IoError> {
    Ok(parse_contains_pattern(fragment)?.matches(value))
}

pub(crate) fn parse_contains_pattern(fragment: &str) -> Result<ContainsPattern, IoError> {
    Ok(ContainsPattern(parse_like_pattern(&format!(
        "%{}%",
        fragment.trim()
    ))?))
}

fn parse_like_pattern(pattern: &str) -> Result<Vec<LikeToken>, IoError> {
    let pattern = pattern.chars().collect::<Vec<_>>();
    let mut tokens = Vec::new();
    let mut cursor = 0;
    while cursor < pattern.len() {
        match pattern[cursor] {
            '%' => tokens.push(LikeToken::Many),
            '_' => tokens.push(LikeToken::One),
            '[' => {
                let mut content_start = cursor + 1;
                let negated = pattern.get(content_start) == Some(&'^');
                if negated {
                    content_start += 1;
                }
                let mut characters = Vec::new();
                if pattern.get(content_start) == Some(&']') {
                    characters.push(']');
                    content_start += 1;
                }
                let closing = (content_start..pattern.len())
                    .find(|index| pattern[*index] == ']')
                    .ok_or_else(|| invalid_like_pattern("unterminated bracket expression"))?;
                characters.extend_from_slice(&pattern[content_start..closing]);
                if characters.is_empty() {
                    return Err(invalid_like_pattern("empty bracket expression"));
                }
                let mut members = Vec::new();
                let mut index = 0;
                while index < characters.len() {
                    if index + 2 < characters.len() && characters[index + 1] == '-' {
                        let start = fold_like_character(characters[index]);
                        let end = fold_like_character(characters[index + 2]);
                        if start > end {
                            return Err(invalid_like_pattern("descending character range"));
                        }
                        members.push(LikeClassMember::Range(start, end));
                        index += 3;
                    } else {
                        members.push(LikeClassMember::Literal(fold_like_character(
                            characters[index],
                        )));
                        index += 1;
                    }
                }
                tokens.push(LikeToken::Class { negated, members });
                cursor = closing;
            }
            character => tokens.push(LikeToken::Literal(fold_like_character(character))),
        }
        cursor += 1;
    }
    Ok(tokens)
}

fn invalid_like_pattern(message: &str) -> IoError {
    IoError::new(
        ErrorKind::InvalidInput,
        format!("invalid SQL LIKE pattern: {message}"),
    )
}

fn fold_like_character(character: char) -> String {
    character.to_lowercase().collect()
}

fn sql_like_matches(value: &str, pattern: &[LikeToken]) -> bool {
    let value = value.chars().collect::<Vec<_>>();
    let mut previous = vec![false; value.len() + 1];
    previous[0] = true;
    for token in pattern {
        let mut current = vec![false; value.len() + 1];
        match token {
            LikeToken::Many => {
                current[0] = previous[0];
                for index in 1..=value.len() {
                    current[index] = previous[index] || current[index - 1];
                }
            }
            LikeToken::One => {
                current[1..].copy_from_slice(&previous[..value.len()]);
            }
            LikeToken::Literal(expected) => {
                for index in 1..=value.len() {
                    current[index] =
                        previous[index - 1] && fold_like_character(value[index - 1]) == *expected;
                }
            }
            LikeToken::Class { negated, members } => {
                for index in 1..=value.len() {
                    let actual = fold_like_character(value[index - 1]);
                    let included = members.iter().any(|member| match member {
                        LikeClassMember::Literal(expected) => actual == *expected,
                        LikeClassMember::Range(start, end) => start <= &actual && &actual <= end,
                    });
                    current[index] = previous[index - 1] && (included != *negated);
                }
            }
        }
        previous = current;
    }
    previous[value.len()]
}
