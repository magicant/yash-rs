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

//! Earley parser
//!
//! The recognizer records every completed item `(A, i, j)`, meaning that `A`
//! derives the arguments in `i..j`. The parse forest is then built from the
//! completed items, starting from `(E, 0, n)`. The grammar has no empty
//! rules, which keeps both phases simple.
//!
//! The recognizer uses one argument of lookahead: it completes an item only if
//! the next argument can follow the nonterminal. Without the lookahead, every
//! argument is also completed as an operand, and a prefix like `! ! ! ...`
//! yields a quadratic number of completed items.

use super::*;
use std::collections::VecDeque;

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
struct Item {
    rule: usize,
    dot: usize,
    origin: usize,
}

impl Item {
    fn next_symbol(self) -> Option<Sym> {
        RULES[self.rule].rhs.get(self.dot).copied()
    }
}

#[derive(Default)]
struct ItemSet {
    items: Vec<Item>,
    set: HashSet<Item>,
    /// Items waiting for each nonterminal, by index into `items`
    waiting: HashMap<Sym, Vec<usize>>,
}

impl ItemSet {
    fn add(&mut self, item: Item) {
        if self.set.insert(item) {
            if let Some(sym) = item.next_symbol()
                && !sym.is_terminal()
            {
                self.waiting.entry(sym).or_default().push(self.items.len());
            }
            self.items.push(item);
        }
    }
}

/// Completed items
#[derive(Default)]
struct Completed {
    set: HashSet<(Sym, usize, usize)>,
    starts: HashMap<(Sym, usize), Vec<usize>>,
}

impl Completed {
    fn add(&mut self, sym: Sym, start: usize, end: usize) {
        if self.set.insert((sym, start, end)) {
            self.starts.entry((sym, end)).or_default().push(start);
        }
    }
}

pub fn parse(args: &[Field]) -> Result<Expression<'_>, ExperimentError> {
    let n = args.len();
    let completed = recognize(args)?;
    let mut sppf = Sppf::default();
    let (root, _) = sppf.node(E, 0, n);
    build_forest(args, &completed, &mut sppf, root);
    analyze(sppf, root, args)
}

fn recognize(args: &[Field]) -> Result<Completed, ExperimentError> {
    let n = args.len();
    let mut sets: Vec<ItemSet> = (0..=n).map(|_| ItemSet::default()).collect();
    let mut completed = Completed::default();
    let mut predicted = vec![HashSet::new(); n + 1];
    let follow = follow_sets();
    sets[0].add(Item {
        rule: 0,
        dot: 0,
        origin: 0,
    });

    for k in 0..=n {
        let mut i = 0;
        while i < sets[k].items.len() {
            let item = sets[k].items[i];
            i += 1;
            match item.next_symbol() {
                // Predict
                Some(sym) if !sym.is_terminal() => {
                    if predicted[k].insert(sym) {
                        for (rule, r) in RULES.iter().enumerate() {
                            if r.lhs == sym {
                                sets[k].add(Item {
                                    rule,
                                    dot: 0,
                                    origin: k,
                                });
                            }
                        }
                    }
                }
                // Scan
                Some(sym) => {
                    if k < n && matches(sym, &args[k]) {
                        sets[k + 1].add(Item {
                            dot: item.dot + 1,
                            ..item
                        });
                    }
                }
                // Complete
                None => {
                    let lhs = RULES[item.rule].lhs;
                    if !can_follow(&follow, lhs, args, k) {
                        continue;
                    }
                    completed.add(lhs, item.origin, k);
                    // Without empty rules, the origin is always before k,
                    // so the origin set no longer changes.
                    let (before, after) = sets.split_at_mut(k);
                    let origin = &before[item.origin];
                    for &j in origin.waiting.get(&lhs).into_iter().flatten() {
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
            return Err(ExperimentError::NoParse { index: k });
        }
    }

    if completed.set.contains(&(Start, 0, n)) {
        Ok(completed)
    } else {
        Err(ExperimentError::NoParse { index: n })
    }
}

/// Builds the parse forest from the completed items, breadth-first.
fn build_forest(args: &[Field], completed: &Completed, sppf: &mut Sppf, root: usize) {
    let mut queue = VecDeque::from([root]);
    let mut splits = Vec::new();
    while let Some(node) = queue.pop_front() {
        let Node {
            sym, start, end, ..
        } = sppf.nodes[node];
        for (rule, r) in RULES.iter().enumerate() {
            if r.lhs != sym {
                continue;
            }
            find_splits(
                args,
                completed,
                r.rhs,
                start,
                end,
                &mut vec![end],
                &mut splits,
            );
            for split in splits.drain(..) {
                let children = r
                    .rhs
                    .iter()
                    .zip(split.windows(2))
                    .map(|(&child_sym, w)| {
                        let (child, created) = sppf.node(child_sym, w[0], w[1]);
                        if created && !child_sym.is_terminal() {
                            queue.push_back(child);
                        }
                        child
                    })
                    .collect();
                sppf.add_family(node, rule, children);
            }
        }
    }
}

/// Finds the ways to divide `start..end` among the symbols.
///
/// The symbols are matched from the last one, because the left-recursive
/// rules have a nonterminal at the start, whose possible ends are many in a
/// long `-a` or `-o` chain, while the nonterminal at the end has few possible
/// starts. `suffix` holds the boundaries found so far, from `end` backwards.
/// Each result is the list of boundaries, from `start` to `end`.
fn find_splits(
    args: &[Field],
    completed: &Completed,
    symbols: &[Sym],
    start: usize,
    end: usize,
    suffix: &mut Vec<usize>,
    results: &mut Vec<Vec<usize>>,
) {
    match symbols {
        [] => {
            if start == end {
                results.push(suffix.iter().rev().copied().collect());
            }
        }
        [rest @ .., sym] if sym.is_terminal() => {
            if start < end && matches(*sym, &args[end - 1]) {
                suffix.push(end - 1);
                find_splits(args, completed, rest, start, end - 1, suffix, results);
                suffix.pop();
            }
        }
        [sym] => {
            if completed.set.contains(&(*sym, start, end)) {
                suffix.push(start);
                results.push(suffix.iter().rev().copied().collect());
                suffix.pop();
            }
        }
        // If only terminals precede the nonterminal, its start is fixed.
        // Iterating the possible starts instead would make a long `! ! ...`
        // quadratic.
        [rest @ .., sym] if rest.iter().all(|s| s.is_terminal()) => {
            let mid = start + rest.len();
            if mid < end && completed.set.contains(&(*sym, mid, end)) {
                suffix.push(mid);
                find_splits(args, completed, rest, start, mid, suffix, results);
                suffix.pop();
            }
        }
        [rest @ .., sym] => {
            for &mid in completed.starts.get(&(*sym, end)).into_iter().flatten() {
                if start < mid {
                    suffix.push(mid);
                    find_splits(args, completed, rest, start, mid, suffix, results);
                    suffix.pop();
                }
            }
        }
    }
}
