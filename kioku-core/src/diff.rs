/// Compute a single-splice diff between two char sequences: the result
/// is "at `start`, delete `del_count` chars, then insert `inserted`".
/// Not minimal like Myers, but deterministic, trivially portable to
/// Kotlin, and good enough for editor-style whole-body replacement.
pub fn splice(old: &[char], new: &[char]) -> (usize, usize, Vec<char>) {
    let mut prefix = 0;
    while prefix < old.len() && prefix < new.len() && old[prefix] == new[prefix] {
        prefix += 1;
    }
    let mut suffix = 0;
    while suffix < old.len() - prefix
        && suffix < new.len() - prefix
        && old[old.len() - 1 - suffix] == new[new.len() - 1 - suffix]
    {
        suffix += 1;
    }
    (
        prefix,
        old.len() - prefix - suffix,
        new[prefix..new.len() - suffix].to_vec(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chars(s: &str) -> Vec<char> {
        s.chars().collect()
    }

    #[test]
    fn no_change() {
        assert_eq!(splice(&chars("abc"), &chars("abc")), (3, 0, vec![]));
    }

    #[test]
    fn append() {
        assert_eq!(splice(&chars("ab"), &chars("abc")), (2, 0, vec!['c']));
    }

    #[test]
    fn delete_middle() {
        assert_eq!(splice(&chars("abc"), &chars("ac")), (1, 1, vec![]));
    }

    #[test]
    fn replace_middle() {
        assert_eq!(splice(&chars("axc"), &chars("ayc")), (1, 1, vec!['y']));
    }

    #[test]
    fn empty_to_text() {
        assert_eq!(splice(&[], &chars("hi")), (0, 0, vec!['h', 'i']));
    }

    #[test]
    fn repeated_chars_dont_double_count() {
        // "aaa" -> "aa": prefix would eat all of new; suffix must not
        // overlap it.
        assert_eq!(splice(&chars("aaa"), &chars("aa")), (2, 1, vec![]));
    }
}
