use trsh_diag::Diagnostics;

#[test]
fn ids_name_what_was_emitted() {
    let mut diagnostics = Diagnostics::new();
    let first = diagnostics.emit("first");
    let second = diagnostics.emit("second");
    assert_ne!(first, second);
    assert_eq!(*diagnostics.get(first), "first");
    *diagnostics.get_mut(second) = "changed";
    assert_eq!(*diagnostics.get(second), "changed");
    assert_eq!(first.guaranteed(), second.guaranteed());
}

#[test]
fn sorting_renumbers_ids_and_keeps_ties_in_order() {
    let mut diagnostics = Diagnostics::new();
    let ids: Vec<_> = [(3, 'a'), (1, 'b'), (3, 'c'), (2, 'd')]
        .into_iter()
        .map(|diagnostic| diagnostics.emit(diagnostic))
        .collect();
    let sorted = diagnostics.into_sorted_by_key(|&(key, _)| key);
    assert_eq!(sorted.diagnostics, [(1, 'b'), (2, 'd'), (3, 'a'), (3, 'c')]);
    let names: Vec<char> = ids
        .iter()
        .map(|&id| sorted.diagnostics[sorted.renumber(id).index()].1)
        .collect();
    assert_eq!(names, ['a', 'b', 'c', 'd']);
}
