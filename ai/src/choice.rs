//! Choosing: which of several options is worth the most, and who goes for which task.

/// What an option is worth: the figures it was given, multiplied.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rated {
    /// Its place among those there were to choose from.
    pub option: usize,
    /// In millionths: `WHOLE` for one that is given 100 all along.
    pub score: i64,
}

/// The score of an option that is given 100 percent all along.
pub const WHOLE: i64 = 1_000_000;

/// What figures come to together, each in percent, with `bonus` percent on top: one at zero, or below, leaves
/// nothing of the rest. They are multiplied, not added up, for that very reason: what cannot be done is worth
/// nothing however much it would bring.
pub fn score(figures: &[i64], bonus: i64) -> i64 {
    if figures.iter().any(|&figure| figure <= 0) {
        return 0;
    }
    // a million times finer on the way, for nothing to be lost by rounding down each time
    let mut score = i128::from(WHOLE) * 1_000_000;
    for &figure in figures {
        score = score.saturating_mul(i128::from(figure)) / 100;
    }
    score = score.saturating_mul(100 + i128::from(bonus.max(-100))) / 100;
    i64::try_from(score / 1_000_000).unwrap_or(i64::MAX)
}

/// The options worth anything, the best first: by order among those that tie.
pub fn rank(scores: impl IntoIterator<Item = i64>) -> Vec<Rated> {
    let rated = scores.into_iter().enumerate();
    let mut rated: Vec<_> = rated
        .map(|(option, score)| Rated { option, score })
        .filter(|rated| rated.score > 0)
        .collect();
    rated.sort_by_key(|rated| std::cmp::Reverse(rated.score));
    rated
}

/// What someone is for a task.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fit {
    /// How well it suits: the higher, the sooner it is taken.
    pub suits: i64,
    /// How much of what the task needs it brings.
    pub brings: i64,
}

/// Those who go for a task.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Group {
    pub members: Vec<usize>,
    /// What they bring together.
    pub brings: i64,
}

/// Hand `count` of them out to tasks by what each task `needs`, in the order of the tasks: each takes those who
/// suit it best among those left, until it has what it needs or there is no one else for it. `fit` says what
/// someone is for a task, `None` for nothing. On a tie, the first goes.
pub fn assign<E>(
    needs: &[i64],
    count: usize,
    mut fit: impl FnMut(usize, usize) -> Result<Option<Fit>, E>,
) -> Result<Vec<Group>, E> {
    let mut free: Vec<usize> = (0..count).collect();
    let mut groups = Vec::with_capacity(needs.len());
    for (task, &needed) in needs.iter().enumerate() {
        let mut group = Group::default();
        if needed <= 0 {
            groups.push(group);
            continue;
        }
        let mut fits = Vec::with_capacity(free.len());
        for &someone in &free {
            if let Some(fit) = fit(task, someone)?.filter(|fit| fit.suits > 0) {
                fits.push((someone, fit));
            }
        }
        fits.sort_by_key(|(_, fit)| std::cmp::Reverse(fit.suits));
        for (someone, fit) in fits {
            if group.brings >= needed {
                break;
            }
            group.members.push(someone);
            group.brings = group.brings.saturating_add(fit.brings);
        }
        free.retain(|someone| !group.members.contains(someone));
        groups.push(group);
    }
    Ok(groups)
}

#[cfg(test)]
mod tests {
    use super::{Fit, WHOLE, assign, rank, score};

    #[test]
    fn test_figures_multiply_and_one_at_nothing_leaves_nothing() {
        assert_eq!(score(&[], 0), WHOLE);
        assert_eq!(score(&[80, 50], 0), 400_000);
        assert_eq!(score(&[80, 50], 20), 480_000);
        assert_eq!(score(&[80, 0, 900], 50), 0);
        assert_eq!(score(&[80, -3, -5], 0), 0);
        assert!(score(&[3, 3, 3], 0) < score(&[3, 3, 4], 0));
        assert_eq!(score(&[i64::MAX; 9], 0), i64::MAX, "no further");
    }

    #[test]
    fn test_the_best_comes_first_and_the_first_on_a_tie() {
        let ranked = rank([50, 0, 90, 50, 90]);
        let order: Vec<_> = ranked.iter().map(|rated| rated.option).collect();
        assert_eq!(order, [2, 4, 0, 3]);
    }

    #[test]
    fn test_the_first_task_takes_whoever_suits_it_best_and_no_more_than_it_needs() {
        // each is as far from the tasks at 0 and 10 as it stands, and brings 4
        let stands = [1, 9, 2, 5, 30];
        let fit = |task: usize, someone: usize| -> Result<_, ()> {
            let place: i64 = [0, 10][task];
            let suits = 20 - (place - stands[someone]).abs();
            Ok(Some(Fit { suits, brings: 4 }))
        };
        let groups = assign(&[7, 100], 5, fit).unwrap();
        assert_eq!((&groups[0].members[..], groups[0].brings), (&[0, 2][..], 8));
        // the one at 30 is too far to be of any use
        assert_eq!((&groups[1].members[..], groups[1].brings), (&[1, 3][..], 8));
        let groups = assign(&[0, 4], 5, fit).unwrap();
        assert!(groups[0].members.is_empty());
        assert_eq!(groups[1].members, [1]);
    }
}
