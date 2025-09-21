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
    EndOfLine,
    Repeat(char),
}

impl CharacterClass {
    fn check_condition(&self, c: &char, is_at_line_boundary: bool) -> bool {
        match self {
            CharacterClass::Char(ch) => c == ch,
            CharacterClass::Digit => matches!(c, '0'..='9'),
            CharacterClass::Word => matches!(c, 'a'..='z' | 'A'..='Z' | '0'..='9'),
            CharacterClass::PositiveCharGroup(g) => g.contains(&c),
            CharacterClass::NegativeCharGroup(g) => !g.contains(&c),
            CharacterClass::WithStartOfStringAnchor(ch) => ch == c && is_at_line_boundary,
            CharacterClass::EndOfLine => is_at_line_boundary,
            CharacterClass::Repeat(ch) => c == ch,
        }
    }
}

type Rule = Vec<(Option<CharacterClass>, usize)>;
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
                | CharacterClass::EndOfLine
                | CharacterClass::WithStartOfStringAnchor(_) => {
                    rules.push(vec![(Some(r.clone()), i + 1)])
                }
                CharacterClass::Repeat(_) => {
                    let v = vec![(Some(r.clone()), i), (None, i + 1)];
                    rules.push(v);
                }
            }
        }
        // rules.push(vec![(None, 0)]);
        self.rules = rules;
    }

    fn match_pattern(self, input_line: &str) -> bool {
        let mut cs = vec![0; 1];
        let len = input_line.len();
        for (i, c) in input_line.chars().enumerate() {
            let mut ns = cs.clone();
            for j in &cs {
                if j >= &self.rules.len() {
                    return true;
                }
                for r in &self.rules[*j] {
                    let cond = &r.0;
                    let state = r.1;
                    if state >= self.rules.len() {
                        return true;
                    }
                    if let Some(cond) = cond {
                        if cond.check_condition(&c, i == 0 || i == len - 1) {
                            ns.push(state);
                        }
                    } else {
                        ns.push(state)
                    }
                }
            }
            cs = self.epsilon_cloruse(ns);
            // cs.clear();
            // cs.append(&mut ns);
        }
        // return cs.contains(&0);
        false
    }

    fn epsilon_cloruse(&self, mut ns: Vec<usize>) -> Vec<usize> {
        let mut x = Vec::new();
        for s in &ns {
            self.rules[*s]
                .iter()
                .for_each(|r: &(Option<CharacterClass>, usize)| {
                    let cond = &r.0;
                    let state = r.1;
                    if cond.is_none() {
                        x.push(state);
                    }
                });
        }
        ns.append(&mut x);
        ns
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
            classes_vec.push(CharacterClass::EndOfLine);
            continue;
        }
        if c == '+' {
            classes_vec.push(CharacterClass::Repeat(prev));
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
