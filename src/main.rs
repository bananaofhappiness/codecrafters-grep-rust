use std::env;
use std::io;
use std::process;

fn match_pattern(input_line: &str, pattern: &str) -> bool {
    if pattern.chars().count() < 1 {
        panic!("Unhandled pattern: {}", pattern)
    }
    let mut patterns = vec![];
    if pattern.contains(r"\d") {
        for i in 0..=9 {
            patterns.push(pattern.replace(r"\d", &i.to_string()));
        }
    } else {
        patterns.push(pattern.to_string());
    }
    for pattern in patterns {
        if input_line.contains(&pattern) {
            return true;
        }
    }
    false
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
