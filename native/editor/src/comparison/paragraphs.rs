//! A line-numbered paragraph diff for Markdown documents. Match ordered
//! occurrences with a longest increasing subsequence, keeping memory linear.
use serde_json::{json, Value};
use std::collections::{HashMap, VecDeque};

#[derive(Clone, Copy)]
struct Block<'a> {
    line: usize,
    body: &'a str,
}

fn split(source: &str) -> Vec<Block<'_>> {
    let mut blocks = Vec::new();
    let mut start = 0;
    let mut offset = 0;
    let mut line = 1;
    let mut fence = None;
    let mut front = source.starts_with("---\n");
    for (idx, raw) in source.split_inclusive('\n').enumerate() {
        let trimmed = raw.trim();
        let mut end = false;
        if front {
            if idx > 0 && trimmed == "---" {
                end = true;
                front = false;
            }
        } else if let Some((marker, width)) = fence {
            if trimmed.len() >= width && trimmed.chars().all(|c| c == marker) {
                end = true;
                fence = None;
            }
        } else if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            let marker = trimmed.chars().next().unwrap();
            fence = Some((marker, trimmed.chars().take_while(|&c| c == marker).count()));
        } else {
            end = trimmed.is_empty();
        }
        offset += raw.len();
        if end {
            let body = source[start..offset].trim_end_matches('\n');
            if !body.trim().is_empty() {
                blocks.push(Block { line, body });
            }
            line = idx + 2;
            start = offset;
        }
    }
    if start < source.len() {
        let body = source[start..].trim_end_matches('\n');
        if !body.trim().is_empty() {
            blocks.push(Block { line, body });
        }
    }
    blocks
}

fn matches(old: &[Block<'_>], new: &[Block<'_>]) -> Vec<(usize, usize)> {
    let mut positions = HashMap::<&str, VecDeque<usize>>::new();
    for (i, block) in old.iter().enumerate() {
        positions.entry(block.body).or_default().push_back(i);
    }
    let mut tails: Vec<usize> = Vec::new();
    let mut previous = vec![None; new.len()];
    for (index, block) in new.iter().enumerate() {
        if let Some(i) = positions.get_mut(block.body).and_then(VecDeque::pop_front) {
            let k = tails.partition_point(|&j| previous[j].map(|(p, _)| p < i).unwrap_or(false));
            previous[index] = Some((i, k.checked_sub(1).map(|n| tails[n])));
            if k == tails.len() {
                tails.push(index);
            } else {
                tails[k] = index;
            }
        }
    }
    let mut matched = Vec::new();
    let mut at = tails.last().copied();
    while let Some(j) = at {
        let (i, prev) = previous[j].unwrap();
        matched.push((i, j));
        at = prev;
    }
    matched.reverse();
    matched
}

pub(super) fn diff(before: &str, after: &str) -> Vec<Value> {
    let (old, new) = (split(before), split(after));
    let mut answer = vec![];
    let (mut a, mut b) = (0, 0);
    for (i, j) in matches(&old, &new)
        .into_iter()
        .chain([(old.len(), new.len())])
    {
        for n in 0..(i - a).max(j - b) {
            let first = old[a..i].get(n);
            let second = new[b..j].get(n);
            answer.push(json!({
                "before":first.map(|p|p.body),"beforeLine":first.map(|p|p.line),
                "after":second.map(|p|p.body),"afterLine":second.map(|p|p.line)
            }));
        }
        (a, b) = (i + 1, j + 1);
    }
    answer
}

#[test]
fn changes_do_not_repeat_neighbors_or_split_code_blocks() {
    let a = "Intro\n\nold\n\nsame\n\n```cs\nvar a=1;\n\nb\n```\n\nsame\n\nlast";
    let b = a
        .replace("old", "new")
        .replace("a=1", "a=2")
        .replace("\n\nlast", "");
    let result = diff(a, &b);
    assert_eq!(result.len(), 3);
    assert_eq!(result[0]["after"], "new");
    assert_eq!(result[1]["beforeLine"], 7);
    assert_eq!(result[1]["after"], "```cs\nvar a=2;\n\nb\n```");
    assert_eq!(result[2]["before"], "last");
    assert!(result[2]["after"].is_null());
    assert!(diff(a, a).is_empty());
}
