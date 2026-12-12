use crate::{
    Error, Result,
    target::{Stash, SwitchPlan, SwitchTarget},
};

/// A switch across several targets, all of them or none.
pub(crate) struct Switch<'a> {
    targets: Vec<&'a dyn SwitchTarget>,
    plan: SwitchPlan<'a>,
}

/// A switch whose checks passed. Nothing has changed yet, so a failure up to here needs no undo.
pub(crate) struct CheckedSwitch<'a>(Switch<'a>);

impl<'a> Switch<'a> {
    pub fn new(targets: Vec<&'a dyn SwitchTarget>, plan: SwitchPlan<'a>) -> Self {
        Self { targets, plan }
    }

    pub fn check(self) -> Result<CheckedSwitch<'a>> {
        for target in &self.targets {
            target.check(&self.plan)?;
        }
        Ok(CheckedSwitch(self))
    }
}

impl CheckedSwitch<'_> {
    /// Stashes and activates every target, then runs `commit` (saving the new active account).
    /// If any of it fails, completed steps are undone in reverse order.
    pub fn run(self, commit: impl FnOnce() -> Result<()>) -> Result<()> {
        let Switch { targets, plan } = self.0;
        let mut journal = Journal {
            plan,
            steps: Vec::new(),
        };
        let outcome = targets
            .iter()
            .try_for_each(|target| {
                if target.stash(plan.from)? == Stash::Moved {
                    journal.steps.push(Step::Stashed(*target));
                }
                target.activate(&plan)?;
                journal.steps.push(Step::Activated(*target));
                Ok(())
            })
            .and_then(|()| commit());
        let Err(cause) = outcome else {
            return Ok(());
        };
        let cause = Box::new(cause);
        Err(match journal.undo() {
            Ok(()) => Error::RolledBack { cause },
            Err(undo) => Error::RollbackFailed {
                cause,
                undo: Box::new(undo),
            },
        })
    }
}

enum Step<'a> {
    Stashed(&'a dyn SwitchTarget),
    Activated(&'a dyn SwitchTarget),
}

struct Journal<'a> {
    plan: SwitchPlan<'a>,
    steps: Vec<Step<'a>>,
}

impl Journal<'_> {
    /// Keeps going after a failed step so as much as possible is restored; reports the first
    /// failure, named after its target.
    fn undo(self) -> Result<()> {
        let mut first_failure = None;
        for step in self.steps.into_iter().rev() {
            let (target, outcome) = match step {
                Step::Activated(target) => (target, target.stash(self.plan.to).map(|_| ())),
                Step::Stashed(target) => (target, target.activate(&self.plan.reversed())),
            };
            if let Err(error) = outcome {
                first_failure.get_or_insert_with(|| {
                    Error::Inconsistent(format!("{}: {error}", target.label()))
                });
            }
        }
        first_failure.map_or(Ok(()), Err)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::accounts::{Account, AccountRequest, DisplayName, Registry};
    use std::cell::RefCell;

    /// Records every call; fails the call whose description equals `fail_on`.
    struct RecordingTarget<'log> {
        label: &'static str,
        log: &'log RefCell<Vec<String>>,
        fail_on: Option<String>,
        stash: Stash,
    }

    impl RecordingTarget<'_> {
        fn record(&self, action: &str) -> Result<()> {
            let entry = format!("{} {action}", self.label);
            self.log.borrow_mut().push(entry.clone());
            if self.fail_on.as_deref() == Some(entry.as_str()) {
                return Err(Error::Inconsistent(format!("{entry} failed")));
            }
            Ok(())
        }
    }

    impl SwitchTarget for RecordingTarget<'_> {
        fn label(&self) -> &'static str {
            self.label
        }
        fn check(&self, plan: &SwitchPlan) -> Result<()> {
            self.record(&format!("check {}", plan.to.name))
        }
        fn stash(&self, account: &Account) -> Result<Stash> {
            self.record(&format!("stash {}", account.name))?;
            Ok(self.stash)
        }
        fn activate(&self, plan: &SwitchPlan) -> Result<()> {
            self.record(&format!("activate {}", plan.to.name))
        }
    }

    fn accounts() -> (Account, Account) {
        let mut registry = Registry::new(AccountRequest::named(DisplayName::parse("ata").unwrap()));
        let ahmet = registry
            .add(AccountRequest::named(DisplayName::parse("ahmet").unwrap()))
            .unwrap();
        (registry.active().clone(), ahmet)
    }

    fn run_switch(fail_on: Option<&str>, commit: Result<()>) -> (Result<()>, Vec<String>) {
        let (ata, ahmet) = accounts();
        let log = RefCell::new(Vec::new());
        let target = |label| RecordingTarget {
            label,
            log: &log,
            fail_on: fail_on.map(str::to_owned),
            stash: Stash::Moved,
        };
        let (desktop, code) = (target("desktop"), target("code"));
        let plan = SwitchPlan {
            from: &ata,
            to: &ahmet,
        };
        let outcome = Switch::new(vec![&desktop, &code], plan)
            .check()
            .and_then(|checked| checked.run(|| commit));
        (outcome, log.into_inner())
    }

    #[test]
    fn checks_then_stashes_and_activates_each_target() {
        let (outcome, log) = run_switch(None, Ok(()));
        outcome.unwrap();
        assert_eq!(
            log,
            [
                "desktop check ahmet",
                "code check ahmet",
                "desktop stash ata",
                "desktop activate ahmet",
                "code stash ata",
                "code activate ahmet",
            ]
        );
    }

    #[test]
    fn failed_check_changes_nothing() {
        let (outcome, log) = run_switch(Some("code check ahmet"), Ok(()));
        assert!(matches!(outcome, Err(Error::Inconsistent(_))));
        assert_eq!(log, ["desktop check ahmet", "code check ahmet"]);
    }

    #[test]
    fn failure_undoes_completed_steps_in_reverse() {
        let (outcome, log) = run_switch(Some("code activate ahmet"), Ok(()));
        assert!(matches!(outcome, Err(Error::RolledBack { .. })));
        assert_eq!(
            log[4..],
            [
                "code stash ata",
                "code activate ahmet",
                "code activate ata",
                "desktop stash ahmet",
                "desktop activate ata",
            ]
        );
    }

    #[test]
    fn failed_commit_undoes_everything() {
        let commit_failure = Err(Error::Inconsistent("disk full".to_owned()));
        let (outcome, log) = run_switch(None, commit_failure);
        assert!(matches!(outcome, Err(Error::RolledBack { .. })));
        assert_eq!(
            log[6..],
            [
                "code stash ahmet",
                "code activate ata",
                "desktop stash ahmet",
                "desktop activate ata",
            ]
        );
    }

    #[test]
    fn failed_undo_is_reported_but_undo_continues() {
        let (outcome, log) = run_switch(Some("desktop stash ahmet"), Err(Error::Busy));
        assert!(matches!(outcome, Err(Error::RollbackFailed { .. })));
        assert_eq!(log.last().unwrap(), "desktop activate ata");
    }

    #[test]
    fn a_stash_that_moved_nothing_is_not_undone() {
        let (ata, ahmet) = accounts();
        let log = RefCell::new(Vec::new());
        let desktop = RecordingTarget {
            label: "desktop",
            log: &log,
            fail_on: Some("desktop activate ahmet".to_owned()),
            stash: Stash::NothingInUse,
        };
        let plan = SwitchPlan {
            from: &ata,
            to: &ahmet,
        };

        let outcome = Switch::new(vec![&desktop], plan)
            .check()
            .and_then(|checked| checked.run(|| Ok(())));

        assert!(matches!(outcome, Err(Error::RolledBack { .. })));
        assert_eq!(
            log.into_inner(),
            [
                "desktop check ahmet",
                "desktop stash ata",
                "desktop activate ahmet"
            ]
        );
    }
}
