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
        let all_timers = due.iter().all(|a| a.timer);
        let heading = if all_timers { tr!("Time's up") } else { tr!("Don't forget") };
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
            let id = self.speech_id.get() + 1;
            self.speech_id.set(id);
            if os::speak(&format!("{heading} {body}"), id) {
                self.flags.speaking.set(id);
            }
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
