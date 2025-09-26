use std::env;
use std::io;
use std::process;

#[derive(Debug, Clone)]
enum CharacterClass {
    Digit,
    Word,
    Char(char),
    PositiveCharGroup(Vec<CharacterClass>),
    NegativeCharGroup(Vec<CharacterClass>),
    StartAnchor,
    EndAnchor,
    Repeat(Box<CharacterClass>),
    Optional(Box<CharacterClass>),
    Wildcard,
}

impl CharacterClass {
    fn check_condition(&self, c: &char) -> bool {
        match self {
            CharacterClass::Char(ch) => c == ch,
            CharacterClass::Digit => matches!(c, '0'..='9'),
            CharacterClass::Word => matches!(c, 'a'..='z' | 'A'..='Z' | '0'..='9' | '_'),
            CharacterClass::PositiveCharGroup(g) => {
                for ch in g {
                    if ch.check_condition(c) {
                        return true;
                    }
                }
                false
            }
            CharacterClass::NegativeCharGroup(g) => {
                for ch in g {
                    if ch.check_condition(c) {
                        return false;
                    }
                }
                true
            }
            // CharacterClass::StartAnchor => is_at_start,
            // CharacterClass::EndAnchor => is_at_end,
            CharacterClass::Repeat(ch) => ch.check_condition(c),
            CharacterClass::Optional(ch) => ch.check_condition(c),
            CharacterClass::Wildcard => true,
            _ => unreachable!(),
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
                | CharacterClass::EndAnchor
                | CharacterClass::StartAnchor => {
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
        let chars = input_line.chars();
        let mut current_states = vec![0; 1];
        let len = input_line.len();
        for (i, c) in chars.enumerate() {
            // println!("------Reading {c}");
            current_states = match self.epsilon_cloruse(current_states, i == 0, i == len - 1) {
                Some(current_states) => current_states,
                None => return true,
            };
            if current_states.is_empty() {
                current_states = vec![0];
            }
            // println!("Current states: {current_states:?}");
            let mut next_states = Vec::new();
            for j in &current_states {
                if j >= &self.rules.len() {
                    // return true;
                    break;
                }
                for r in &self.rules[*j] {
                    let cond = &r.0;
                    let state = &r.1;
                    if let Some(cond) = cond {
                        match cond {
                            CharacterClass::EndAnchor => {
                                // if we got in here in a for loop, it means that some character corresponds to
                                // EndAnchor, if this is a case, then return false.
                                // if it was really the end of the line, then it won't be accessed through the loop.
                                return false;
                            }
                            CharacterClass::StartAnchor => {
                                if i == 0 {
                                    next_states.extend(state);
                                }
                            }
                            _ => {
                                if cond.check_condition(&c) {
                                    next_states.extend(state);
                                }
                            }
                        }
                    } else {
                        next_states.extend(state)
                    }
                }
            }
            // println!("Next states: {next_states:?}");
            current_states = next_states;
        }
        current_states = match self.epsilon_cloruse(current_states, false, true) {
            Some(current_states) => current_states,
            None => return true,
        };
        current_states.contains(&self.rules.len())
    }

    fn epsilon_cloruse(
        &self,
        mut vec: Vec<usize>,
        at_start: bool,
        at_end: bool,
    ) -> Option<Vec<usize>> {
        let mut x = vec.clone();
        // println!("{x:?}");
        for s in &vec {
            if *s >= self.rules.len() {
                return None;
            }
            self.rules[*s]
                .iter()
                .for_each(|r: &(Option<CharacterClass>, Vec<usize>)| {
                    let cond = &r.0;
                    let state = &r.1;
                    match cond {
                        None => x.extend(state),
                        Some(CharacterClass::StartAnchor) if at_start => {
                            x.extend(state);
                            let index = x.iter().position(|x| x == s).unwrap();
                            x.remove(index);
                        }
                        Some(CharacterClass::EndAnchor) if at_end => {
                            x.extend(state);
                            let index = x.iter().position(|x| x == s).unwrap();
                            x.remove(index);
                        }
                        _ => (),
                    }
                });
        }
        // vec.append(&mut x);
        vec = x;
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
    let mut prev: char = '\0';
    let mut in_group = false;
    let mut is_negative_group = false;

    for c in chars {
        let mut ch;
        if prev == '\\' {
            match c {
                'd' => {
                    ch = CharacterClass::Digit;
                }
                'w' => {
                    ch = CharacterClass::Word;
                }
                '\\' | '[' | ']' | '^' | '$' | '+' | '*' | '?' | '.' => {
                    ch = CharacterClass::Char(c);
                }
                _ => panic!("Unhandled character class: {}", c),
            }
            prev = c;
            classes_vec.push(ch);
            continue;
        }
        match c {
            '\\' => {
                prev = c;
                continue;
            }
            '[' => {
                in_group = true;
                is_negative_group = false;
                prev = c;
                continue;
            }
            ']' => {
                in_group = false;
                ch = if is_negative_group {
                    CharacterClass::NegativeCharGroup(group.clone())
                } else {
                    CharacterClass::PositiveCharGroup(group.clone())
                };
                group.clear();
            }
            '^' if in_group && prev == '[' => {
                is_negative_group = true;
                prev = c;
                continue;
            }
            '^' => {
                ch = CharacterClass::StartAnchor;
            }
            '$' => {
                ch = CharacterClass::EndAnchor;
            }
            '+' => {
                ch = classes_vec.last().unwrap().clone();
                ch = CharacterClass::Repeat(Box::new(ch));
            }
            '*' => {
                ch = classes_vec.pop().unwrap();
                ch = CharacterClass::Repeat(Box::new(ch));
            }
            '?' => {
                ch = classes_vec.pop().unwrap().clone();
                ch = CharacterClass::Optional(Box::new(ch));
            }
            '.' => {
                ch = CharacterClass::Wildcard;
            }
            _ => {
                ch = CharacterClass::Char(c);
            }
        }
        if in_group {
            group.push(ch);
            continue;
        }
        prev = c;
        classes_vec.push(ch);
    }
    classes_vec
}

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
