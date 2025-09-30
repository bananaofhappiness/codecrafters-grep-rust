use std::{
    collections::HashMap,
    env,
    fs::File,
    io::{self, BufRead, BufReader},
    path::PathBuf,
    process,
};

use rayon::prelude::*;
use walkdir::WalkDir;

#[derive(Debug, Clone)]
enum Token {
    Digit,
    Word,
    Char(char),
    PositiveCharGroup(Vec<Token>),
    NegativeCharGroup(Vec<Token>),
    StartAnchor,
    EndAnchor,
    Repeat(Box<Token>),
    Optional(Box<Token>),
    Wildcard,
    Alternation(Vec<Token>),
    CapturingGroup(Vec<Token>),
    Backreference(usize),
    StartOfCapturingGroup(usize),
    EndOfCapturingGroup,
}

impl Token {
    fn check_condition(&self, c: &char) -> bool {
        match self {
            Token::Char(ch) => c == ch,
            Token::Digit => matches!(c, '0'..='9'),
            Token::Word => matches!(c, 'a'..='z' | 'A'..='Z' | '0'..='9' | '_'),
            Token::PositiveCharGroup(g) => {
                for ch in g {
                    if ch.check_condition(c) {
                        return true;
                    }
                }
                false
            }
            Token::NegativeCharGroup(g) => {
                for ch in g {
                    if ch.check_condition(c) {
                        return false;
                    }
                }
                true
            }
            // CharacterClass::StartAnchor => is_at_start,
            // CharacterClass::EndAnchor => is_at_end,
            Token::Repeat(ch) => ch.check_condition(c),
            Token::Optional(ch) => ch.check_condition(c),
            Token::Wildcard => true,
            _ => unreachable!(),
        }
    }

    fn len(&self) -> usize {
        match self {
            Token::NegativeCharGroup(g)
            | Token::PositiveCharGroup(g)
            | Token::Alternation(g)
            | Token::CapturingGroup(g) => g.len(),
            Token::StartAnchor => 0,
            Token::EndAnchor => 0,
            _ => 1,
        }
    }

    // fn get(&self, i: usize) -> Option<&CharacterClass> {
    //     match self {
    //         CharacterClass::NegativeCharGroup(g)
    //         | CharacterClass::PositiveCharGroup(g)
    //         | CharacterClass::Alternation(g)
    //         | CharacterClass::CapturingGroup(g) => g.get(i),
    //         _ => unimplemented!(),
    //     }
    // }
}

impl IntoIterator for &Token {
    type Item = Token;

    type IntoIter = std::vec::IntoIter<Self::Item>;

    fn into_iter(self) -> Self::IntoIter {
        match self {
            Token::Alternation(g)
            | Token::CapturingGroup(g)
            | Token::PositiveCharGroup(g)
            | Token::NegativeCharGroup(g) => g.clone().into_iter(),
            _ => unimplemented!(),
        }
    }
}

type Rule = Vec<(Option<Token>, Vec<usize>)>;
type Rules = Vec<Rule>;

struct Nfa {
    rules: Rules,
    finish_state: usize,
    backreferences: HashMap<usize, String>,
    references: Vec<usize>,
}

impl Nfa {
    fn new() -> Self {
        Self {
            rules: Vec::new(),
            finish_state: 0,
            backreferences: HashMap::new(),
            references: Vec::new(),
        }
    }

    fn make_rules(&mut self, pattern: Vec<Token>) {
        println!("{pattern:?}");
        let mut rules = Vec::new();
        let mut i = 0;
        for r in pattern.iter() {
            match r {
                // Token::Char(_)
                // | Token::Digit
                // | Token::Word
                // | Token::NegativeCharGroup(_)
                // | Token::PositiveCharGroup(_)
                // | Token::EndAnchor
                // | Token::StartAnchor
                // | Token::Backreference(_)
                // | Token::Wildcard
                // | Token::EndOfCapturingGroup
                // | Token::StartOfCapturingGroup(_) => {
                //     rules.push(vec![(Some(r.clone()), vec![i + 1])]);
                // }
                Token::Repeat(_) => {
                    rules.push(vec![(Some(r.clone()), vec![i]), (None, vec![i + 1])]);
                }
                Token::Optional(_) => {
                    rules.push(vec![(Some(r.clone()), vec![i + 1]), (None, vec![i + 1])]);
                }
                Token::CapturingGroup(vec) => {
                    let total_len: usize = vec.iter().map(|v| v.len()).sum();
                    let num_of_vec = vec.len();
                    let mut rs = Vec::new();
                    let mut j = 1;
                    let mut states = vec![i + j];
                    for v in vec {
                        v.into_iter().for_each(|r| {
                            match r {
                                Token::Repeat(_) => {
                                    rs.push(vec![(Some(r.clone()), vec![i]), (None, vec![i + 1])]);
                                }
                                Token::Optional(_) => {
                                    rs.push(vec![
                                        (Some(r.clone()), vec![i + 1]),
                                        (None, vec![i + 1]),
                                    ]);
                                }
                                _ => rs.push(vec![(Some(r), vec![i + j + 1])]),
                            }
                            j += 1;
                        });
                        rs.push(vec![(None, vec![total_len + num_of_vec + i])]);
                        j += 1;
                        states.push(j + i);
                    }
                    states.pop();
                    rs.pop();
                    rules.push(vec![(None, states)]);
                    rules.extend(rs);
                    i += total_len + num_of_vec - 1;
                }
                _ => rules.push(vec![(Some(r.clone()), vec![i + 1])]),
            }
            i += 1;
        }
        self.rules = rules;
        self.finish_state = i;
    }

    fn match_pattern(&mut self, mut input_line: &str) -> bool {
        input_line = input_line.trim();
        let chars = input_line.chars();
        let has_start_anchor = self.has_start_anchor();
        let mut in_capturing_group = false;
        let mut in_backreference = false;
        let mut reference_string = String::new();
        let mut backreference_index = 0;
        let mut string_index = 0;
        let mut current_states = if has_start_anchor {
            vec![1; 1]
        } else {
            vec![0; 1]
        };
        let _len = input_line.len();
        'char: for c in chars {
            println!("---------------\nReading '{c}'");
            println!("Current states before epsilon: {current_states:?}");
            if in_backreference {
                let string = self
                    .backreferences
                    .get(&backreference_index)
                    .unwrap()
                    .clone();
                match string.chars().nth(string_index) {
                    Some(ch) if ch == c => {
                        string_index += 1;
                        continue;
                    }
                    Some(ch) if ch != c => {
                        return false;
                    }
                    None => {
                        string_index = 0;
                    }
                    Some(_) => unreachable!(),
                }
            }
            if current_states.is_empty() && !has_start_anchor {
                current_states = vec![0];
            }
            if in_capturing_group {
                reference_string += &c.to_string();
            }
            self.epsilon_closure(&mut current_states, &mut reference_string);
            println!("Current states after epsilon: {current_states:?}");
            let mut next_states = Vec::new();
            for j in &current_states {
                if *j == self.finish_state {
                    return true;
                }
                if j >= &self.rules.len() {
                    // return true;
                    break;
                }
                for (cond, state) in &self.rules[*j] {
                    match cond {
                        Some(Token::EndAnchor) => {
                            continue;
                        }
                        Some(Token::StartAnchor) => {
                            continue;
                        }
                        Some(Token::StartOfCapturingGroup(_)) => {
                            in_capturing_group = true;

                            reference_string += &c.to_string();
                            continue;
                        }
                        Some(Token::EndOfCapturingGroup) => {
                            in_capturing_group = false;
                            continue;
                        }
                        Some(Token::Backreference(num)) => {
                            in_backreference = true;
                            backreference_index = *num;
                            let map = &self.backreferences;
                            let string = map.get(&backreference_index).unwrap();
                            match string.chars().nth(string_index) {
                                Some(ch) if ch == c => {
                                    println!("{c} == {ch}");
                                    string_index += 1;
                                    continue 'char;
                                }
                                Some(ch) if ch != c => {
                                    println!("{c} != {ch}");
                                    return false;
                                }
                                None => {
                                    println!("None!");
                                }
                                Some(_) => unreachable!(),
                            }
                            continue;
                        }
                        Some(cond) => {
                            println!("here");
                            if cond.check_condition(&c) {
                                next_states.extend(state);
                            }
                        }
                        None => continue,
                    }
                }
            }
            println!("Next states: {next_states:?}");
            current_states = next_states;
        }
        self.epsilon_closure(&mut current_states, &mut reference_string);
        current_states = self.handle_end_anchor(current_states);

        current_states.contains(&self.finish_state)
    }

    fn epsilon_closure(&mut self, vec: &mut Vec<usize>, reference_string: &mut String) {
        let mut prev = vec.clone();
        loop {
            for s in vec.clone() {
                if s >= self.rules.len() {
                    break;
                }
                for (cond, state) in self.rules[s].iter() {
                    match cond {
                        None => vec.extend(state),
                        Some(Token::StartOfCapturingGroup(reference)) => {
                            self.references.push(*reference);
                            vec.extend(state);
                        }
                        Some(Token::EndOfCapturingGroup) => {
                            vec.extend(state);
                            let index = self.references.last().unwrap();
                            let x = self.backreferences.get(&index);
                            match x {
                                Some(_) => continue,
                                None => {
                                    reference_string.pop();
                                    self.backreferences
                                        .insert(*index, reference_string.to_owned());
                                    self.references.pop();
                                    reference_string.clear();
                                }
                            }
                        }
                        Some(Token::Backreference(_)) => {
                            vec.extend(state);
                        }
                        _ => (),
                    }
                }
            }
            // vec.append(&mut x);
            vec.sort_unstable();
            vec.dedup();
            if *vec == prev {
                break;
            } else {
                prev = vec.clone();
            }
        }
    }

    fn has_start_anchor(&self) -> bool {
        if let Some(rules) = self.rules.get(0) {
            for (condition, _) in rules {
                if matches!(condition, Some(Token::StartAnchor)) {
                    return true;
                }
            }
        }
        false
    }

    fn handle_end_anchor(&self, states: Vec<usize>) -> Vec<usize> {
        let mut final_states = Vec::new();

        for &state in &states {
            if state >= self.rules.len() {
                final_states.push(state);
                continue;
            }

            for (condition, next_state_list) in &self.rules[state] {
                if matches!(condition, Some(Token::EndAnchor)) {
                    final_states.extend(next_state_list);
                }
            }

            let has_end_anchor = self.rules[state]
                .iter()
                .any(|(cond, _)| matches!(cond, Some(Token::EndAnchor)));
            if !has_end_anchor {
                final_states.push(state);
            }
        }
        final_states
    }
}

fn parse_pattern(pattern: &str) -> Vec<Token> {
    let iter = pattern.chars();
    let chars: Vec<char> = iter.collect();
    let mut tokens = Vec::new();
    let mut group = Vec::new();
    let mut alternation_group: Vec<Token> = Vec::new();
    let mut capturing_group: Vec<Token> = Vec::new();
    let mut prev: char = '\0';
    let mut in_group = false;
    let mut is_negative_group = false;
    let mut in_capturing_group = false;
    let mut in_alternation = false;
    let mut in_backreference = false;
    let mut backreference = String::new();
    let mut references = Vec::new();
    let mut reference = 1;

    for c in chars {
        let mut ch;
        if prev == '\\' {
            match c {
                c if in_backreference && !c.is_digit(10) => {
                    in_backreference = false;
                    let num = backreference.parse().unwrap();
                    tokens.push(Token::Backreference(num));
                    if c == '\\' {
                        prev = c;
                        continue;
                    }
                    ch = Token::Char(c);
                }
                _ if c.is_digit(10) => {
                    in_backreference = true;
                    backreference += &c.to_string();
                    continue;
                }
                'd' => {
                    ch = Token::Digit;
                }
                'w' => {
                    ch = Token::Word;
                }
                '\\' | '[' | ']' | '^' | '$' | '+' | '*' | '?' | '.' | '(' | ')' | '|' => {
                    ch = Token::Char(c);
                }
                _ => panic!("Unhandled character class: {}", c),
            }
        } else {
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
                        Token::NegativeCharGroup(group.clone())
                    } else {
                        Token::PositiveCharGroup(group.clone())
                    };
                    group.clear();
                }
                '^' if in_group && prev == '[' => {
                    is_negative_group = true;
                    prev = c;
                    continue;
                }
                '^' => {
                    ch = Token::StartAnchor;
                }
                '$' => {
                    ch = Token::EndAnchor;
                }
                '+' => {
                    if in_alternation {
                        ch = alternation_group.last().unwrap().clone();
                    } else if in_capturing_group {
                        ch = capturing_group.last().unwrap().clone();
                    } else {
                        ch = tokens.last().unwrap().clone();
                    }
                    ch = Token::Repeat(Box::new(ch));
                }
                '*' => {
                    if in_alternation {
                        ch = alternation_group.pop().unwrap();
                    } else if in_capturing_group {
                        ch = capturing_group.pop().unwrap();
                    } else {
                        ch = tokens.pop().unwrap();
                    }
                    ch = Token::Repeat(Box::new(ch));
                }
                '?' => {
                    ch = tokens.pop().unwrap().clone();
                    ch = Token::Optional(Box::new(ch));
                }
                '.' => {
                    ch = Token::Wildcard;
                }
                '(' => {
                    in_capturing_group = true;
                    in_alternation = true;
                    references.push(reference);
                    tokens.push(Token::StartOfCapturingGroup(reference));
                    reference += 1;
                    continue;
                }
                ')' => {
                    in_capturing_group = false;
                    in_alternation = false;
                    capturing_group.push(Token::Alternation(alternation_group.clone()));
                    alternation_group.clear();
                    tokens.push(Token::CapturingGroup(capturing_group.clone()));
                    capturing_group.clear();
                    ch = Token::EndOfCapturingGroup;
                }
                '|' => {
                    capturing_group.push(Token::Alternation(alternation_group.clone()));
                    alternation_group.clear();
                    continue;
                }
                _ => {
                    ch = Token::Char(c);
                }
            }
        }
        if in_group {
            group.push(ch);
            prev = c;
            continue;
        }
        if in_alternation {
            alternation_group.push(ch);
            prev = c;
            continue;
        };
        if in_capturing_group {
            capturing_group.push(ch);
            prev = c;
            continue;
        }
        prev = c;
        tokens.push(ch);
    }
    if in_backreference {
        let num = backreference.parse().unwrap();
        tokens.push(Token::Backreference(num));
    }
    tokens
}

fn main() {
    let mut recursive = false;
    let mut args = env::args();
    args.next();
    let arg = args.next().unwrap();
    if arg == "-r" {
        if args.next().unwrap() != "-E" {
            println!("Expected second argument to be '-E'");
            process::exit(1);
        }
        recursive = true;
    } else if arg != "-E" {
        println!("Expected first argument to be '-E'");
        process::exit(1);
    }

    let pattern = args.next().unwrap();

    let pattern = parse_pattern(&pattern);
    let mut nfa = Nfa::new();
    nfa.make_rules(pattern);
    println!("{:?}", nfa.rules);
    let mut paths: Vec<String> = Vec::new();
    while let Some(path) = args.next() {
        paths.push(path);
    }
    if paths.is_empty() {
        if recursive {
            println!("Expected directory");
            process::exit(1);
        }
        let mut input_line = String::new();
        io::stdin().read_line(&mut input_line).unwrap();
        if nfa.match_pattern(&input_line) {
            process::exit(0)
        }
        process::exit(1)
    }
    let mut matched_lines: Vec<String> = Vec::new();

    if recursive {
        let entries: Vec<PathBuf> = WalkDir::new(&paths[0])
            .into_iter()
            .filter_map(Result::ok)
            .filter(|e| e.file_type().is_file())
            .map(|e| e.into_path())
            .collect();
        for path in entries.as_parallel_slice() {
            let file = File::open(&path).unwrap();
            let reader = BufReader::new(file);
            for line in reader.lines() {
                let mut line = line.unwrap();
                if nfa.match_pattern(&line) {
                    let path = path.display();
                    line = format!("{path}:{line}");
                    matched_lines.push(line);
                }
            }
        }
    } else if paths.len() == 1 {
        let file = File::open(&paths[0]).unwrap();
        let reader = BufReader::new(file);
        for line in reader.lines() {
            let mut line = line.unwrap();
            if nfa.match_pattern(&line) {
                line = format!("{line}");
                matched_lines.push(line);
            }
        }
    } else {
        for path in paths.as_parallel_slice() {
            let file = File::open(&path).unwrap();
            let reader = BufReader::new(file);
            for line in reader.lines() {
                let mut line = line.unwrap();
                if nfa.match_pattern(&line) {
                    line = format!("{path}:{line}");
                    matched_lines.push(line);
                }
            }
        }
    }
    if matched_lines.is_empty() {
        process::exit(1)
    }
    for line in matched_lines {
        println!("{line}");
    }
    process::exit(0)
}
