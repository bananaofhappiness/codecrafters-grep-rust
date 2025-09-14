use std::env;
use std::io;
use std::process;

enum CharacterClass {
    Digit,
    Word,
    Char(char),
    PositiveCharGroup(Vec<char>),
    NegativeCharGroup(Vec<char>),
}

fn match_pattern(input_line: &str, pattern: &str) -> bool {
    if pattern.chars().count() < 1 {
        return input_line.contains(pattern);
    }
    if pattern.chars().count() == 1 {
        return input_line.contains(pattern);
    }
    let char_class = get_next_char_class(&pattern);
    let mut chars = Vec::new();
    let mut is_neg_char_group = false;
    match char_class {
        CharacterClass::Char(c) => chars.push(c),
        CharacterClass::Digit => chars.extend(b'0' as char..=b'9' as char),
        CharacterClass::Word => {
            chars.extend(b'a' as char..=b'z' as char);
            chars.extend(b'A' as char..=b'Z' as char);
            chars.extend(b'0' as char..=b'9' as char);
            chars.push(b'_' as char);
        }
        CharacterClass::PositiveCharGroup(cs) => chars.extend(cs),
        CharacterClass::NegativeCharGroup(cs) => {
            chars.extend(cs);
            is_neg_char_group = true;
        }
    }

    let matching_chars_indices: Vec<usize> = input_line
        .char_indices()
        .filter(|(_, c)| chars.contains(c) ^ is_neg_char_group)
        .map(|(i, _)| i)
        .collect();

    if matching_chars_indices.is_empty() {
        return false;
    }

    for matching_char_index in matching_chars_indices {
        let remaining_input = &input_line[matching_char_index + 1..];
        let remaining_pattern = remove_first_char_class(pattern);
        if match_pattern(remaining_input, remaining_pattern) {
            return true;
        }
    }
    false
}

fn get_next_char_class(pattern: &str) -> CharacterClass {
    let mut iter = pattern.chars();
    let first = iter.next().unwrap();
    if first == '\\' {
        let second = iter.next().unwrap();
        match second {
            'd' => return CharacterClass::Digit,
            'w' => return CharacterClass::Word,
            '\\' => return CharacterClass::Char('\\'),
            _ => panic!("Unhandled character class: {}", second),
        }
    }
    if first == '[' {
        let mut chars = Vec::new();
        for c in iter {
            if c == ']' {
                break;
            }
            chars.push(c);
        }
        if !chars.is_empty() && chars[0] == '^' {
            chars.swap_remove(0);
            return CharacterClass::NegativeCharGroup(chars);
        }
        return CharacterClass::PositiveCharGroup(chars);
    }
    CharacterClass::Char(first)
}

fn remove_first_char_class(pattern: &str) -> &str {
    let mut iter = pattern.chars();
    let first = iter.next().unwrap();
    if first == '\\' {
        return &pattern[2..];
    }
    if first == '[' {
        let i = iter.position(|c| c == ']').unwrap();
        return &pattern[i + 2..];
    }
    &pattern[1..]
}

// Usage: echo <input_text> | your_program.sh -E <pattern>
fn main() {
    if env::args().nth(1).unwrap() != "-E" {
        println!("Expected first argument to be '-E'");
        process::exit(1);
    }

    let pattern = env::args().nth(2).unwrap();
    let mut input_line = String::new();

    io::stdin().read_line(&mut input_line).unwrap();

    if match_pattern(&input_line, &pattern) {
        process::exit(0)
    } else {
        process::exit(1)
    }
}
