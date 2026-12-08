//! Timers and reminders: keeping them, and ringing when they're due.

use super::*;

impl App {
    pub(super) fn add_alarm(&self, at: i64, timer: bool, what: &str) -> Option<u32> {
        let id = self.schedule.borrow_mut().add(at, timer, what);
        if id.is_none() {
            self.reply(tr!("That's a lot already (50). Cancel some on the Reminders and notes page first."));
        }
        self.save_schedule();
        self.check_alarms();
        id
    }

    pub(super) fn add_repeating(&self, at: i64, repeat: Repeat, what: &str) -> Option<u32> {
        let id = self.schedule.borrow_mut().add_repeating(at, repeat, what);
        if id.is_none() {
            self.reply(tr!("That's a lot already (50). Cancel some on the Reminders and notes page first."));
        }
        self.save_schedule();
        self.check_alarms();
        id
    }

    pub(super) fn save_lists(&self) {
        write_atomic(&self.dirs.lists(), &self.lists.borrow().render());
    }

    pub(super) fn save_schedule(&self) {
        write_atomic(&self.dirs.reminders(), &self.schedule.borrow().render(now()));
    }

    pub(super) fn save_notes(&self) {
        write_atomic(&self.dirs.notes(), &self.notes.borrow().render());
    }

    /// Ring what's due, then sleep until the next one (at most 30 s, so clock changes and sleep are caught).
    pub(super) fn check_alarms(&self) {
        let n = now();
        let busy = os::busy();
        let due = if busy { vec![] } else { self.schedule.borrow_mut().take_due(n.unix) };
        if !due.is_empty() {
            self.save_schedule();
            self.ring(due, n);
        }
        let wait = match self.schedule.borrow().next_at() {
            None => return self.alarm_timer.stop(),
            Some(_) if busy => 30,
            Some(at) => (at - n.unix).clamp(0, 30),
        };
        let w = self.weak();
        self.alarm_timer.start(TimerMode::SingleShot, Duration::from_millis(wait as u64 * 1000 + 200), move || {
            if let Some(a) = w.upgrade() {
                a.check_alarms();
            }
        });
    }

    pub(super) fn ring(&self, due: Vec<Alarm>, n: Now) {
        // a birthday comes back next year, "ทุกวัน" tomorrow
        self.schedule.borrow_mut().ring_again(&due, n);
        self.save_schedule();
        let all_timers = due.iter().all(|a| a.timer);
        let heading = match (all_timers, self.user_name()) {
            (true, _) => tr!("Time's up").to_string(),
            (false, Some(name)) => tr!("{}, don't forget", name),
            (false, None) => tr!("Don't forget").to_string(),
        };
        let heading = heading.as_str();
        let body = due
            .iter()
            .map(|a| {
                let late = (n.unix - a.at) / 60;
                let what = if a.timer { tr!("{} is over", a.what) } else { a.what.clone() };
                if late >= 2 { tr!("{} ({} min late)", what, late) } else { what }
            })
            .collect::<Vec<_>>()
            .join("\n");
        if !self.cfg.borrow().quiet {
            os::chime();
            self.speak_quietly(&format!("{heading} {body}"));
        }
        // come out of the edge for it
        self.pop_out();
        self.show_bubble(heading, &body, "", &[Act::Snooze, Act::Dismiss], BubbleFor::Alarm(due));
        self.player.borrow_mut().once("happy");
        self.refresh_state();
        if self.flags.panel_open.get() {
            self.fill_reminders();
        }
    }
}

/// A weekday's name: 0 is Monday.
pub(super) fn weekday_name(d: u8) -> String {
    match d {
        0 => tr!("Monday"),
        1 => tr!("Tuesday"),
        2 => tr!("Wednesday"),
        3 => tr!("Thursday"),
        4 => tr!("Friday"),
        5 => tr!("Saturday"),
        _ => tr!("Sunday"),
    }
    .to_string()
}

/// When a reminder rings, after "I'll remind you ...": "at 20:00", "tomorrow at 08:00", "on Friday at 14:00",
/// "every day at 20:00".
pub(super) fn when_words(n: Now, at: i64, repeat: Repeat) -> String {
    let clock = n.clock(at);
    let (_, mo, dd, ..) = Now { unix: at, offset: n.offset }.local();
    let date = jaimi_core::facts::Day::new(dd, mo).map_or(String::new(), |d| d.text(i18n::current() == Lang::Th));
    match repeat {
        Repeat::Daily => tr!("every day at {}", clock),
        Repeat::Weekly => tr!("every {} at {}", weekday_name(n.weekday(at)), clock),
        Repeat::Yearly => tr!("every year on {}", date),
        Repeat::Every { secs } => tr!("every {}, from 07:00 to 22:00", duration_text(secs)),
        Repeat::Once => match n.days_until(at) {
            ..=0 => tr!("at {}", clock),
            1 => tr!("tomorrow at {}", clock),
            2..=6 => tr!("on {} at {}", weekday_name(n.weekday(at)), clock),
            _ => tr!("on {} at {}", date, clock),
        },
    }
}

/// How often, for the Reminders page: "every day", "every Friday".
pub(super) fn repeat_words(n: Now, at: i64, repeat: Repeat) -> Option<String> {
    Some(match repeat {
        Repeat::Once => return None,
        Repeat::Daily => tr!("every day").to_string(),
        Repeat::Weekly => tr!("every {}", weekday_name(n.weekday(at))),
        Repeat::Yearly => tr!("every year").to_string(),
        Repeat::Every { secs } => tr!("every {}, daytime", duration_text(secs)),
    })
}
