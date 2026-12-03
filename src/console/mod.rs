mod inspire;

use laravel::prelude::*;
use laravel::schedule::{self, Schedule};

use crate::support::payments;

#[schedule::tasks]
fn schedule(schedule: &mut Schedule) {
    schedule.command("inspire").hourly();
    // Repairs payments whose webhook never arrived...
    schedule
        .call(payments::reconcile)
        .every_five_minutes()
        .name("reconcile-payments")
        .without_overlapping_for(30.minutes());
}
