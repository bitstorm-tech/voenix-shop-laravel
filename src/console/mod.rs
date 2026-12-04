mod inspire;

use laravel::prelude::*;
use laravel::schedule::{self, Schedule};

use crate::support::{operations, production, spod};

#[schedule::tasks]
fn schedule(schedule: &mut Schedule) {
    schedule.command("inspire").hourly();
    // Repairs payments whose webhook never arrived, then records and mails what stands still...
    schedule
        .call(operations::scan)
        .every_five_minutes()
        .name("operations")
        .without_overlapping_for(30.minutes());
    // One scan at a time across every instance: a second one could order a job twice at SPOD.
    schedule
        .call(production::run)
        .every_minute()
        .name("production")
        .without_overlapping_for(2.hours());
    schedule
        .call(spod::stock::scan)
        .every_fifteen_minutes()
        .name("spod-stock")
        .without_overlapping_for(1.hours());
}
