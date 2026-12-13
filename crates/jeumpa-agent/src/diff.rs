//! Unified diff untuk review manusia.
//!
//! Diff ini untuk dibaca, bukan untuk dipakai `patch`: penerapan memakai
//! rencana dan hash dasar, bukan teks diff. Baris tanpa akhir baris baru
//! tidak diberi penanda `\ No newline at end of file`.

const CONTEXT: usize = 3;
const MAX_DIFF_LINES: usize = 1_000;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    Equal,
    Delete,
    Insert,
}

struct Step {
    kind: Kind,
    text: String,
}

fn split_lines(text: &str) -> Vec<&str> {
    if text.is_empty() {
        return Vec::new();
    }
    let mut lines: Vec<&str> = text.split('\n').collect();
    if lines.last() == Some(&"") {
        lines.pop();
    }
    lines
}

fn script(old: &[&str], new: &[&str]) -> Vec<Step> {
    let mut steps = Vec::new();
    // LCS kuadratik; berkas yang lebih besar diganti utuh supaya biaya tetap
    // terbatas. Batas ukuran berkas di sandbox jauh di bawah batas ini.
    if old.len() > MAX_DIFF_LINES || new.len() > MAX_DIFF_LINES {
        for line in old {
            steps.push(Step {
                kind: Kind::Delete,
                text: (*line).to_string(),
            });
        }
        for line in new {
            steps.push(Step {
                kind: Kind::Insert,
                text: (*line).to_string(),
            });
        }
        return steps;
    }

    let rows = old.len();
    let cols = new.len();
    let mut table = vec![vec![0u32; cols + 1]; rows + 1];
    for i in (0..rows).rev() {
        for j in (0..cols).rev() {
            table[i][j] = if old[i] == new[j] {
                table[i + 1][j + 1] + 1
            } else {
                table[i + 1][j].max(table[i][j + 1])
            };
        }
    }

    let (mut i, mut j) = (0, 0);
    while i < rows && j < cols {
        if old[i] == new[j] {
            steps.push(Step {
                kind: Kind::Equal,
                text: old[i].to_string(),
            });
            i += 1;
            j += 1;
        } else if table[i + 1][j] >= table[i][j + 1] {
            steps.push(Step {
                kind: Kind::Delete,
                text: old[i].to_string(),
            });
            i += 1;
        } else {
            steps.push(Step {
                kind: Kind::Insert,
                text: new[j].to_string(),
            });
            j += 1;
        }
    }
    while i < rows {
        steps.push(Step {
            kind: Kind::Delete,
            text: old[i].to_string(),
        });
        i += 1;
    }
    while j < cols {
        steps.push(Step {
            kind: Kind::Insert,
            text: new[j].to_string(),
        });
        j += 1;
    }
    steps
}

/// Menghasilkan unified diff `path`, atau string kosong bila isinya sama.
pub fn unified_diff(path: &str, old: &str, new: &str) -> String {
    let old_lines = split_lines(old);
    let new_lines = split_lines(new);
    if old_lines == new_lines {
        return String::new();
    }
    let steps = script(&old_lines, &new_lines);

    let mut positions = Vec::with_capacity(steps.len());
    let (mut old_line, mut new_line) = (1usize, 1usize);
    for step in &steps {
        positions.push((old_line, new_line));
        match step.kind {
            Kind::Equal => {
                old_line += 1;
                new_line += 1;
            }
            Kind::Delete => old_line += 1,
            Kind::Insert => new_line += 1,
        }
    }

    let mut output = String::new();
    output.push_str("--- a/");
    output.push_str(path);
    output.push('\n');
    output.push_str("+++ b/");
    output.push_str(path);
    output.push('\n');

    for (start, end) in hunks(&steps) {
        let old_count = steps[start..end]
            .iter()
            .filter(|step| step.kind != Kind::Insert)
            .count();
        let new_count = steps[start..end]
            .iter()
            .filter(|step| step.kind != Kind::Delete)
            .count();
        let (old_start, new_start) = positions[start];
        let old_start = if old_count == 0 {
            old_start.saturating_sub(1)
        } else {
            old_start
        };
        let new_start = if new_count == 0 {
            new_start.saturating_sub(1)
        } else {
            new_start
        };
        output.push_str("@@ -");
        output.push_str(&format!("{old_start},{old_count}"));
        output.push_str(" +");
        output.push_str(&format!("{new_start},{new_count}"));
        output.push_str(" @@\n");
        for step in &steps[start..end] {
            output.push(match step.kind {
                Kind::Equal => ' ',
                Kind::Delete => '-',
                Kind::Insert => '+',
            });
            output.push_str(&step.text);
            output.push('\n');
        }
    }
    output
}

fn hunks(steps: &[Step]) -> Vec<(usize, usize)> {
    let mut hunks = Vec::new();
    let mut index = 0;
    while index < steps.len() {
        if steps[index].kind == Kind::Equal {
            index += 1;
            continue;
        }
        let mut start = index;
        let mut back = 0;
        while start > 0 && steps[start - 1].kind == Kind::Equal && back < CONTEXT {
            start -= 1;
            back += 1;
        }
        let mut end = index;
        loop {
            while end < steps.len() && steps[end].kind != Kind::Equal {
                end += 1;
            }
            let mut gap = end;
            while gap < steps.len() && steps[gap].kind == Kind::Equal {
                gap += 1;
            }
            if gap == steps.len() {
                end = (end + CONTEXT).min(steps.len());
                break;
            }
            if gap - end > 2 * CONTEXT {
                end = (end + CONTEXT).min(steps.len());
                break;
            }
            end = gap;
        }
        hunks.push((start, end));
        index = end;
    }
    hunks
}

#[cfg(test)]
mod tests {
    use super::unified_diff;

    #[test]
    fn equal_text_has_no_diff() {
        assert_eq!(unified_diff("a.txt", "one\ntwo\n", "one\ntwo\n"), "");
        assert_eq!(unified_diff("empty.txt", "", ""), "");
    }

    #[test]
    fn replacement_shows_both_sides() {
        let diff = unified_diff("notes.md", "one\ntwo\nthree\n", "one\nTWO\nthree\n");
        assert!(diff.starts_with("--- a/notes.md\n+++ b/notes.md\n"));
        assert!(diff.contains("-two\n"));
        assert!(diff.contains("+TWO\n"));
        assert!(diff.contains(" one\n"));
        assert!(diff.contains(" three\n"));
    }

    #[test]
    fn new_file_starts_at_line_zero() {
        let diff = unified_diff("new.md", "", "hello\n");
        assert!(diff.contains("@@ -0,0 +1,1 @@\n"));
        assert!(diff.contains("+hello\n"));
    }

    #[test]
    fn removed_file_counts_old_lines() {
        let diff = unified_diff("old.md", "a\nb\n", "");
        assert!(diff.contains("@@ -1,2 +0,0 @@\n"));
        assert!(diff.contains("-a\n"));
    }

    #[test]
    fn distant_changes_make_two_hunks() {
        let old: String = (0..30).map(|n| format!("line {n}\n")).collect();
        let new = old
            .replace("line 1\n", "LINE 1\n")
            .replace("line 28\n", "LINE 28\n");
        let diff = unified_diff("long.md", &old, &new);
        assert_eq!(diff.matches("@@ -").count(), 2);
        assert!(diff.contains("-line 1\n"));
        assert!(diff.contains("+LINE 28\n"));
    }
}
