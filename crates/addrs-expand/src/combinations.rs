//! Goes through the combinations of choices, the most likely first.

use crate::parts::{Choice, Part};

/// Every way to pick one choice for each part, as text.
///
/// The number of steps of a combination is how far its choices are from the
/// first ones, added up. Combinations come by that number, and those with the
/// same number in a fixed order, earlier parts changing first. Only the
/// current one is kept, so it does not matter how many there are.
pub(crate) struct Combinations {
    parts: Vec<Part>,
    /// The parts with more than one choice.
    open: Vec<Open>,
    /// The steps that all of `open` are away from their first choice.
    steps: usize,
    state: State,
}

enum State {
    /// Before the first combination.
    New,
    Going,
    Done,
}

/// A part with more than one choice.
struct Open {
    part: usize,
    /// The choice that it has now.
    choice: usize,
    /// The steps that it and all later ones can take together.
    room: usize,
}

impl Combinations {
    pub(crate) fn new(parts: Vec<Part>) -> Self {
        let mut open: Vec<Open> = Vec::new();
        let mut room = 0usize;
        for (part, choices) in parts.iter().enumerate().rev() {
            if choices.len() > 1 {
                room += choices.len() - 1;
                open.push(Open {
                    part,
                    choice: 0,
                    room,
                });
            }
        }
        open.reverse();
        Self {
            parts,
            open,
            steps: 0,
            state: State::New,
        }
    }

    /// Whether there is another combination.
    pub(crate) fn has_next(&self) -> bool {
        match self.state {
            State::New => true,
            // The last one has taken all steps there are.
            State::Going => self.steps < self.room(),
            State::Done => false,
        }
    }

    /// The most steps that a combination can have.
    fn room(&self) -> usize {
        self.open.first().map_or(0, |first| first.room)
    }

    /// Goes to the next combination, if there is one.
    fn advance(&mut self) -> bool {
        match self.state {
            State::Done => return false,
            State::New => {
                self.state = State::Going;
                return true;
            }
            State::Going => {}
        }
        // The last part that can hand a step to those after it.
        let mut after = 0;
        for at in (0..self.open.len()).rev() {
            let room = self.open.get(at + 1).map_or(0, |next| next.room);
            if self.open[at].choice > 0 && after < room {
                self.open[at].choice -= 1;
                self.fill(at + 1, after + 1);
                return true;
            }
            after += self.open[at].choice;
        }
        self.steps += 1;
        if self.steps > self.room() {
            self.state = State::Done;
            return false;
        }
        self.fill(0, self.steps);
        true
    }

    /// Gives the parts from `from` on this many steps, the first ones first.
    fn fill(&mut self, from: usize, mut steps: usize) {
        for at in from..self.open.len() {
            let room = self.open.get(at + 1).map_or(0, |next| next.room);
            let open = &mut self.open[at];
            open.choice = steps.min(open.room - room);
            steps -= open.choice;
        }
    }

    fn text(&self) -> String {
        let mut open = self.open.iter().peekable();
        let picked = self.parts.iter().enumerate().filter_map(|(at, choices)| {
            let choice = open.next_if(|open| open.part == at);
            choices.get(choice.map_or(0, |open| open.choice))
        });
        let mut out = String::new();
        let mut last: Option<&Choice> = None;
        for choice in picked {
            if last.is_some_and(|last| last.needs_space_before(choice)) {
                out.push(' ');
            }
            out.push_str(&choice.text);
            last = Some(choice);
        }
        out
    }
}

impl Iterator for Combinations {
    type Item = String;

    fn next(&mut self) -> Option<String> {
        self.advance().then(|| self.text())
    }
}
