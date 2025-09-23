use std::env;
use std::io;
use std::process;

#[derive(Debug, Clone)]
enum CharacterClass {
    Digit,
    Word,
    Char(char),
    PositiveCharGroup(Vec<char>),
    NegativeCharGroup(Vec<char>),
    WithStartOfStringAnchor(char),
    WithEndOfLineAnchor(char),
    Repeat(char),
    Optional(char),
    Wildcard,
}

impl CharacterClass {
    fn check_condition(&self, c: &char, is_at_line_boundary: bool) -> bool {
        match self {
            CharacterClass::Char(ch) => c == ch,
            CharacterClass::Digit => matches!(c, '0'..='9'),
            CharacterClass::Word => matches!(c, 'a'..='z' | 'A'..='Z' | '0'..='9' | '_'),
            CharacterClass::PositiveCharGroup(g) => g.contains(&c),
            CharacterClass::NegativeCharGroup(g) => !g.contains(&c),
            CharacterClass::WithStartOfStringAnchor(ch) => ch == c && is_at_line_boundary,
            CharacterClass::WithEndOfLineAnchor(ch) => ch == c && is_at_line_boundary,
            CharacterClass::Repeat(ch) => c == ch,
            CharacterClass::Optional(ch) => c == ch,
            CharacterClass::Wildcard => true,
        }
    }
}

type Rule = Vec<(Option<CharacterClass>, Vec<usize>)>;
type Rules = Vec<Rule>;

struct Nfa {
    rules: Rules,
}

impl Nfa {
    fn new() -> Self {
        Self { rules: Vec::new() }
    }

    fn make_rules(&mut self, pattern: Vec<CharacterClass>) {
        let mut rules = Vec::new();
        for (i, r) in pattern.iter().enumerate() {
            match r {
                CharacterClass::Char(_)
                | CharacterClass::Digit
                | CharacterClass::Word
                | CharacterClass::NegativeCharGroup(_)
                | CharacterClass::PositiveCharGroup(_)
                | CharacterClass::WithEndOfLineAnchor(_)
                | CharacterClass::WithStartOfStringAnchor(_) => {
                    rules.push(vec![(Some(r.clone()), vec![i + 1])]);
                }
                CharacterClass::Repeat(_) => {
                    rules.push(vec![(Some(r.clone()), vec![i]), (None, vec![i + 1])]);
                }
                CharacterClass::Optional(_) => {
                    rules.push(vec![(Some(r.clone()), vec![i]), (None, vec![i + 1])]);
                }
                CharacterClass::Wildcard => {
                    rules.push(vec![(Some(r.clone()), vec![i + 1])]);
                }
            }
        }
        // rules.push(vec![(None, 0)]);
        self.rules = rules;
    }

    fn match_pattern(self, mut input_line: &str) -> bool {
        input_line = input_line.trim();
        let mut current_states = vec![0; 1];
        let len = input_line.len();
        for (i, c) in input_line.chars().enumerate() {
            current_states = match self.epsilon_cloruse(current_states) {
                Some(current_states) => current_states,
                None => return true,
            };
            if current_states.is_empty() {
                current_states = vec![0];
            }
            // println!("-----------\nReading {c}");
            // println!("Current states: {current_states:?}");
            let mut next_states = Vec::new();
            for j in &current_states {
                if j >= &self.rules.len() {
                    return true;
                }
                for r in &self.rules[*j] {
                    let cond = &r.0;
                    let state = &r.1;
                    if let Some(cond) = cond {
                        if cond.check_condition(&c, i == 0 || i == len - 1) {
                            next_states.extend(state);
                        }
                    } else {
                        next_states.extend(state)
                    }
                }
            }
            // println!("Next states: {next_states:?}");
            current_states = next_states;
        }
        current_states.contains(&self.rules.len())
    }

    fn epsilon_cloruse(&self, mut vec: Vec<usize>) -> Option<Vec<usize>> {
        let mut x = Vec::new();
        for s in &vec {
            if *s >= self.rules.len() {
                return None;
            }
            self.rules[*s]
                .iter()
                .for_each(|r: &(Option<CharacterClass>, Vec<usize>)| {
                    let cond = &r.0;
                    let state = &r.1;
                    if cond.is_none() {
                        x.extend(state);
                    }
                });
        }
        vec.append(&mut x);
        vec.sort_unstable();
        vec.dedup();
        Some(vec)
    }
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
            classes_vec.pop();
            classes_vec.push(CharacterClass::WithEndOfLineAnchor(prev));
            prev = c;
            continue;
        }
        if c == '+' {
            classes_vec.push(CharacterClass::Repeat(prev));
            prev = c;
            continue;
        }
        if c == '*' {
            classes_vec.pop();
            classes_vec.push(CharacterClass::Repeat(prev));
            prev = c;
            continue;
        }
        if c == '?' {
            classes_vec.pop();
            classes_vec.push(CharacterClass::Optional(prev));
            prev = c;
            continue;
        }
        if c == '.' {
            classes_vec.push(CharacterClass::Wildcard);
            prev = c;
            continue;
        }
        classes_vec.push(CharacterClass::Char(c));
        prev = c;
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

    let pattern = parse_pattern(&pattern);
    let mut nfa = Nfa::new();
    nfa.make_rules(pattern);
    // println!("{:?}", nfa.rules);
    if nfa.match_pattern(&input_line) {
        process::exit(0)
    }
    process::exit(1)
}
