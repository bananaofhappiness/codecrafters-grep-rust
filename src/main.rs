use std::env;
use std::io;
use std::process;

enum CharacterClass {
    Digit,
    Word,
    Char(char),
}

fn match_pattern(input_line: &str, pattern: &str) -> bool {
    if pattern.chars().count() < 1 {
        return input_line.contains(pattern);
    }
    if pattern.chars().count() == 1 {
        return input_line.contains(pattern);
    }
    let first_char = get_first_char_class(&pattern);
    let mut chars = Vec::new();
    match first_char {
        CharacterClass::Char(c) => chars.push(c),
        CharacterClass::Digit => chars.extend(b'0' as char..=b'9' as char),
        CharacterClass::Word => {
            chars.extend(b'a' as char..=b'z' as char);
            chars.extend(b'A' as char..=b'Z' as char);
            chars.extend(b'0' as char..=b'9' as char);
            chars.push(b'_' as char);
        }
    }

    let matching_chars_indices: Vec<usize> = input_line
        .char_indices()
        .filter(|(_, c)| chars.contains(c))
        .map(|(i, _)| i)
        .collect();

    if matching_chars_indices.is_empty() {
        return false;
    }

    for matching_char_index in matching_chars_indices {
        let remaining_input = &input_line[matching_char_index + 1..];
        let remaining_pattern = remove_first_char_class(pattern);
        let x = match_pattern(remaining_input, remaining_pattern);
        if x {
            return true;
        }
    }
    false
}

fn get_first_char_class(pattern: &str) -> CharacterClass {
    let mut iter = pattern.chars();
    let first = iter.next().unwrap();
    if first == '\\' {
        let second = iter.next().unwrap();
        match second {
            'd' => return CharacterClass::Digit,
            'w' => return CharacterClass::Word,
            _ => panic!("Unhandled character class: {}", second),
        }
    }
    CharacterClass::Char(first)
}

fn remove_first_char_class(pattern: &str) -> &str {
    let mut iter = pattern.chars();
    let first = iter.next().unwrap();
    if first == '\\' {
        return &pattern[2..];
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
