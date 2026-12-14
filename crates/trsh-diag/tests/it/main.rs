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
    diagnostics.finish();
}

#[test]
#[should_panic = "diagnostics must be finished into the phase's result, not dropped"]
fn dropping_emitted_diagnostics_panics() {
    let mut diagnostics = Diagnostics::new();
    diagnostics.emit("lost");
}

#[test]
fn dropping_an_empty_collector_is_fine() {
    drop(Diagnostics::<&str>::new());
}

#[test]
fn finished_diagnostics_keep_their_ids_and_sort_by_key() {
    let mut diagnostics = Diagnostics::new();
    let ids: Vec<_> = [(3, 'a'), (1, 'b'), (3, 'c'), (2, 'd')]
        .into_iter()
        .map(|diagnostic| diagnostics.emit(diagnostic))
        .collect();
    let emitted = diagnostics.finish();
    let names: Vec<char> = ids.iter().map(|&id| emitted.get(id).1).collect();
    assert_eq!(names, ['a', 'b', 'c', 'd']);
    let in_order: Vec<_> = emitted
        .in_order_by_key(|&(key, _)| key)
        .into_iter()
        .map(|(id, &diagnostic)| (id.index(), diagnostic))
        .collect();
    assert_eq!(
        in_order,
        [(1, (1, 'b')), (3, (2, 'd')), (0, (3, 'a')), (2, (3, 'c'))]
    );
}
