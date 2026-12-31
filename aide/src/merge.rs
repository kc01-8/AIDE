//! Merges documents line by line. Git calls it a conflict when two sides change lines next to each
//! other or add something in the same place, which is what several agents do to a changelog, a
//! roadmap and a module map. Here only two different changes of the same line are one.

pub const FLAG: &str = "--merge-docs";

/// Merges the changes in `theirs` into the file `ours`. False, with nothing written, on a conflict.
pub fn files(base: &str, ours: &str, theirs: &str) -> bool {
    let read = |file| std::fs::read_to_string(file).ok();
    let merged = (|| merge(&read(base)?, &read(ours)?, &read(theirs)?))();
    merged.is_some_and(|text| std::fs::write(ours, text).is_ok())
}

/// What one side did to the lines of the base.
struct Side<'a> {
    /// What it added before each line, and at the end.
    added: Vec<Vec<&'a str>>,
    /// What became of each line. None if it is gone.
    lines: Vec<Option<&'a str>>,
}

/// Beyond this, comparing takes too long.
const MOST: usize = 30_000_000;

impl<'a> Side<'a> {
    fn new(base: &[&'a str], new: &[&'a str]) -> Option<Self> {
        let mut side = Self { added: vec![Vec::new(); base.len() + 1], lines: base.iter().map(|l| Some(*l)).collect() };
        let start = base.iter().zip(new).take_while(|(a, b)| a == b).count();
        let end = base[start..].iter().rev().zip(new[start..].iter().rev()).take_while(|(a, b)| a == b).count();
        let (old, new) = (&base[start..base.len() - end], &new[start..new.len() - end]);
        if old.len() * new.len() > MOST {
            return None;
        }
        // The longest run of lines both have, counted from the end.
        let wide = new.len() + 1;
        let mut same = vec![0u32; (old.len() + 1) * wide];
        for i in (0..old.len()).rev() {
            for j in (0..new.len()).rev() {
                same[i * wide + j] = match old[i] == new[j] {
                    true => same[(i + 1) * wide + j + 1] + 1,
                    false => same[(i + 1) * wide + j].max(same[i * wide + j + 1]),
                };
            }
        }
        let (mut i, mut j) = (0, 0);
        while i < old.len() || j < new.len() {
            let (from, first) = (i, j);
            while (i < old.len() || j < new.len()) && !(i < old.len() && j < new.len() && old[i] == new[j]) {
                if j == new.len() || i < old.len() && same[(i + 1) * wide + j] >= same[i * wide + j + 1] {
                    i += 1;
                } else {
                    j += 1;
                }
            }
            // Changed lines pair up in order. What is over was added, or is gone.
            let (gone, come) = (i - from, &new[first..j]);
            for k in 0..gone {
                side.lines[start + from + k] = come.get(k).copied();
            }
            side.added[start + i].extend(come.iter().skip(gone));
            while i < old.len() && j < new.len() && old[i] == new[j] {
                (i, j) = (i + 1, j + 1);
            }
        }
        Some(side)
    }
}

/// None if both changed the same line in different ways.
fn merge(base: &str, ours: &str, theirs: &str) -> Option<String> {
    let lines = |text| str::split_inclusive(text, '\n').collect::<Vec<_>>();
    let base = lines(base);
    let (ours, theirs) = (Side::new(&base, &lines(ours))?, Side::new(&base, &lines(theirs))?);
    let mut all = Vec::new();
    for i in 0..=base.len() {
        // What comes in now is newer, and changelogs begin with the newest.
        all.extend(&theirs.added[i]);
        if ours.added[i] != theirs.added[i] {
            all.extend(&ours.added[i]);
        }
        let Some(old) = base.get(i) else { break };
        let (a, b) = (ours.lines[i], theirs.lines[i]);
        let line = match (a == Some(*old), b == Some(*old)) {
            (true, _) => b,
            (_, true) => a,
            _ if a == b => a,
            _ => return None,
        };
        all.extend(line);
    }
    // A last line without an end may have got others behind it.
    let last = all.len().saturating_sub(1);
    let end = |(i, l): (usize, &str)| if i < last && !l.ends_with('\n') { format!("{l}\n") } else { l.to_owned() };
    Some(all.into_iter().enumerate().map(end).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_new_entries_in_one_place_are_both_kept() {
        let base = "# Log\n\n---\n\n## Old\n- x\n";
        let with = |name: &str| base.replace("## Old", &format!("## {name}\n- did {name}\n\n## Old"));
        let merged = merge(base, &with("Alpha"), &with("Bravo")).unwrap();
        assert_eq!(merged, "# Log\n\n---\n\n## Bravo\n- did Bravo\n\n## Alpha\n- did Alpha\n\n## Old\n- x\n");
        // And a third on top of those.
        let all = merge(base, &merged, &with("Charlie")).unwrap();
        assert!(["Alpha", "Bravo", "Charlie", "Old"].iter().all(|n| all.matches(&format!("## {n}\n")).count() == 1), "{all}");
    }

    #[test]
    fn neighbouring_rows_can_change_at_the_same_time() {
        let base = "| a | todo |\n| b | todo |\n| c | todo |\n";
        let ours = "| a | doing |\n| b | todo |\n| new | todo |\n| c | todo |\n";
        let theirs = "| a | todo |\n| b | done |\n";
        assert_eq!(merge(base, ours, theirs).unwrap(), "| a | doing |\n| b | done |\n| new | todo |\n");
        assert_eq!(merge(base, base, theirs).unwrap(), theirs);
        assert_eq!(merge(base, ours, base).unwrap(), ours);
        assert_eq!(merge(base, ours, ours).unwrap(), ours);
    }

    #[test]
    fn one_line_changed_in_two_ways_is_a_conflict() {
        assert_eq!(merge("a\nb\n", "a\nx\n", "a\ny\n"), None);
        assert_eq!(merge("a\nb\n", "a\n", "a\ny\n"), None, "gone here, changed there");
        assert_eq!(merge("a", "a\nb", "a\nc").unwrap(), "a\nc\nb");
    }
}
