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

//! Parser for the general grammar of the `test` built-in
//!
//! The general grammar is used for the expressions whose interpretation POSIX
//! does not specify. It encodes the precedence of the operators in its layers:
//!
//! ```text
//! expression → expression -o term | term
//! term → term -a factor | factor
//! factor → ! factor | primary
//! primary → ( expression ) | unary-operator word | word binary-operator word | word
//! ```
//!
//! An argument may be read either as an operator or as an operand (`word`
//! matches any argument), so an expression may have more than one parse. The
//! parser accepts an expression only if it has exactly one parse.

// The parser is an Earley parser. The recognizer records every completed item
// `(A, i, j)`, meaning that `A` derives the arguments in `i..j`. The parse
// forest is then built from the completed items, starting from `(expression, 0, n)`.
// The grammar has no empty rules, which keeps both phases simple.
//
// The recognizer uses one argument of lookahead: it completes an item only if
// the next argument can follow the nonterminal. Without the lookahead, every
// argument is also completed as an operand, and a prefix like `! ! ! ...`
// yields a quadratic number of completed items.

use super::{Node, binary_operator, unary_operator};
use crate::test::{AmbiguousExpression, Error, ErrorCause};
use std::collections::{HashMap, HashSet, VecDeque};
use std::fmt::Write as _;
use yash_env::semantics::Field;
use yash_quote::quoted;

/// Grammar symbol
///
/// The terminal symbols come first. A terminal symbol is a class of arguments.
/// An argument may belong to more than one class; every argument belongs to
/// `Word`.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
enum Symbol {
    Word,
    Or,
    And,
    Not,
    LeftParenthesis,
    RightParenthesis,
    UnaryOperator,
    BinaryOperator,
    Primary,
    Factor,
    Term,
    Expression,
}

use Symbol::*;

/// Bit that stands for the end of input in a set of terminals
const END: u16 = 1 << 15;

impl Symbol {
    const fn is_terminal(self) -> bool {
        self as u8 <= BinaryOperator as u8
    }

    /// Returns the bit for this terminal in a set of terminals.
    const fn bit(self) -> u16 {
        1 << self as u8
    }

    /// Returns the index of this nonterminal in an array of nonterminals.
    const fn index(self) -> usize {
        self as usize - Primary as usize
    }

    /// Returns the set of terminals that can follow this nonterminal,
    /// including [`END`].
    const fn follow(self) -> u16 {
        // The FOLLOW sets computed from the grammar
        match self {
            Expression => Or.bit() | RightParenthesis.bit() | END,
            _ => Or.bit() | And.bit() | RightParenthesis.bit() | END,
        }
    }
}

/// Returns the set of terminals the argument belongs to.
fn classes(field: &Field) -> u16 {
    let mut classes = Word.bit();
    match field.value.as_str() {
        "-o" => classes |= Or.bit(),
        "-a" => classes |= And.bit(),
        "!" => classes |= Not.bit(),
        "(" => classes |= LeftParenthesis.bit(),
        ")" => classes |= RightParenthesis.bit(),
        _ => {}
    }
    if unary_operator(field).is_some() {
        classes |= UnaryOperator.bit();
    }
    if binary_operator(field).is_some() {
        classes |= BinaryOperator.bit();
    }
    classes
}

/// Production rule of the grammar
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
enum Rule {
    /// `expression → expression -o term`
    ExpressionOrTerm,
    /// `expression → term`
    TermAsExpression,
    /// `term → term -a factor`
    TermAndFactor,
    /// `term → factor`
    FactorAsTerm,
    /// `factor → ! factor`
    NotFactor,
    /// `factor → primary`
    PrimaryAsFactor,
    /// `primary → ( expression )`
    ParenthesizedExpression,
    /// `primary → unary-operator word`
    UnaryOperatorWord,
    /// `primary → word binary-operator word`
    WordBinaryOperatorWord,
    /// `primary → word`
    Word,
}

impl Rule {
    const ALL: [Rule; 10] = [
        Rule::ExpressionOrTerm,
        Rule::TermAsExpression,
        Rule::TermAndFactor,
        Rule::FactorAsTerm,
        Rule::NotFactor,
        Rule::PrimaryAsFactor,
        Rule::ParenthesizedExpression,
        Rule::UnaryOperatorWord,
        Rule::WordBinaryOperatorWord,
        Rule::Word,
    ];

    const fn lhs(self) -> Symbol {
        match self {
            Rule::ExpressionOrTerm | Rule::TermAsExpression => Expression,
            Rule::TermAndFactor | Rule::FactorAsTerm => Term,
            Rule::NotFactor | Rule::PrimaryAsFactor => Factor,
            Rule::ParenthesizedExpression
            | Rule::UnaryOperatorWord
            | Rule::WordBinaryOperatorWord
            | Rule::Word => Primary,
        }
    }

    const fn rhs(self) -> &'static [Symbol] {
        match self {
            Rule::ExpressionOrTerm => &[Expression, Or, Term],
            Rule::TermAsExpression => &[Term],
            Rule::TermAndFactor => &[Term, And, Factor],
            Rule::FactorAsTerm => &[Factor],
            Rule::NotFactor => &[Not, Factor],
            Rule::PrimaryAsFactor => &[Primary],
            Rule::ParenthesizedExpression => &[LeftParenthesis, Expression, RightParenthesis],
            Rule::UnaryOperatorWord => &[UnaryOperator, Word],
            Rule::WordBinaryOperatorWord => &[Word, BinaryOperator, Word],
            Rule::Word => &[Word],
        }
    }

    /// Returns the rules whose left-hand side is the nonterminal.
    fn of(lhs: Symbol) -> impl Iterator<Item = Rule> {
        Self::ALL.into_iter().filter(move |rule| rule.lhs() == lhs)
    }
}

/// Earley item
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
struct Item {
    rule: Rule,
    /// Number of symbols of the right-hand side already recognized
    dot: usize,
    /// Index of the argument where the rule starts
    origin: usize,
}

impl Item {
    fn next_symbol(self) -> Option<Symbol> {
        self.rule.rhs().get(self.dot).copied()
    }
}

/// Earley items at a position
#[derive(Default)]
struct ItemSet {
    items: Vec<Item>,
    seen: HashSet<Item>,
    /// Indices into `items` of the items waiting for each nonterminal
    waiting: [Vec<usize>; 4],
}

impl ItemSet {
    fn add(&mut self, item: Item) {
        if self.seen.insert(item) {
            if let Some(symbol) = item.next_symbol()
                && !symbol.is_terminal()
            {
                self.waiting[symbol.index()].push(self.items.len());
            }
            self.items.push(item);
        }
    }
}

/// Result of recognition
struct Chart<'a> {
    args: &'a [Field],
    /// Terminal classes of each argument
    classes: Vec<u16>,
    /// Completed items `(A, i, j)`
    completed: HashSet<(Symbol, usize, usize)>,
    /// Starts `i` of the completed items `(A, i, j)`, by `(A, j)`
    starts: HashMap<(Symbol, usize), Vec<usize>>,
}

impl Chart<'_> {
    fn matches(&self, terminal: Symbol, index: usize) -> bool {
        self.classes[index] & terminal.bit() != 0
    }
}

/// Runs the recognizer over the arguments.
fn recognize(args: &[Field]) -> Result<Chart<'_>, Error> {
    let n = args.len();
    let classes: Vec<u16> = args.iter().map(classes).collect();
    let mut sets: Vec<ItemSet> = (0..=n).map(|_| ItemSet::default()).collect();
    let mut completed = HashSet::new();
    let mut starts = HashMap::<_, Vec<_>>::new();

    for rule in Rule::of(Expression) {
        sets[0].add(Item {
            rule,
            dot: 0,
            origin: 0,
        });
    }

    for k in 0..=n {
        let lookahead = classes.get(k).copied().unwrap_or(END);
        let mut predicted = [false; 4];
        let mut i = 0;
        while let Some(&item) = sets[k].items.get(i) {
            i += 1;
            match item.next_symbol() {
                // Predict
                Some(symbol) if !symbol.is_terminal() => {
                    if !std::mem::replace(&mut predicted[symbol.index()], true) {
                        for rule in Rule::of(symbol) {
                            sets[k].add(Item {
                                rule,
                                dot: 0,
                                origin: k,
                            });
                        }
                    }
                }
                // Scan
                Some(symbol) => {
                    if lookahead & symbol.bit() != 0 {
                        sets[k + 1].add(Item {
                            dot: item.dot + 1,
                            ..item
                        });
                    }
                }
                // Complete
                None => {
                    let lhs = item.rule.lhs();
                    if lhs.follow() & lookahead == 0 {
                        continue;
                    }
                    if completed.insert((lhs, item.origin, k)) {
                        starts.entry((lhs, k)).or_default().push(item.origin);
                    }
                    // Without empty rules, the origin is always before k,
                    // so the item set at the origin no longer changes.
                    let (before, after) = sets.split_at_mut(k);
                    let origin = &before[item.origin];
                    for &j in &origin.waiting[lhs.index()] {
                        let parent = origin.items[j];
                        after[0].add(Item {
                            dot: parent.dot + 1,
                            ..parent
                        });
                    }
                }
            }
        }

        if k < n && sets[k + 1].items.is_empty() {
            return Err(no_parse_error(args, &sets, k));
        }
    }

    if !completed.contains(&(Expression, 0, n)) {
        return Err(no_parse_error(args, &sets, n));
    }
    Ok(Chart {
        args,
        classes,
        completed,
        starts,
    })
}

/// Creates an error for the arguments that cannot be parsed.
///
/// `index` is the index of the first argument that cannot continue any parse,
/// or the number of arguments if the expression ends prematurely.
fn no_parse_error(args: &[Field], sets: &[ItemSet], index: usize) -> Error {
    // The recognizer has not completed the items that the argument at `index`
    // cannot follow. Complete them here to find every terminal that the
    // expression could continue with.
    let mut items = sets[index].items.clone();
    let mut seen: HashSet<Item> = items.iter().copied().collect();
    let mut i = 0;
    while let Some(&item) = items.get(i) {
        i += 1;
        if item.next_symbol().is_none() {
            let origin = &sets[item.origin];
            for &j in &origin.waiting[item.rule.lhs().index()] {
                let parent = Item {
                    dot: origin.items[j].dot + 1,
                    ..origin.items[j]
                };
                if seen.insert(parent) {
                    items.push(parent);
                }
            }
        }
    }

    let mut expects_operand = false;
    let mut unclosed_parenthesis = None;
    let mut complete_expression = false;
    for item in &items {
        match item.next_symbol() {
            // The arguments before `index` form a complete expression.
            None if item.origin == 0 && item.rule.lhs() == Expression => complete_expression = true,
            Some(Word) => expects_operand = true,
            // The innermost `(` that has no matching `)`
            Some(RightParenthesis) => {
                unclosed_parenthesis = unclosed_parenthesis.max(Some(item.origin))
            }
            _ => {}
        }
    }

    match args.get(index) {
        None if expects_operand => Error::new(ErrorCause::MissingOperand, args.last().unwrap()),
        // If the preceding arguments can be read as a complete expression, the
        // argument is extra even if another reading expects `)` here.
        Some(field) if complete_expression => Error::new(ErrorCause::UnexpectedArgument, field),
        _ if unclosed_parenthesis.is_some() => Error::new(
            ErrorCause::UnclosedParenthesis,
            &args[unclosed_parenthesis.unwrap()],
        ),
        None => Error::new(ErrorCause::MissingOperand, args.last().unwrap()),
        Some(field) => Error::new(ErrorCause::UnexpectedArgument, field),
    }
}

/// Way of deriving the arguments in a range from a nonterminal
///
/// `boundaries` has one more element than the right-hand side of the rule:
/// the i-th symbol of the right-hand side derives the arguments in
/// `boundaries[i]..boundaries[i + 1]`.
#[derive(Clone, Debug, Eq, PartialEq)]
struct Family {
    rule: Rule,
    boundaries: Vec<usize>,
}

impl Family {
    /// Returns the symbols of the right-hand side with their ranges.
    fn children(&self) -> impl DoubleEndedIterator<Item = (Symbol, usize, usize)> + '_ {
        self.rule
            .rhs()
            .iter()
            .zip(self.boundaries.windows(2))
            .map(|(&symbol, w)| (symbol, w[0], w[1]))
    }
}

/// Finds the families that derive the arguments in `start..end` from the
/// nonterminal.
fn families(chart: &Chart, symbol: Symbol, start: usize, end: usize) -> Vec<Family> {
    let mut families = Vec::new();
    let mut boundaries = Vec::new();
    for rule in Rule::of(symbol) {
        boundaries.push(end);
        find_splits(chart, rule.rhs(), start, end, &mut boundaries, &mut |b| {
            families.push(Family {
                rule,
                boundaries: b.iter().rev().copied().collect(),
            })
        });
        boundaries.pop();
    }
    families
}

/// Finds the ways to divide `start..end` among the symbols.
///
/// `suffix` holds the boundaries found so far, from the end backwards. The
/// symbols are matched from the last one, because the left-recursive rules
/// have a nonterminal at the start, whose possible ends are many in a long
/// `-a` or `-o` chain, while the nonterminal at the end has few possible
/// starts. The recursion is as deep as the number of symbols, which is at
/// most three.
fn find_splits(
    chart: &Chart,
    symbols: &[Symbol],
    start: usize,
    end: usize,
    suffix: &mut Vec<usize>,
    found: &mut dyn FnMut(&[usize]),
) {
    let mut recurse = |rest: &[Symbol], mid: usize, suffix: &mut Vec<usize>| {
        suffix.push(mid);
        find_splits(chart, rest, start, mid, suffix, found);
        suffix.pop();
    };
    match symbols {
        [] => {
            if start == end {
                found(suffix);
            }
        }
        [rest @ .., symbol] if symbol.is_terminal() => {
            if start < end && chart.matches(*symbol, end - 1) {
                recurse(rest, end - 1, suffix);
            }
        }
        // If only terminals precede the nonterminal, its start is fixed.
        // Iterating the possible starts instead would make a long `! ! ...`
        // quadratic.
        [rest @ .., symbol] if rest.iter().all(|s| s.is_terminal()) => {
            let mid = start + rest.len();
            if mid < end && chart.completed.contains(&(*symbol, mid, end)) {
                recurse(rest, mid, suffix);
            }
        }
        [rest @ .., symbol] => {
            for &mid in chart.starts.get(&(*symbol, end)).into_iter().flatten() {
                if start < mid {
                    recurse(rest, mid, suffix);
                }
            }
        }
    }
}

/// Node of a parse forest: a nonterminal `A` deriving the arguments in `i..j`,
/// written `(A, i, j)`
type ForestNode = (Symbol, usize, usize);

/// Parse forest of an expression that has exactly one parse
///
/// The forest maps each node to its only family.
type Forest = HashMap<ForestNode, Family>;

/// Node of a parse forest that has more than one family
struct Ambiguity {
    node: ForestNode,
    /// First two families of the node
    families: [Family; 2],
}

/// Builds the parse forest, breadth-first from the root.
///
/// Every node in the forest derives its range in at least one way, so the
/// expression is ambiguous as soon as a node has a second family. In that
/// case, this function stops and returns the node and its first two families.
fn build_forest(chart: &Chart) -> Result<Forest, Ambiguity> {
    let root = (Expression, 0, chart.args.len());
    let mut forest = Forest::new();
    let mut queue = VecDeque::from([root]);
    let mut enqueued = HashSet::from([root]);
    while let Some(node @ (symbol, start, end)) = queue.pop_front() {
        let mut families = families(chart, symbol, start, end).into_iter();
        let family = families.next().unwrap();
        if let Some(second) = families.next() {
            return Err(Ambiguity {
                node,
                families: [family, second],
            });
        }
        for child @ (symbol, _, _) in family.children() {
            if !symbol.is_terminal() && enqueued.insert(child) {
                queue.push_back(child);
            }
        }
        forest.insert(node, family);
    }
    Ok(forest)
}

/// Converts the parse forest to the expression.
///
/// A chain of `-a` or `-o`, which the grammar groups to the left, is grouped
/// to the right in the expression: `a -a b -a c` becomes `a -a ( b -a c )`.
/// Since the operators are associative and evaluated from left to right
/// either way, this does not change the result.
fn to_nodes<'a>(args: &'a [Field], forest: &Forest) -> Vec<Node<'a>> {
    // Evaluation recurses into the left-hand side of `-a` and `-o` and loops
    // over the right-hand side, so a chain grouped to the right does not
    // deepen the recursion.

    enum Task<'f> {
        Visit(ForestNode),
        /// Records the start of an operand of a chain.
        Mark,
        /// Combines the last operands of a chain with the operator.
        EmitChain(Rule, usize),
        Emit(&'f Family),
    }

    let mut nodes = Vec::new();
    let mut operand_starts = Vec::new();
    let mut tasks = vec![Task::Visit((Expression, 0, args.len()))];
    while let Some(task) = tasks.pop() {
        match task {
            Task::Visit(node) => {
                let family = &forest[&node];
                let operator = family.rule;
                if let Rule::ExpressionOrTerm | Rule::TermAndFactor = operator {
                    // Collect the operands of the chain, from the last to the
                    // first, by following the left-hand sides.
                    let mut operands = Vec::new();
                    let mut current = node;
                    while let family = &forest[&current]
                        && family.rule == operator
                    {
                        let mut children = family.children().filter(|(s, _, _)| !s.is_terminal());
                        let lhs = children.next().unwrap();
                        operands.push(children.next().unwrap());
                        current = lhs;
                    }
                    operands.push(current);

                    // In the order of execution: visit the first operand, and
                    // then mark and visit each of the others, and emit.
                    tasks.push(Task::EmitChain(operator, operands.len() - 1));
                    let (first, others) = operands.split_last().unwrap();
                    for &operand in others {
                        tasks.extend([Task::Visit(operand), Task::Mark]);
                    }
                    tasks.push(Task::Visit(*first));
                } else {
                    tasks.push(Task::Emit(family));
                    tasks.extend(
                        family
                            .children()
                            .filter(|(symbol, _, _)| !symbol.is_terminal())
                            .map(Task::Visit),
                    );
                }
            }
            Task::Mark => operand_starts.push(nodes.len()),
            Task::EmitChain(operator, count) => {
                for _ in 0..count {
                    let rhs_len = nodes.len() - operand_starts.pop().unwrap();
                    nodes.push(match operator {
                        Rule::ExpressionOrTerm => Node::Or { rhs_len },
                        _ => Node::And { rhs_len },
                    });
                }
            }
            Task::Emit(family) => {
                let b = &family.boundaries;
                match family.rule {
                    Rule::NotFactor => nodes.push(Node::Not),
                    Rule::UnaryOperatorWord => nodes.push(Node::Unary {
                        operator: unary_operator(&args[b[0]]).unwrap(),
                        operator_field: &args[b[0]],
                        operand: &args[b[1]],
                    }),
                    Rule::WordBinaryOperatorWord => nodes.push(Node::Binary {
                        lhs: &args[b[0]],
                        operator: binary_operator(&args[b[1]]).unwrap(),
                        operator_field: &args[b[1]],
                        rhs: &args[b[2]],
                    }),
                    Rule::Word => nodes.push(Node::Single(&args[b[0]])),
                    Rule::TermAsExpression
                    | Rule::FactorAsTerm
                    | Rule::PrimaryAsFactor
                    | Rule::ParenthesizedExpression => {}
                    Rule::ExpressionOrTerm | Rule::TermAndFactor => {
                        unreachable!("chains are handled in Visit")
                    }
                }
            }
        }
    }
    nodes
}

/// Returns the terminal that each argument in the range is read as when the
/// range is derived with the family.
///
/// Where a nonterminal in the family derives its range in more than one way,
/// the first way is chosen.
fn roles(chart: &Chart, family: &Family) -> Vec<Symbol> {
    let start = family.boundaries[0];
    let end = *family.boundaries.last().unwrap();
    let mut roles = vec![Word; end - start];
    let mut stack: Vec<_> = family.children().collect();
    while let Some((symbol, i, j)) = stack.pop() {
        if symbol.is_terminal() {
            roles[i - start] = symbol;
        } else {
            let family = families(chart, symbol, i, j).swap_remove(0);
            stack.extend(family.children());
        }
    }
    roles
}

/// Writes the arguments quoted and separated by spaces.
fn write_args(out: &mut String, args: &[Field]) {
    for (i, arg) in args.iter().enumerate() {
        if i > 0 {
            out.push(' ');
        }
        write!(out, "{}", quoted(&arg.value)).unwrap();
    }
}

/// Writes the arguments in the range derived with the family, enclosing
/// in parentheses each nonterminal of the family that derives more than one
/// argument.
///
/// `roles` are the roles of the arguments in the range, as returned by
/// [`roles`]. Operands are quoted, so that an operand `(` is distinguished from
/// a parenthesis for grouping, but operators are not.
fn reading(chart: &Chart, family: &Family, roles: &[Symbol]) -> String {
    let start = family.boundaries[0];
    let write = |out: &mut String, i: usize, j: usize| {
        for k in i..j {
            if k > i {
                out.push(' ');
            }
            let value = &chart.args[k].value;
            match roles[k - start] {
                Word => write!(out, "{}", quoted(value)).unwrap(),
                _ => out.push_str(value),
            }
        }
    };

    // A unit rule adds no grouping, so look into the rule below it.
    let mut family = family.clone();
    while let [(symbol, i, j)] = family.children().collect::<Vec<_>>()[..]
        && !symbol.is_terminal()
    {
        family = families(chart, symbol, i, j).swap_remove(0);
    }

    let mut out = String::new();
    for (symbol, i, j) in family.children() {
        if !out.is_empty() {
            out.push(' ');
        }
        if symbol.is_terminal() || j - i == 1 {
            write(&mut out, i, j);
        } else {
            out.push_str("( ");
            write(&mut out, i, j);
            out.push_str(" )");
        }
    }
    out
}

/// Creates an error for an ambiguous expression.
///
/// The error points to the first argument whose role differs between the two
/// families of the node.
fn ambiguity_error(chart: &Chart, ambiguity: &Ambiguity) -> Error {
    let (_, start, end) = ambiguity.node;
    let families = &ambiguity.families;
    let roles = [roles(chart, &families[0]), roles(chart, &families[1])];
    let offset = roles[0]
        .iter()
        .zip(&roles[1])
        .position(|(a, b)| a != b)
        .unwrap_or(0);
    let mut subexpression = String::new();
    write_args(&mut subexpression, &chart.args[start..end]);
    let cause = ErrorCause::AmbiguousExpression(Box::new(AmbiguousExpression {
        roles: [role(roles[0][offset]), role(roles[1][offset])],
        subexpression,
        readings: [
            reading(chart, &families[0], &roles[0]),
            reading(chart, &families[1], &roles[1]),
        ],
    }));
    Error::new(cause, &chart.args[start + offset])
}

/// Converts a terminal to the role of an argument.
fn role(terminal: Symbol) -> crate::test::Role {
    use crate::test::Role;
    match terminal {
        Word => Role::Operand,
        Or => Role::Or,
        And => Role::And,
        Not => Role::Not,
        LeftParenthesis => Role::OpeningParenthesis,
        RightParenthesis => Role::ClosingParenthesis,
        UnaryOperator => Role::UnaryOperator,
        BinaryOperator => Role::BinaryOperator,
        Primary | Factor | Term | Expression => unreachable!("{terminal:?} is not a terminal"),
    }
}

/// Parses the arguments with the general grammar.
///
/// Returns an error if the arguments have no parse or more than one parse.
pub fn parse(args: &[Field]) -> Result<Vec<Node<'_>>, Error> {
    let chart = recognize(args)?;
    match build_forest(&chart) {
        Ok(forest) => Ok(to_nodes(args, &forest)),
        Err(ambiguity) => Err(ambiguity_error(&chart, &ambiguity)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test::Role;
    use yash_env::test_op::{
        BinaryOperator, NonIntegerBinaryOperator, StringBinaryOperator, StringUnaryOperator,
        UnaryOperator,
    };

    #[test]
    fn and_binds_tighter_than_or() {
        let args = Field::dummies(["a", "-o", "b", "-a", ""]);
        let nodes = parse(&args).unwrap();
        assert_eq!(
            nodes,
            [
                Node::Single(&args[0]),
                Node::Single(&args[2]),
                Node::Single(&args[4]),
                Node::And { rhs_len: 1 },
                Node::Or { rhs_len: 3 },
            ]
        );
    }

    #[test]
    fn and_chain_is_grouped_to_the_right() {
        let args = Field::dummies(["a", "-a", "b", "-a", "c"]);
        let nodes = parse(&args).unwrap();
        assert_eq!(
            nodes,
            [
                Node::Single(&args[0]),
                Node::Single(&args[2]),
                Node::Single(&args[4]),
                Node::And { rhs_len: 1 },
                Node::And { rhs_len: 3 },
            ]
        );
    }

    #[test]
    fn or_chain_of_and_chains_is_grouped_to_the_right() {
        let args = Field::dummies(["a", "-a", "b", "-o", "c", "-o", "d", "-a", "e"]);
        let nodes = parse(&args).unwrap();
        assert_eq!(
            nodes,
            [
                Node::Single(&args[0]),
                Node::Single(&args[2]),
                Node::And { rhs_len: 1 },
                Node::Single(&args[4]),
                Node::Single(&args[6]),
                Node::Single(&args[8]),
                Node::And { rhs_len: 1 },
                Node::Or { rhs_len: 3 },
                Node::Or { rhs_len: 5 },
            ]
        );
    }

    #[test]
    fn negation_binds_tighter_than_and() {
        let args = Field::dummies(["!", "", "-a", "!", ""]);
        let nodes = parse(&args).unwrap();
        assert_eq!(
            nodes,
            [
                Node::Single(&args[1]),
                Node::Not,
                Node::Single(&args[4]),
                Node::Not,
                Node::And { rhs_len: 2 },
            ]
        );
    }

    #[test]
    fn negation_followed_by_binary_operator_is_operand() {
        let args = Field::dummies(["!", "=", "!", "-a", "x"]);
        let nodes = parse(&args).unwrap();
        assert_eq!(
            nodes,
            [
                Node::Binary {
                    lhs: &args[0],
                    operator: BinaryOperator::Other(NonIntegerBinaryOperator::String(
                        StringBinaryOperator::Equal
                    )),
                    operator_field: &args[1],
                    rhs: &args[2],
                },
                Node::Single(&args[4]),
                Node::And { rhs_len: 1 },
            ]
        );
    }

    #[test]
    fn unary_and_binary_primaries() {
        let args = Field::dummies(["-z", "x", "-o", "a", "!=", "b"]);
        let nodes = parse(&args).unwrap();
        assert_eq!(
            nodes,
            [
                Node::Unary {
                    operator: UnaryOperator::String(StringUnaryOperator::Empty),
                    operator_field: &args[0],
                    operand: &args[1],
                },
                Node::Binary {
                    lhs: &args[3],
                    operator: BinaryOperator::Other(NonIntegerBinaryOperator::String(
                        StringBinaryOperator::NotEqual
                    )),
                    operator_field: &args[4],
                    rhs: &args[5],
                },
                Node::Or { rhs_len: 1 },
            ]
        );
    }

    #[test]
    fn nested_parentheses() {
        let args = Field::dummies(["(", "(", "a", ")", "-o", "b", ")"]);
        let nodes = parse(&args).unwrap();
        assert_eq!(
            nodes,
            [
                Node::Single(&args[2]),
                Node::Single(&args[5]),
                Node::Or { rhs_len: 1 },
            ]
        );
    }

    #[test]
    fn operator_as_operand_in_only_parse() {
        let args = Field::dummies(["(", "-n", ")", "-a", "!"]);
        let nodes = parse(&args).unwrap();
        assert_eq!(
            nodes,
            [
                Node::Single(&args[1]),
                Node::Single(&args[4]),
                Node::And { rhs_len: 1 },
            ]
        );
    }

    #[test]
    fn argument_after_complete_expression() {
        let args = Field::dummies(["!", "", "-a", "", "x"]);
        let error = parse(&args).unwrap_err();
        assert_eq!(error.cause, ErrorCause::UnexpectedArgument);
        assert_eq!(error.location, args[4].origin);
    }

    #[test]
    fn unclosed_parenthesis_before_unexpected_argument() {
        let args = Field::dummies(["(", "a", "-o", "b", "c"]);
        let error = parse(&args).unwrap_err();
        assert_eq!(error.cause, ErrorCause::UnclosedParenthesis);
        assert_eq!(error.location, args[0].origin);
    }

    #[test]
    fn unexpected_argument_after_complete_expression() {
        // `( -n ) -a x` is complete, though `-n` could also take `)` as its
        // operand and leave `(` unclosed.
        let args = Field::dummies(["(", "-n", ")", "-a", "x", "junk"]);
        let error = parse(&args).unwrap_err();
        assert_eq!(error.cause, ErrorCause::UnexpectedArgument);
        assert_eq!(error.location, args[5].origin);
    }

    #[test]
    fn unclosed_parenthesis_at_end() {
        let args = Field::dummies(["(", "a", "-a", "b", "-o", "c"]);
        let error = parse(&args).unwrap_err();
        assert_eq!(error.cause, ErrorCause::UnclosedParenthesis);
        assert_eq!(error.location, args[0].origin);
    }

    #[test]
    fn closed_parenthesis_is_not_reported_as_unclosed() {
        let args = Field::dummies(["(", "(", "a", ")", "b", "c"]);
        let error = parse(&args).unwrap_err();
        assert_eq!(error.cause, ErrorCause::UnclosedParenthesis);
        assert_eq!(error.location, args[0].origin);
    }

    #[test]
    fn missing_operand() {
        let args = Field::dummies(["a", "-a", "b", "-o", "x", "="]);
        let error = parse(&args).unwrap_err();
        assert_eq!(error.cause, ErrorCause::MissingOperand);
        assert_eq!(error.location, args[5].origin);
    }

    #[test]
    fn ambiguous_expression() {
        let args = Field::dummies(["-n", "-a", "-o", "x"]);
        let error = parse(&args).unwrap_err();
        assert_eq!(
            error.cause,
            ErrorCause::AmbiguousExpression(Box::new(AmbiguousExpression {
                roles: [Role::UnaryOperator, Role::Operand],
                subexpression: "-n -a -o x".to_string(),
                readings: ["( -n -a ) -o x".to_string(), "-n -a ( -o x )".to_string()],
            }))
        );
        assert_eq!(error.location, args[0].origin);
    }

    #[test]
    fn ambiguous_subexpression() {
        let args = Field::dummies(["x", "-a", "(", "=", ")", "-o", "y"]);
        let error = parse(&args).unwrap_err();
        assert_eq!(
            error.cause,
            ErrorCause::AmbiguousExpression(Box::new(AmbiguousExpression {
                roles: [Role::OpeningParenthesis, Role::Operand],
                subexpression: "'(' '=' ')'".to_string(),
                readings: ["( '=' )".to_string(), "'(' = ')'".to_string()],
            }))
        );
        assert_eq!(error.location, args[2].origin);
    }
}
