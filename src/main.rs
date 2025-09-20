use std::env;
use std::io;
use std::process;

#[derive(Debug)]
enum CharacterClass {
    Digit,
    Word,
    Char(char),
    PositiveCharGroup(Vec<char>),
    NegativeCharGroup(Vec<char>),
    WithStartOfStringAnchor(char),
    EndOfLine,
    RepeatOneOrMore(Box<CharacterClass>),
}

type Rule = (Option<char>, usize);

struct Rules(Vec<Rule>);

struct NFA {
    rules: Rules,
    current_states: Vec<usize>,
    next_states: Vec<usize>,
}

fn match_pattern(input_line: &str, pattern: &[CharacterClass], line_at_beggining: bool) -> bool {
    let char_class = match pattern.iter().next() {
        Some(char_class) => char_class,
        None => return true,
    };
    let mut chars = Vec::new();
    let mut is_neg_char_group = false;
    let mut repeat_one_or_more = false;
    if line_at_beggining {
        match char_class {
            CharacterClass::WithStartOfStringAnchor(c) => {
                if input_line.starts_with(*c) {
                    let remaining_input = &input_line[1..];
                    let remaining_pattern = &pattern[1..];
                    return match_pattern(remaining_input, remaining_pattern, false);
                }
            }
            _ => (),
        }
    }
    let char_class = match char_class {
        CharacterClass::RepeatOneOrMore(c) => {
            repeat_one_or_more = true;
            &*c
        }
        _ => char_class,
    };
    match char_class {
        CharacterClass::Char(c) => chars.push(*c),
        CharacterClass::Digit => chars.extend(b'0' as char..=b'9' as char),
        CharacterClass::Word => {
            chars.extend(b'a' as char..=b'z' as char);
            chars.extend(b'A' as char..=b'Z' as char);
            chars.extend(b'0' as char..=b'9' as char);
            chars.push(b'_' as char);
        }
        CharacterClass::PositiveCharGroup(g) => chars.extend(g),
        CharacterClass::NegativeCharGroup(g) => {
            chars.extend(g);
            is_neg_char_group = true;
        }
        CharacterClass::WithStartOfStringAnchor(_) => (),
        CharacterClass::EndOfLine => {
            if input_line.len() == 0 {
                return true;
            }
            return false;
        }
        CharacterClass::RepeatOneOrMore(_) => (),
    }

    let matching_chars_indices: Vec<usize> = input_line
        .char_indices()
        .filter(|(_, c)| chars.contains(c) ^ is_neg_char_group)
        .map(|(i, _)| i)
        .collect();

    for matching_char_index in matching_chars_indices {
        let remaining_input = &input_line[matching_char_index + 1..];
        let remaining_pattern = if repeat_one_or_more {
            &pattern
        } else {
            &pattern[1..]
        };
        return match_pattern(remaining_input, remaining_pattern, false);
    }
    if repeat_one_or_more {
        let remaining_pattern = &pattern[1..];
        return match_pattern(input_line, remaining_pattern, false);
    }
    false
}

fn parse_pattern(pattern: &str) -> Vec<CharacterClass> {
    let iter = pattern.chars();
    let chars: Vec<char> = iter.collect();
    let mut classes_vec = Vec::new();
    let mut group = Vec::new();
    let mut prev = '\n';
    let mut in_group = false;
    let mut is_negative_group = false;

    for c in chars {
        if c == '\\' {
            prev = c;
            continue;
        }
        if prev == '\\' {
            match c {
                'd' => {
                    prev = c;
                    classes_vec.push(CharacterClass::Digit);
                    continue;
                }
                'w' => {
                    prev = c;
                    classes_vec.push(CharacterClass::Word);
                    continue;
                }
                '\\' => {
                    prev = c;
                    classes_vec.push(CharacterClass::Char('\\'));
                    continue;
                }
                _ => panic!("Unhandled character class: {}", c),
            }
        }
        if in_group {
            if prev == '[' && c == '^' {
                is_negative_group = true;
                prev = c;
                continue;
            }
            if c == ']' {
                in_group = false;
                let g = if is_negative_group {
                    CharacterClass::NegativeCharGroup(group.clone())
                } else {
                    CharacterClass::PositiveCharGroup(group.clone())
                };
                classes_vec.push(g);
                group.clear();
                prev = c;
                continue;
            }
            group.push(c);
            prev = c;
            continue;
        }
        if c == '[' {
            in_group = true;
            is_negative_group = false;
            prev = c;
            continue;
        }
        if c == '^' {
            prev = c;
            continue;
        }
        if prev == '^' {
            classes_vec.push(CharacterClass::WithStartOfStringAnchor(c));
            prev = c;
            continue;
        }
        if c == '$' {
            classes_vec.push(CharacterClass::EndOfLine);
            continue;
        }
        if c == '+' {
            let cs = classes_vec.pop().unwrap();
            classes_vec.push(CharacterClass::RepeatOneOrMore(Box::new(cs)));
            prev = c;
            continue;
        }
        classes_vec.push(CharacterClass::Char(c));
    }
    classes_vec
}

// Usage: echo <input_text> | your_program.sh -E <pattern>
fn main() {
    if env::args().nth(1).unwrap() != "-E" {
        println!("Expected first argument to be '-E'");
        process::exit(1);
    }

    let pattern = env::args().nth(2).unwrap();
    // let mut input_line = '\n'.to_string();
    let mut input_line = String::new();

    io::stdin().read_line(&mut input_line).unwrap();
    let lines = input_line.lines();

    let pattern = parse_pattern(&pattern);
    for line in lines {
        println!("{:?}", pattern);
        if match_pattern(&line, &pattern, true) {
            process::exit(0)
        } else {
            continue;
        }
    }
    process::exit(1)
}
