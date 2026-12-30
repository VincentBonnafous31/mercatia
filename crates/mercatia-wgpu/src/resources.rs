//! Planning for bounded object uploads across display frames.
use mercatia_core::{
    error::{Error, Result},
    prepared::BatchId,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UploadProgress {
    /// Bytes of buffer data scheduled by the current call.
    pub bytes: u64,
    /// Batch changes waiting for a future frame.
    pub pending_batches: usize,
}

#[derive(Clone, Copy)]
pub(crate) struct Change {
    pub(crate) id: BatchId,
    pub(crate) before: u64,
    pub(crate) after: u64,
}

pub(crate) fn plan(
    mut changes: Vec<Change>,
    resident: u64,
    budget: u64,
    transfer_limit: u64,
) -> Result<(Vec<BatchId>, u64)> {
    let target = changes.iter().fold(i128::from(resident), |total, change| {
        total - i128::from(change.before) + i128::from(change.after)
    });
    if target > i128::from(budget) || changes.iter().any(|change| change.after > transfer_limit) {
        return Err(Error::BudgetExceeded);
    }
    // Free resources and apply shrinking replacements before growing batches.
    changes.sort_unstable_by_key(|change| {
        (change.after != 0, change.after > change.before, change.id)
    });
    let (mut allocated, mut bytes) = (resident, 0);
    let mut selected = Vec::new();
    for change in changes {
        let next = allocated - change.before + change.after;
        if next <= budget && change.after <= transfer_limit - bytes {
            allocated = next;
            bytes += change.after;
            selected.push(change.id);
        }
    }
    Ok((selected, bytes))
}

#[cfg(test)]
mod tests {
    use super::*;
    use mercatia_core::scene::LayerId;

    fn change(x: u32, before: u64, after: u64) -> Change {
        Change {
            id: BatchId {
                level: 2,
                x,
                y: 0,
                layer: LayerId(0),
            },
            before,
            after,
        }
    }

    #[test]
    fn releases_before_growing_and_spreads_transfers() {
        let remove = change(2, 40, 0);
        let shrink = change(3, 60, 20);
        let insert = change(1, 0, 60);
        let (first, bytes) = plan(vec![insert, remove, shrink], 100, 100, 60).unwrap();
        assert_eq!(first, [remove.id, shrink.id]);
        assert_eq!(bytes, 20);
        assert_eq!(
            plan(vec![insert], 20, 100, 60).unwrap(),
            (vec![insert.id], 60)
        );
        assert!(plan(vec![insert], 20, 100, 59).is_err());
        assert!(plan(vec![insert], 20, 79, 60).is_err());
    }
}
