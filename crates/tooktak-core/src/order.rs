//! Order computation. See `data-model.md` "순서".

use crate::model::Task;

/// The order after the largest order among unfinished tasks, or 1.
pub fn next_order<'a>(tasks: impl IntoIterator<Item = &'a Task>) -> u32 {
    tasks
        .into_iter()
        .filter(|task| !task.status.is_finished())
        .filter_map(|task| task.order)
        .max()
        .map_or(1, |largest| largest + 1)
}

/// Plans the moves needed so that `target_id` can take `wanted`.
///
/// `occupied` lists `(id, order)` of unfinished tasks. Tasks at `wanted` and the unbroken run
/// after it move back by one; the run stops at the first free order. The target's own slot
/// counts as free. Returns `(id, new_order)` sorted so that later orders are written first.
pub fn shift_plan(occupied: &[(u32, u32)], target_id: u32, wanted: u32) -> Vec<(u32, u32)> {
    let others: Vec<(u32, u32)> = occupied
        .iter()
        .copied()
        .filter(|(id, _)| *id != target_id)
        .collect();
    let mut moves = Vec::new();
    let mut slot = wanted;
    loop {
        let here: Vec<u32> = others
            .iter()
            .filter(|(_, order)| *order == slot)
            .map(|(id, _)| *id)
            .collect();
        if here.is_empty() {
            break;
        }
        moves.extend(here.into_iter().map(|id| (id, slot + 1)));
        slot += 1;
    }
    moves.sort_by(|a, b| b.1.cmp(&a.1).then(b.0.cmp(&a.0)));
    moves
}

#[cfg(test)]
#[path = "order_tests.rs"]
mod tests;
