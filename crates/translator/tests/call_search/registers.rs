//! Which functions can return with rbx, rbp or r12 to r15 changed.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use iced_x86::{InstructionInfoFactory, Mnemonic};

use crate::program::{Code, Next};
use crate::state::{RETURN_ADDRESS, RSP, State, Value};

const STEPS: usize = 20_000_000;

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum Exit {
    /// Returns to its caller with a register changed.
    Changed,
    /// Returns, but not to its caller: `rsp` or the return address is not the entry's.
    ReturnElsewhere,
    /// Loads `rsp` with something that is not a stack address the search knows.
    StackSwitch,
    /// Jumps through a register or memory before everything is restored.
    IndirectJump,
    /// Runs into the next function after a call, so the call may never return.
    AfterCall,
    /// Goes to an address that is not lifted.
    NotLifted,
    /// Too many steps.
    Limit,
}

/// Each way out that is not clean: the entry, where, and the registers not restored there.
pub type Exits = BTreeMap<(Exit, u64, u64), Vec<(usize, Value)>>;

struct Walk<'a> {
    code: &'a Code,
    entry: u64,
    states: HashMap<u64, State>,
    pending: Vec<u64>,
    exits: Exits,
    tails: BTreeSet<u64>,
}

impl Walk<'_> {
    fn leave(&mut self, exit: Exit, ip: u64, state: &State) {
        let mut changed = state.changed();
        if state.registers[RSP] != Value::Stack(0, 0) {
            changed.push((RSP, state.registers[RSP]));
        }
        if !state.return_address_kept() {
            changed.push((RETURN_ADDRESS, state.return_address()));
        }
        self.exits.insert((exit, self.entry, ip), changed);
    }

    /// A jump from `from` to `to`.
    fn jump(&mut self, from: u64, to: u64, state: &State) {
        if to != self.entry && self.code.roots.contains(&to) && state.is_clean() {
            self.tails.insert(to);
        } else if self.code.index(to).is_none() {
            if !state.is_clean() {
                self.leave(Exit::NotLifted, from, state);
            }
        } else if let Some(known) = self.states.get_mut(&to) {
            if known.join(state, to) {
                self.pending.push(to);
            }
        } else {
            self.states.insert(to, state.clone());
            self.pending.push(to);
        }
    }

    fn run(&mut self) {
        let mut info = InstructionInfoFactory::new();
        let mut steps = 0;
        self.states.insert(self.entry, State::entry());
        self.pending.push(self.entry);
        while let Some(start) = self.pending.pop() {
            let mut state = self.states[&start].clone();
            let mut ip = start;
            let mut after_call = false;
            loop {
                steps += 1;
                if steps > STEPS {
                    return self.leave(Exit::Limit, ip, &state);
                }
                let Some(at) = self.code.index(ip) else {
                    let exit = match after_call {
                        true => Exit::AfterCall,
                        false => Exit::NotLifted,
                    };
                    self.leave(exit, ip, &state);
                    break;
                };
                // A root that a jump also reaches can be a piece of this function.
                let whole_function =
                    self.code.roots.contains(&ip) && !self.code.labels.contains(&ip);
                if ip != start && after_call && whole_function && !state.is_clean() {
                    self.leave(Exit::AfterCall, ip, &state);
                    break;
                }
                let joins = self.code.labels.contains(&ip) || self.code.roots.contains(&ip);
                if ip != start && joins {
                    self.jump(ip, ip, &state);
                    break;
                }
                let i = &self.code.instructions[at];
                let padding = matches!(i.mnemonic(), Mnemonic::Nop | Mnemonic::Int3);
                after_call &= padding;
                match self.code.next(i) {
                    Next::Fall => {
                        let known = matches!(state.registers[RSP], Value::Stack(..));
                        state.step(i, &mut info);
                        if known && !matches!(state.registers[RSP], Value::Stack(..)) {
                            self.leave(Exit::StackSwitch, ip, &state);
                        }
                    }
                    Next::Jump(to) => {
                        self.jump(ip, to, &state);
                        break;
                    }
                    Next::Either(to) => self.jump(ip, to, &state),
                    Next::Table(targets) => {
                        for to in targets {
                            self.jump(ip, to, &state);
                        }
                        break;
                    }
                    // `call` to the next instruction only pushes its address.
                    Next::Call(Some(to)) if to == i.next_ip() => {
                        state.push(Value::Other(ip), 8, ip);
                    }
                    Next::Call(to) => {
                        if !self.code.returns_from(i, to) {
                            break;
                        }
                        let popped = to.and_then(|to| self.code.popped.get(&to));
                        state.after_call(ip, popped.copied().unwrap_or(0));
                        after_call = true;
                    }
                    Next::Return => {
                        self.check_return(ip, &state);
                        break;
                    }
                    Next::Indirect(_) => {
                        if !state.is_clean() {
                            self.leave(Exit::IndirectJump, ip, &state);
                        }
                        break;
                    }
                    Next::Stop => break,
                }
                ip = i.next_ip();
            }
        }
    }

    fn check_return(&mut self, ip: u64, state: &State) {
        if state.registers[RSP] != Value::Stack(0, 0) || !state.return_address_kept() {
            self.leave(Exit::ReturnElsewhere, ip, state);
        } else if !state.changed().is_empty() {
            self.leave(Exit::Changed, ip, state);
        }
    }
}

/// Searches every entry, and every function reached by a tail jump. Returns the ways out that
/// are not clean, and which functions were searched.
pub fn search(code: &Code) -> (Exits, BTreeSet<u64>) {
    let mut searched = BTreeSet::new();
    let mut exits = Exits::new();
    let mut pending: Vec<u64> = code.entries.iter().copied().collect();
    while let Some(entry) = pending.pop() {
        if !searched.insert(entry) {
            continue;
        }
        let mut walk = Walk {
            code,
            entry,
            states: HashMap::new(),
            pending: Vec::new(),
            exits: Exits::new(),
            tails: BTreeSet::new(),
        };
        walk.run();
        exits.append(&mut walk.exits);
        pending.extend(walk.tails);
    }
    (exits, searched)
}
