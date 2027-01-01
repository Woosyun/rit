use myers_diff::myers_diff;

#[test]
fn identical_sequences_have_zero_edit_distance() {
    assert_eq!(myers_diff::<i32>(vec![], vec![]), 0);
    assert_eq!(myers_diff(vec![1], vec![1]), 0);
    assert_eq!(myers_diff(vec![1, 2, 3, 4], vec![1, 2, 3, 4]), 0);
}

#[test]
fn empty_to_nonempty_and_reverse() {
    assert_eq!(myers_diff(vec![], vec![1, 2, 3]), 3);
    assert_eq!(myers_diff(vec![1, 2, 3], vec![]), 3);
}

#[test]
fn single_insertion_at_start_middle_and_end() {
    assert_eq!(myers_diff(vec![1, 2, 3], vec![0, 1, 2, 3]), 1);
    assert_eq!(myers_diff(vec![1, 3], vec![1, 2, 3]), 1);
    assert_eq!(myers_diff(vec![1, 2, 3], vec![1, 2, 3, 4]), 1);
}

#[test]
fn single_deletion_at_start_middle_and_end() {
    assert_eq!(myers_diff(vec![0, 1, 2, 3], vec![1, 2, 3]), 1);
    assert_eq!(myers_diff(vec![1, 2, 3], vec![1, 3]), 1);
    assert_eq!(myers_diff(vec![1, 2, 3, 4], vec![1, 2, 3]), 1);
}

#[test]
fn single_substitution_costs_two_edits() {
    // Myers diff only performs insertions and deletions, so replacing one item costs 2.
    assert_eq!(myers_diff(vec![1, 2, 3], vec![1, 9, 3]), 2);
}

#[test]
fn completely_disjoint_sequences_cost_sum_of_lengths() {
    assert_eq!(myers_diff(vec![1, 2, 3], vec![4, 5]), 5);
}

#[test]
fn classic_myers_paper_example() {
    // From Eugene W. Myers (1986), "An O(ND) Difference Algorithm and Its Variations":
    // A = "ABCABBA", B = "CBABAC" -> shortest edit script length is 5 (LCS length = 4).
    let a: Vec<char> = "ABCABBA".chars().collect();
    let b: Vec<char> = "CBABAC".chars().collect();
    assert_eq!(myers_diff(a, b), 5);
}

#[test]
fn works_with_text_lines_and_is_symmetric() {
    let old = vec![
        "fn main() {",
        "    let x = 1;",
        "    println!(\"{x}\");",
        "}",
    ];
    let new = vec![
        "fn main() {",
        "    let x = 2;",
        "    let y = 3;",
        "    println!(\"{x}\");",
        "}",
    ];

    // Delete `let x = 1;`, insert `let x = 2;` and `let y = 3;` -> 3 edits.
    assert_eq!(myers_diff(old.clone(), new.clone()), 3);
    assert_eq!(myers_diff(new, old), 3);
}
