//! Diff unifié minimal (lignes, 3 lignes de contexte), pour `--dry-run`.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Op {
    Same,
    Del,
    Ins,
}

const CONTEXT: usize = 3;

/// Diff unifié de `old` vers `new` ; chaîne vide si identiques.
pub fn unified(old: &str, new: &str, from: &str, to: &str) -> String {
    if old == new {
        return String::new();
    }
    let a: Vec<&str> = old.split_inclusive('\n').collect();
    let b: Vec<&str> = new.split_inclusive('\n').collect();
    let (n, m) = (a.len(), b.len());

    // lcs[i][j] = longueur de la plus longue sous-suite commune de a[i..], b[j..]
    let mut lcs = vec![vec![0u32; m + 1]; n + 1];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            lcs[i][j] = if a[i] == b[j] {
                lcs[i + 1][j + 1] + 1
            } else {
                lcs[i + 1][j].max(lcs[i][j + 1])
            };
        }
    }

    // Suite d'opérations, avec pour chacune la ligne concernée.
    let mut ops: Vec<(Op, &str)> = Vec::with_capacity(n + m);
    let (mut i, mut j) = (0, 0);
    while i < n || j < m {
        if i < n && j < m && a[i] == b[j] {
            ops.push((Op::Same, a[i]));
            i += 1;
            j += 1;
        } else if i < n && (j == m || lcs[i + 1][j] >= lcs[i][j + 1]) {
            // Suppressions d'abord, comme diff(1).
            ops.push((Op::Del, a[i]));
            i += 1;
        } else {
            ops.push((Op::Ins, b[j]));
            j += 1;
        }
    }

    // Plages d'opérations à afficher (changements + contexte), fusionnées.
    let mut ranges: Vec<(usize, usize)> = Vec::new();
    for (k, (op, _)) in ops.iter().enumerate() {
        if *op == Op::Same {
            continue;
        }
        let (s, e) = (k.saturating_sub(CONTEXT), (k + CONTEXT + 1).min(ops.len()));
        match ranges.last_mut() {
            Some(last) if s <= last.1 => last.1 = e,
            _ => ranges.push((s, e)),
        }
    }

    // Numéro de ligne (0-based) dans a et b avant chaque opération.
    let mut pos = Vec::with_capacity(ops.len() + 1);
    let (mut ia, mut ib) = (0usize, 0usize);
    for (op, _) in &ops {
        pos.push((ia, ib));
        match op {
            Op::Same => {
                ia += 1;
                ib += 1;
            }
            Op::Del => ia += 1,
            Op::Ins => ib += 1,
        }
    }

    let mut out = format!("--- {from}\n+++ {to}\n");
    for (s, e) in ranges {
        let slice = &ops[s..e];
        let old_count = slice.iter().filter(|(o, _)| *o != Op::Ins).count();
        let new_count = slice.iter().filter(|(o, _)| *o != Op::Del).count();
        let (pa, pb) = pos[s];
        let start = |p: usize, c: usize| if c == 0 { p } else { p + 1 };
        out.push_str(&format!(
            "@@ -{},{} +{},{} @@\n",
            start(pa, old_count),
            old_count,
            start(pb, new_count),
            new_count
        ));
        for (op, line) in slice {
            out.push(match op {
                Op::Same => ' ',
                Op::Del => '-',
                Op::Ins => '+',
            });
            out.push_str(line);
            if !line.ends_with('\n') {
                out.push_str("\n\\ No newline at end of file\n");
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identical_gives_empty_diff() {
        assert_eq!(unified("a\nb\n", "a\nb\n", "x", "y"), "");
    }

    #[test]
    fn insertion_in_middle() {
        let old = "1\n2\n3\n4\n5\n6\n7\n8\n";
        let new = "1\n2\n3\n4\nX\n5\n6\n7\n8\n";
        assert_eq!(
            unified(old, new, "a", "b"),
            "--- a\n+++ b\n@@ -2,6 +2,7 @@\n 2\n 3\n 4\n+X\n 5\n 6\n 7\n"
        );
    }

    #[test]
    fn creation_from_empty() {
        assert_eq!(
            unified("", "a\nb\n", "/dev/null", "rc.xml"),
            "--- /dev/null\n+++ rc.xml\n@@ -0,0 +1,2 @@\n+a\n+b\n"
        );
    }

    #[test]
    fn deletion_to_empty() {
        assert_eq!(
            unified("a\n", "", "x", "y"),
            "--- x\n+++ y\n@@ -1,1 +0,0 @@\n-a\n"
        );
    }

    #[test]
    fn distant_changes_make_two_hunks() {
        let old: String = (1..=20).map(|i| format!("{i}\n")).collect();
        let new: String = (1..=20)
            .map(|i| match i {
                2 => "two\n".to_string(),
                19 => "nineteen\n".to_string(),
                _ => format!("{i}\n"),
            })
            .collect();
        let d = unified(&old, &new, "a", "b");
        assert_eq!(d.matches("@@ -").count(), 2);
        assert!(d.contains("-2\n+two\n"));
        assert!(d.contains("-19\n+nineteen\n"));
    }

    #[test]
    fn missing_final_newline_is_marked() {
        let d = unified("a", "b", "x", "y");
        assert!(d.contains("-a\n\\ No newline at end of file\n"));
        assert!(d.contains("+b\n\\ No newline at end of file\n"));
    }
}
