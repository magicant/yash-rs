// This file is part of yash, an extended POSIX shell.
// Copyright (C) 2026 WATANABE Yuki
//
// This program is free software: you can redistribute it and/or modify
// it under the terms of the GNU General Public License as published by
// the Free Software Foundation, either version 3 of the License, or
// (at your option) any later version.
//
// This program is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
// GNU General Public License for more details.
//
// You should have received a copy of the GNU General Public License
// along with this program.  If not, see <https://www.gnu.org/licenses/>.

//! Experimental parsers that accept an expression only if it has exactly one
//! parse
//!
//! This module tries an Earley parser for the general grammar of the `test`
//! built-in (used for five or more arguments). The parser builds a shared
//! packed parse forest (SPPF), and the code in this module analyzes the
//! forest: it counts the parses (up to two), builds the expression if there is
//! exactly one, and finds the first argument whose role differs between two
//! parses if there are more.
//!
//! The grammar encodes the precedence of the operators in its layers, so the
//! only source of ambiguity is that an argument may be read either as an
//! operator or as an operand:
//!
//! ```text
//! E → E -o T | T
//! T → T -a F | F
//! F → ! F | P
//! P → ( E ) | unary-operator word | word binary-operator word | word
//! ```

mod earley;

use super::{Expression, binary_operator, unary_operator};
use std::collections::{HashMap, HashSet};
use yash_env::semantics::Field;

/// Grammar symbol
///
/// The terminal symbols come first. A terminal symbol is a class of
/// arguments. An argument may belong to more than one class; every argument
/// belongs to `Word`.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum Sym {
    Word,
    Or,
    And,
    Not,
    LParen,
    RParen,
    Unary,
    Binary,
    P,
    F,
    T,
    E,
    Start,
}

use Sym::*;

pub const TERMINALS: [Sym; 8] = [Word, Or, And, Not, LParen, RParen, Unary, Binary];

impl Sym {
    pub fn is_terminal(self) -> bool {
        self <= Binary
    }

    /// Order of symbols that derive the same span through unit rules
    fn level(self) -> u8 {
        match self {
            P => 1,
            F => 2,
            T => 3,
            E => 4,
            Start => 5,
            _ => 0,
        }
    }

    /// Description of the role of an argument read as this terminal
    pub fn role(self) -> &'static str {
        match self {
            Word => "an operand",
            Or => "the -o operator",
            And => "the -a operator",
            Not => "the ! operator",
            LParen => "an opening parenthesis",
            RParen => "a closing parenthesis",
            Unary => "a unary operator",
            Binary => "a binary operator",
            _ => unreachable!(),
        }
    }
}

/// Production rule
pub struct Rule {
    pub lhs: Sym,
    pub rhs: &'static [Sym],
}

pub const RULES: &[Rule] = &[
    Rule {
        lhs: Start,
        rhs: &[E],
    }, // 0
    Rule {
        lhs: E,
        rhs: &[E, Or, T],
    }, // 1
    Rule { lhs: E, rhs: &[T] }, // 2
    Rule {
        lhs: T,
        rhs: &[T, And, F],
    }, // 3
    Rule { lhs: T, rhs: &[F] }, // 4
    Rule {
        lhs: F,
        rhs: &[Not, F],
    }, // 5
    Rule { lhs: F, rhs: &[P] }, // 6
    Rule {
        lhs: P,
        rhs: &[LParen, E, RParen],
    }, // 7
    Rule {
        lhs: P,
        rhs: &[Unary, Word],
    }, // 8
    Rule {
        lhs: P,
        rhs: &[Word, Binary, Word],
    }, // 9
    Rule {
        lhs: P,
        rhs: &[Word],
    }, // 10
];

/// Tests whether the argument belongs to the terminal class.
pub fn matches(terminal: Sym, field: &Field) -> bool {
    match terminal {
        Word => true,
        Or => field.value == "-o",
        And => field.value == "-a",
        Not => field.value == "!",
        LParen => field.value == "(",
        RParen => field.value == ")",
        Unary => unary_operator(field).is_some(),
        Binary => binary_operator(field).is_some(),
        _ => false,
    }
}

/// Computes the follow set of each nonterminal.
///
/// `None` in a set stands for the end of input.
pub fn follow_sets() -> HashMap<Sym, HashSet<Option<Sym>>> {
    // FIRST of a nonterminal is the FIRST of the first symbols of its rules,
    // since there are no empty rules.
    let mut first: HashMap<Sym, HashSet<Sym>> = HashMap::new();
    for t in TERMINALS {
        first.insert(t, HashSet::from([t]));
    }
    loop {
        let mut changed = false;
        for rule in RULES {
            let add = first.get(&rule.rhs[0]).cloned().unwrap_or_default();
            let set = first.entry(rule.lhs).or_default();
            for t in add {
                changed |= set.insert(t);
            }
        }
        if !changed {
            break;
        }
    }

    let mut follow: HashMap<Sym, HashSet<Option<Sym>>> = HashMap::new();
    follow.entry(Start).or_default().insert(None);
    loop {
        let mut changed = false;
        for rule in RULES {
            for (i, &sym) in rule.rhs.iter().enumerate() {
                if sym.is_terminal() {
                    continue;
                }
                let add: HashSet<Option<Sym>> = match rule.rhs.get(i + 1) {
                    Some(next) => first[next].iter().map(|&t| Some(t)).collect(),
                    None => follow.get(&rule.lhs).cloned().unwrap_or_default(),
                };
                let set = follow.entry(sym).or_default();
                for t in add {
                    changed |= set.insert(t);
                }
            }
        }
        if !changed {
            break;
        }
    }
    follow
}

/// Tests whether the argument at `index` (or the end of input) can follow the
/// nonterminal.
pub fn can_follow(
    follow: &HashMap<Sym, HashSet<Option<Sym>>>,
    sym: Sym,
    args: &[Field],
    index: usize,
) -> bool {
    let follow = &follow[&sym];
    match args.get(index) {
        Some(field) => follow.iter().any(|t| t.is_some_and(|t| matches(t, field))),
        None => follow.contains(&None),
    }
}

/// Node of a shared packed parse forest
///
/// A node represents all derivations of the arguments in `start..end` from
/// `sym`. Each family is one way of deriving them: a rule and the child nodes
/// for the symbols on its right-hand side. Terminal nodes have no families.
#[derive(Debug)]
pub struct Node {
    pub sym: Sym,
    pub start: usize,
    pub end: usize,
    pub families: Vec<(usize, Vec<usize>)>,
}

/// Shared packed parse forest
#[derive(Debug, Default)]
pub struct Sppf {
    pub nodes: Vec<Node>,
    index: HashMap<(Sym, usize, usize), usize>,
    family_set: HashSet<(usize, usize, Vec<usize>)>,
}

impl Sppf {
    /// Returns the node for the symbol and span, creating it if needed.
    ///
    /// The second value is true if the node was created.
    pub fn node(&mut self, sym: Sym, start: usize, end: usize) -> (usize, bool) {
        if let Some(&id) = self.index.get(&(sym, start, end)) {
            return (id, false);
        }
        let id = self.nodes.len();
        self.nodes.push(Node {
            sym,
            start,
            end,
            families: Vec::new(),
        });
        self.index.insert((sym, start, end), id);
        (id, true)
    }

    /// Sorts the families of every node in a canonical order.
    ///
    /// The order in which a parser finds the families depends on the
    /// algorithm. Sorting them makes the analysis deterministic, so that the
    /// reported ambiguity does not depend on the parsing algorithm.
    fn normalize(&mut self) {
        let keys: Vec<_> = self.nodes.iter().map(|n| (n.sym, n.start, n.end)).collect();
        for node in &mut self.nodes {
            node.families.sort_by_cached_key(|(rule, children)| {
                (*rule, children.iter().map(|&c| keys[c]).collect::<Vec<_>>())
            });
        }
    }

    /// Adds a family to the node unless it already has it.
    pub fn add_family(&mut self, node: usize, rule: usize, children: Vec<usize>) {
        if self.family_set.insert((node, rule, children.clone())) {
            self.nodes[node].families.push((rule, children));
        }
    }
}

/// Error found by an experimental parser
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ExperimentError {
    /// No parse exists. `index` is the index of the first argument that
    /// cannot continue any parse, or the number of arguments if the
    /// expression ends prematurely.
    NoParse { index: usize },
    /// More than one parse exists. The argument at `index` has different
    /// roles in two of the parses.
    Ambiguous { index: usize, roles: (Sym, Sym) },
}

impl ExperimentError {
    /// Formats the error as a message like the built-in would print.
    pub fn message(&self, args: &[Field]) -> String {
        match *self {
            Self::NoParse { index } => match args.get(index) {
                Some(field) => format!("unexpected argument `{}`", field.value),
                None => "missing operand at the end of the expression".to_string(),
            },
            Self::Ambiguous { index, roles } => format!(
                "ambiguous expression: `{}` (argument {}) can be {} or {}",
                args[index].value,
                index + 1,
                roles.0.role(),
                roles.1.role(),
            ),
        }
    }
}

/// Number of parses, saturated at two
type Count = u8;

/// Analyzes the parse forest.
///
/// `root` is the node for `E` spanning all the arguments, if any. Returns the
/// expression if there is exactly one parse.
pub fn analyze<'a>(
    mut sppf: Sppf,
    root: usize,
    args: &'a [Field],
) -> Result<Expression<'a>, ExperimentError> {
    sppf.normalize();
    let sppf = &sppf;
    let counts = count(sppf);
    if counts[root] >= 2 {
        return Err(find_ambiguity(sppf, &counts, root));
    }
    debug_assert_eq!(counts[root], 1);
    Ok(build(sppf, &counts, root, args))
}

fn family_count(counts: &[Count], children: &[usize]) -> Count {
    children.iter().fold(1, |product, &child| {
        product.saturating_mul(counts[child]).min(2)
    })
}

/// Counts the parses for every node, bottom-up without recursion.
fn count(sppf: &Sppf) -> Vec<Count> {
    // A child spans fewer arguments than its parent, or the same arguments
    // through a unit rule, in which case its symbol has a lower level.
    let mut order: Vec<usize> = (0..sppf.nodes.len()).collect();
    order.sort_by_key(|&id| {
        let node = &sppf.nodes[id];
        (node.end - node.start, node.sym.level())
    });
    let mut counts = vec![0; sppf.nodes.len()];
    for id in order {
        let node = &sppf.nodes[id];
        counts[id] = if node.sym.is_terminal() {
            1
        } else {
            node.families.iter().fold(0, |sum: Count, (_, children)| {
                sum.saturating_add(family_count(&counts, children)).min(2)
            })
        };
    }
    counts
}

/// Returns the first family that yields at least one parse.
fn chosen_family<'s>(sppf: &'s Sppf, counts: &[Count], node: usize) -> &'s (usize, Vec<usize>) {
    sppf.nodes[node]
        .families
        .iter()
        .find(|(_, children)| family_count(counts, children) > 0)
        .expect("node with a parse must have a family with a parse")
}

/// Builds the expression of the unique parse without recursion.
fn build<'a>(sppf: &Sppf, counts: &[Count], root: usize, args: &'a [Field]) -> Expression<'a> {
    enum Value<'a> {
        Token(&'a Field),
        Expr(Expression<'a>),
    }
    let mut stack: Vec<(usize, Vec<Value<'a>>)> = vec![(root, Vec::new())];
    loop {
        let (node, values) = stack.last_mut().unwrap();
        let (rule, children) = chosen_family(sppf, counts, *node);
        if let Some(&child) = children.get(values.len()) {
            let child_node = &sppf.nodes[child];
            if child_node.sym.is_terminal() {
                values.push(Value::Token(&args[child_node.start]));
            } else {
                stack.push((child, Vec::new()));
            }
            continue;
        }

        let (_, values) = stack.pop().unwrap();
        let mut values = values.into_iter();
        let mut next = || values.next().unwrap();
        let expr = |value| match value {
            Value::Expr(expr) => Box::new(expr),
            Value::Token(_) => unreachable!(),
        };
        let token = |value| match value {
            Value::Token(field) => field,
            Value::Expr(_) => unreachable!(),
        };
        let result = match rule {
            1 => {
                let lhs = expr(next());
                next();
                Expression::Or(lhs, expr(next()))
            }
            3 => {
                let lhs = expr(next());
                next();
                Expression::And(lhs, expr(next()))
            }
            5 => {
                next();
                Expression::Not(expr(next()))
            }
            0 | 2 | 4 | 6 => *expr(next()),
            7 => {
                next();
                *expr(next())
            }
            8 => {
                let operator_field = token(next());
                Expression::Unary {
                    operator: unary_operator(operator_field).unwrap(),
                    operator_field,
                    operand: token(next()),
                }
            }
            9 => {
                let lhs = token(next());
                let operator_field = token(next());
                Expression::Binary {
                    lhs,
                    operator: binary_operator(operator_field).unwrap(),
                    operator_field,
                    rhs: token(next()),
                }
            }
            10 => Expression::Single(token(next())),
            _ => unreachable!(),
        };
        match stack.last_mut() {
            Some((_, values)) => values.push(Value::Expr(result)),
            None => return result,
        }
    }
}

/// Fills in the roles of the arguments in one parse of the node.
fn fill_roles(sppf: &Sppf, counts: &[Count], node: usize, roles: &mut [Sym]) {
    let mut stack = vec![node];
    while let Some(node) = stack.pop() {
        let n = &sppf.nodes[node];
        if n.sym.is_terminal() {
            roles[n.start] = n.sym;
        } else {
            stack.extend(&chosen_family(sppf, counts, node).1);
        }
    }
}

/// Finds an argument that has different roles in two parses.
fn find_ambiguity(sppf: &Sppf, counts: &[Count], root: usize) -> ExperimentError {
    let mut node = root;
    loop {
        let families: Vec<_> = sppf.nodes[node]
            .families
            .iter()
            .filter(|(_, children)| family_count(counts, children) > 0)
            .collect();
        if let [(_, first), (_, second), ..] = families[..] {
            let n = &sppf.nodes[node];
            let mut roles_1 = vec![Word; n.end];
            let mut roles_2 = vec![Word; n.end];
            for &child in first {
                fill_roles(sppf, counts, child, &mut roles_1);
            }
            for &child in second {
                fill_roles(sppf, counts, child, &mut roles_2);
            }
            let index = (n.start..n.end)
                .find(|&i| roles_1[i] != roles_2[i])
                .unwrap_or(n.start);
            // Sort the roles so that the result does not depend on the order
            // in which the parser found the families.
            let (a, b) = (roles_1[index], roles_2[index]);
            return ExperimentError::Ambiguous {
                index,
                roles: (a.min(b), a.max(b)),
            };
        }
        // The only family has a child with more than one parse.
        let (_, children) = families[0];
        node = *children
            .iter()
            .find(|&&child| counts[child] >= 2)
            .expect("ambiguous node must have an ambiguous child");
    }
}

#[cfg(test)]
mod tests {
    use super::super::Parser;
    use super::*;
    use std::time::{Duration, Instant};

    fn fields(args: &str) -> Vec<Field> {
        args.split(' ').map(Field::dummy).collect()
    }

    type ParseFn = for<'a> fn(&'a [Field]) -> Result<Expression<'a>, ExperimentError>;

    const PARSERS: [(&str, ParseFn); 1] = [("Earley", earley::parse)];

    fn assert_both(args: &str, expected: Result<&str, ExperimentError>) {
        let args = fields(args);
        for (name, parse) in PARSERS {
            let result = parse(&args);
            match &expected {
                Ok(_) => assert!(result.is_ok(), "{name}: {result:?}"),
                Err(e) => assert_eq!(result.as_ref().unwrap_err(), e, "{name}"),
            }
        }
    }

    #[test]
    fn unique_parses() {
        assert_both("x -a y -o z", Ok(""));
        assert_both("! = x -a y", Ok(""));
        assert_both("( -n ) -a x", Ok(""));
        assert_both("x = y -o ! -n z", Ok(""));
        assert_both("( ( x ) )", Ok(""));
    }

    #[test]
    fn unique_parse_builds_expected_tree() {
        let args = fields("( -n ) -a x");
        let expected = Expression::And(
            Box::new(Expression::Single(&args[1])),
            Box::new(Expression::Single(&args[4])),
        );
        assert_eq!(earley::parse(&args), Ok(expected));
    }

    #[test]
    fn no_parse() {
        assert_both("x y z w v", Err(ExperimentError::NoParse { index: 1 }));
        assert_both("( x -a y", Err(ExperimentError::NoParse { index: 4 }));
        assert_both("x -a y -o", Err(ExperimentError::NoParse { index: 4 }));
    }

    #[test]
    fn ambiguous() {
        // (-n "-a") -o "x", or "-n" -a (-o "x")
        assert_both(
            "-n -a -o x",
            Err(ExperimentError::Ambiguous {
                index: 0,
                roles: (Word, Unary),
            }),
        );
    }

    /// Parses every combination of a few arguments, and prints some ambiguous
    /// ones.
    ///
    /// The number of ambiguous combinations was cross-checked with a GLR
    /// parser in an earlier experiment.
    #[test]
    fn short_inputs() {
        const ALPHABET: [&str; 8] = ["x", "-n", "=", "!", "(", ")", "-a", "-o"];
        let mut ambiguous = Vec::new();
        for len in 4..=5 {
            for mut code in 0..ALPHABET.len().pow(len) {
                let args: Vec<Field> = (0..len)
                    .map(|_| {
                        let field = Field::dummy(ALPHABET[code % ALPHABET.len()]);
                        code /= ALPHABET.len();
                        field
                    })
                    .collect();
                if let Err(ExperimentError::Ambiguous { .. }) = earley::parse(&args) {
                    ambiguous.push(
                        args.iter()
                            .map(|f| f.value.as_str())
                            .collect::<Vec<_>>()
                            .join(" "),
                    );
                }
            }
        }
        assert_eq!(ambiguous.len(), 613);
        println!(
            "{} ambiguous, e.g. {:?}",
            ambiguous.len(),
            &ambiguous[..ambiguous.len().min(20)]
        );
    }

    /// Prints a table of results for some expressions.
    ///
    /// Run with `cargo test -p yash-builtin experiment::tests::show -- --ignored --nocapture`.
    #[test]
    #[ignore = "prints a table for manual inspection"]
    fn show_examples() {
        let examples = [
            "( -n ) -a x",
            "( ! ) -o x",
            "-n -a -n -a x",
            "! = x -a y",
            "x = y -o z",
            "-n -a -a -a -n",
            "( = ) -a x",
            "! ( -n ) -a x",
            "-n = -n -a x",
            "( x -a y",
            "x y z w v",
            "x -a y -o",
            "-n ( -a ) -n",
            "! -n -a ! -n",
            "( -z ) = ( -a x",
            "-n -a -o x",
            "! ! -o x",
            "x -a -o y -a z",
        ];
        for example in examples {
            let args = fields(example);
            let current = current_parse(&args);
            println!("test {example}");
            println!("  current: {current}");
            for (name, parse) in PARSERS {
                let result = match parse(&args) {
                    Ok(expr) => format!("ok {}", show(&expr)),
                    Err(e) => format!("error: {}", e.message(&args)),
                };
                println!("  {name}: {result}");
            }
        }
    }

    fn current_parse(args: &[Field]) -> String {
        let mut parser = Parser { non_portable: None };
        match parser.parse_all(args) {
            Ok(expr) => format!("ok {}", show(&expr)),
            Err(e) => format!("error: {}", e.cause),
        }
    }

    fn show(expr: &Expression) -> String {
        match expr {
            Expression::False => "false".to_string(),
            Expression::Single(f) => format!("{:?}", f.value),
            Expression::Unary {
                operator_field,
                operand,
                ..
            } => format!("({} {:?})", operator_field.value, operand.value),
            Expression::Binary {
                lhs,
                operator_field,
                rhs,
                ..
            } => format!("({:?} {} {:?})", lhs.value, operator_field.value, rhs.value),
            Expression::Not(e) => format!("!{}", show(e)),
            Expression::And(a, b) => format!("({} -a {})", show(a), show(b)),
            Expression::Or(a, b) => format!("({} -o {})", show(a), show(b)),
        }
    }

    /// Measures the parsing time for long inputs.
    ///
    /// Run with `cargo test --release -p yash-builtin experiment::tests::bench -- --ignored --nocapture`.
    #[test]
    #[ignore = "benchmark; run in release mode"]
    fn bench() {
        // Deep trees need a large stack to be dropped.
        std::thread::Builder::new()
            .stack_size(1 << 30)
            .spawn(bench_main)
            .unwrap()
            .join()
            .unwrap();
    }

    fn bench_main() {
        type Generator = fn(usize) -> Vec<String>;
        let patterns: [(&str, Generator); 8] = [
            ("x -a x -a ... x", |n| alternate(n, "x", "-a")),
            ("x = x -o x = x ...", |n| {
                (0..n)
                    .map(|i| ["x", "=", "x", "-o"][i % 4].to_string())
                    .collect()
            }),
            ("! ! ... ! x", |n| prefix(n, "!", "x")),
            ("( ( ... x ... ) )", |n| {
                let half = n / 2;
                let mut v = vec!["(".to_string(); half];
                v.push("x".to_string());
                v.extend(std::iter::repeat_n(")".to_string(), half));
                v
            }),
            ("-n -n ... -n", |n| vec!["-n".to_string(); n | 1]),
            ("-a -a ... -a", |n| vec!["-a".to_string(); n | 1]),
            ("( ( ... (", |n| vec!["(".to_string(); n]),
            ("= = ... =", |n| vec!["=".to_string(); n | 1]),
        ];
        let sizes = [11, 101, 1_001, 10_001, 100_001];
        let limit = Duration::from_secs(5);
        for (name, generate) in patterns {
            println!("{name}");
            let mut skip = [false; 2];
            for n in sizes {
                let args: Vec<Field> = generate(n).into_iter().map(Field::dummy).collect();
                let mut line = format!("  n = {:>7}:", args.len());
                let current: ParseFn = |args| {
                    let mut parser = Parser { non_portable: None };
                    parser
                        .parse_all(args)
                        .map_err(|_| ExperimentError::NoParse { index: 0 })
                };
                let all: [(&str, ParseFn); 2] = [("current", current), PARSERS[0]];
                for (i, (parser_name, parse)) in all.into_iter().enumerate() {
                    if skip[i] {
                        line += &format!("  {parser_name} skipped");
                        continue;
                    }
                    let start = Instant::now();
                    let result = parse(&args);
                    let elapsed = start.elapsed();
                    let outcome = match result {
                        Ok(_) => "ok",
                        Err(ExperimentError::NoParse { .. }) => "no-parse",
                        Err(ExperimentError::Ambiguous { .. }) => "ambiguous",
                    };
                    line += &format!("  {parser_name} {elapsed:.2?} ({outcome})");
                    if elapsed > limit / 10 {
                        skip[i] = true;
                    }
                }
                println!("{line}");
            }
        }
    }

    fn alternate(n: usize, operand: &str, operator: &str) -> Vec<String> {
        (0..n | 1)
            .map(|i| if i % 2 == 0 { operand } else { operator }.to_string())
            .collect()
    }

    fn prefix(n: usize, op: &str, last: &str) -> Vec<String> {
        let mut v = vec![op.to_string(); n - 1];
        v.push(last.to_string());
        v
    }
}
